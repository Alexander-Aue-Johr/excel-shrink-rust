//! Closed stored-preview metadata, still requiring a matching native object inventory.
use super::{correspondence::Observation, vml_picture, Catalogue};
use crate::regression::targeted_comparison::capture_layout::Geometry;
use anyhow::{ensure, Context, Result};
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Serialize)]
pub(in crate::regression::targeted_comparison) struct Frame {
    pub name: String,
    pub geometry: Geometry,
    pub anchor_last_row: u32,
    pub anchor_last_column: u32,
}

pub(in crate::regression::targeted_comparison) fn read(
    path: &Path,
    sheet: &str,
) -> Result<Vec<Frame>> {
    qualify(&super::inspect(path, sheet)?)
}

fn qualify(catalogue: &Catalogue) -> Result<Vec<Frame>> {
    ensure!(
        catalogue.objects.len() == 2 && catalogue.correspondence.len() == 1,
        "Expected one PDF icon with matching choice and fallback records"
    );
    for object in &catalogue.objects {
        ensure!(
            object.attributes.len() == 4
                && matches!(
                    object.attributes.get("progId").map(String::as_str),
                    Some(
                        "AcroExch.pdfxml.1"
                            | "Acrobat Document"
                            | "AcroExch.Document.DC"
                            | "AcroExch.Document.7"
                    )
                )
                && object.attributes.get("dvAspect").map(String::as_str) == Some("DVASPECT_ICON"),
            "Active, linked or unsupported OLE object properties"
        );
        if let Some(properties) = &object.properties {
            let expected_properties = 2 + usize::from(properties.contains_key("autoPict"));
            // Preview flags cannot bypass the later exact native identity and
            // geometry check. The complete padded icon frame is still captured.
            ensure!(
                properties.len() == expected_properties
                    && properties.get("defaultSize").map(String::as_str) == Some("0")
                    && properties.get("autoPict").is_none_or(|value| {
                        matches!(value.as_str(), "0" | "1" | "false" | "true")
                    })
                    && properties.contains_key("r:id"),
                "Unsupported icon preview properties"
            );
        }
    }
    closed_preview_frame(catalogue)
}

/// A non-loading content preview remains fully captured; its opaque payload is not ignored.
pub(in crate::regression::targeted_comparison) fn read_embedded_content(
    path: &Path,
    sheet: &str,
) -> Result<Vec<Frame>> {
    let catalogue = super::inspect(path, sheet)?;
    qualify_embedded_content(&catalogue)?;
    let mut archive = zip::ZipArchive::new(std::fs::File::open(path)?)?;
    let relationships = super::read_relationships(&mut archive, &catalogue.worksheet_part)?;
    let expected = [
        "drawing",
        "vmlDrawing",
        "oleObject",
        "image",
        "printerSettings",
    ];
    let prefix = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/";
    // Printer settings affect printing, which this grid capture does not validate.
    // Retain every relationship and still require one unique rendering source of
    // each other kind. Native object identity, geometry and padded capture checks
    // remain necessary even when several pageSetup records reference printers.
    for relation in relationships.values() {
        ensure!(
            !relation.external
                && relation.element_namespace.as_deref()
                    == Some("http://schemas.openxmlformats.org/package/2006/relationships")
                && expected
                    .iter()
                    .any(|kind| relation.kind == format!("{prefix}{kind}")),
            "External or additional embedded-preview relationship"
        );
    }
    for kind in expected {
        let count = relationships
            .values()
            .filter(|relation| relation.kind == format!("{prefix}{kind}"))
            .count();
        ensure!(
            if kind == "printerSettings" {
                count >= 1
            } else {
                count == 1
            },
            "Missing or ambiguous embedded-preview relationship"
        );
    }
    closed_preview_frame(&catalogue)
}

fn qualify_embedded_content(catalogue: &Catalogue) -> Result<()> {
    ensure!(
        catalogue.objects.len() == 2 && catalogue.correspondence.len() == 1,
        "Expected one embedded content preview with choice/fallback records"
    );
    for object in &catalogue.objects {
        // Exact attributes exclude autoLoad, links, automatic OLE updates and icon-aspect objects.
        ensure!(
            object.attributes.len() == 3
                && object.attributes.get("progId").map(String::as_str) == Some("Document")
                && object.attributes.contains_key("shapeId")
                && object.attributes.contains_key("r:id"),
            "Active, linked or unsupported embedded content object"
        );
        if let Some(properties) = &object.properties {
            // An omitted autoPict retains automatic sizing; it is not equivalent to false.
            // Every saved state must still match the native object census and measured padded
            // frame. If Excel resizes the object, the native geometry check retains fallback.
            let expected_properties = 2 + usize::from(properties.contains_key("autoPict"));
            ensure!(
                properties.len() == expected_properties
                    && properties.get("defaultSize").map(String::as_str) == Some("0")
                    && properties.get("autoPict").is_none_or(|value| value == "0")
                    && properties.contains_key("r:id"),
                "Unsupported embedded content preview properties"
            );
            let expected_children = [
                "anchor",
                "from",
                "objectPr",
                "to",
                "xdr:col",
                "xdr:colOff",
                "xdr:row",
                "xdr:rowOff",
            ];
            ensure!(
                object.child_elements
                    == expected_children
                        .iter()
                        .map(|name| (*name).into())
                        .collect(),
                "Unknown embedded content child"
            );
            ensure!(
                object.child_attributes.len() == expected_children.len(),
                "Missing or additional embedded content attributes"
            );
            for name in expected_children {
                let actual = object
                    .child_attributes
                    .get(name)
                    .context("Embedded content child missing")?;
                match name {
                    "objectPr" => ensure!(
                        actual == &vec![properties.clone()],
                        "Ambiguous embedded content properties"
                    ),
                    "anchor" => ensure!(
                        actual.len() == 1
                            && actual[0].len() == 1
                            && actual[0].get("moveWithCells").map(String::as_str) == Some("1"),
                        "Unsupported embedded content anchor flags"
                    ),
                    "from" | "to" => ensure!(
                        actual.len() == 1 && actual[0].is_empty(),
                        "Unsupported embedded content endpoint"
                    ),
                    _ => ensure!(
                        actual.len() == 2 && actual.iter().all(|attributes| attributes.is_empty()),
                        "Unsupported embedded content coordinates"
                    ),
                }
            }
        } else {
            ensure!(
                object.child_elements.is_empty() && object.child_attributes.is_empty(),
                "Unexpected embedded content fallback child"
            );
        }
    }
    Ok(())
}

fn closed_preview_frame(catalogue: &Catalogue) -> Result<Vec<Frame>> {
    ensure!(
        catalogue.objects.len() == 2 && catalogue.correspondence.len() == 1,
        "Expected one preview with matching choice and fallback records"
    );
    let Observation::Matched {
        shape_id,
        drawing_name,
        vml_part,
        style_geometry,
        ..
    } = &catalogue.correspondence[0]
    else {
        anyhow::bail!("Icon payload, preview and anchor correspondence is unresolved");
    };
    ensure!(
        catalogue.representations.len() == 2,
        "Extra icon representations"
    );
    for representation in &catalogue.representations {
        ensure!(
            !representation.external && representation.shapes.len() == 1,
            "External or mixed icon representation"
        );
        let shape = &representation.shapes[0];
        if representation.part == *vml_part {
            ensure!(
                matches!(
                    representation.vml_picture_template,
                    vml_picture::Observation::RecognizedTemplate
                ),
                "Icon VML rendering template is unsupported"
            );
        } else {
            // Excel renders the validated VML preview. The DrawingML branch
            // must remain its hidden compatibility identity.
            ensure!(
                shape.qualified_name == "xdr:cNvPr"
                    && shape.attributes.len() == 3
                    && shape.attributes.get("id") == Some(shape_id)
                    && shape.attributes.get("name") == Some(drawing_name)
                    && shape.attributes.get("hidden").map(String::as_str) == Some("1")
                    && representation.relationships.is_empty(),
                "Visible or unresolved DrawingML icon representation"
            );
        }
    }
    let geometry = style_geometry.validate()?;
    ensure!(!geometry.empty(), "Empty icon preview frame");
    let anchor = &catalogue
        .objects
        .iter()
        .find(|object| object.properties.is_some())
        .context("Icon worksheet anchor missing")?
        .anchor;
    let row = u32::try_from(*anchor.get("to.row").context("Icon end row missing")?)?;
    let column = u32::try_from(*anchor.get("to.col").context("Icon end column missing")?)?;
    ensure!(
        row < 1_048_576 && column < 16_384,
        "Icon anchor outside worksheet"
    );
    Ok(vec![Frame {
        name: drawing_name.clone(),
        geometry,
        anchor_last_row: row + 1,
        anchor_last_column: column + 1,
    }])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_ole_program_is_rejected_before_frame_qualification() {
        let objects = (0..2)
            .map(|_| super::super::Object {
                attributes: [
                    ("progId".into(), "Unknown.Document".into()),
                    ("dvAspect".into(), "DVASPECT_ICON".into()),
                    ("shapeId".into(), "42".into()),
                    ("r:id".into(), "rId1".into()),
                ]
                .into(),
                ..Default::default()
            })
            .collect();
        let catalogue = Catalogue {
            objects,
            correspondence: vec![Observation::Unresolved {
                shape_id: Some("42".into()),
                reason: "Synthetic unsupported program".into(),
            }],
            ..Default::default()
        };
        let error = qualify(&catalogue).unwrap_err();
        assert!(error
            .to_string()
            .contains("unsupported OLE object properties"));
    }

    #[test]
    fn preview_flags_never_bypass_icon_correspondence() {
        for auto_picture in [None, Some("0"), Some("1"), Some("false"), Some("true")] {
            let mut properties: std::collections::BTreeMap<String, String> = [
                ("defaultSize".into(), "0".into()),
                ("r:id".into(), "rId2".into()),
            ]
            .into();
            if let Some(value) = auto_picture {
                properties.insert("autoPict".into(), value.into());
            }
            let mut catalogue = Catalogue {
                objects: (0..2)
                    .map(|index| super::super::Object {
                        attributes: [
                            ("progId".into(), "Acrobat Document".into()),
                            ("dvAspect".into(), "DVASPECT_ICON".into()),
                            ("shapeId".into(), "42".into()),
                            ("r:id".into(), "rId1".into()),
                        ]
                        .into(),
                        properties: (index == 0).then(|| properties.clone()),
                        ..Default::default()
                    })
                    .collect(),
                correspondence: vec![Observation::Unresolved {
                    shape_id: Some("42".into()),
                    reason: "Deliberately unresolved test icon".into(),
                }],
                ..Default::default()
            };
            assert!(qualify(&catalogue)
                .unwrap_err()
                .to_string()
                .contains("correspondence is unresolved"));
            let properties = catalogue.objects[0].properties.as_mut().unwrap();
            properties.insert("unknownPreviewEffect".into(), "1".into());
            assert!(qualify(&catalogue)
                .unwrap_err()
                .to_string()
                .contains("Unsupported icon preview properties"));
            let properties = catalogue.objects[0].properties.as_mut().unwrap();
            properties.remove("unknownPreviewEffect");
            properties.insert("autoPict".into(), "invalid".into());
            assert!(qualify(&catalogue)
                .unwrap_err()
                .to_string()
                .contains("Unsupported icon preview properties"));
        }
    }

    #[test]
    #[ignore = "Requires XML_DIAG_LEFT and OLE_DIAG_SHEET retained Schulden workbook"]
    fn retained_schulden_icon_without_auto_picture_has_closed_frame() -> Result<()> {
        let path = std::env::var("XML_DIAG_LEFT")?;
        let sheet = std::env::var("OLE_DIAG_SHEET")?;
        let catalogue = super::super::inspect(Path::new(&path), &sheet)?;
        assert!(catalogue
            .objects
            .iter()
            .filter_map(|object| object.properties.as_ref())
            .any(|properties| !properties.contains_key("autoPict")));
        let frames = qualify(&catalogue)?;
        assert_eq!(frames.len(), 1);
        assert!(frames[0].geometry.fits());
        if let Ok(output) = std::env::var("ICON_FRAME_OUTPUT") {
            std::fs::write(output, serde_json::to_vec_pretty(&frames)?)?;
        }
        Ok(())
    }

    #[test]
    #[ignore = "Requires XML_DIAG_LEFT and OLE_DIAG_SHEET retained Arbeitskosten workbook"]
    fn retained_acrobat_document_icon_requires_closed_metadata() -> Result<()> {
        let path = std::env::var("XML_DIAG_LEFT")?;
        let sheet = std::env::var("OLE_DIAG_SHEET")?;
        let mut catalogue = super::super::inspect(Path::new(&path), &sheet)?;
        assert!(catalogue.objects.iter().all(|object| {
            matches!(
                object.attributes.get("progId").map(String::as_str),
                Some("AcroExch.Document.DC" | "AcroExch.Document.7")
            )
        }));
        let frames = qualify(&catalogue)?;
        assert_eq!(frames.len(), 1);
        assert!(frames[0].geometry.fits());
        for attribute in ["autoLoad", "link", "oleUpdate"] {
            catalogue.objects[0]
                .attributes
                .insert(attribute.into(), "1".into());
            assert!(qualify(&catalogue).is_err());
            catalogue.objects[0].attributes.remove(attribute);
        }
        catalogue.objects[0]
            .attributes
            .insert("dvAspect".into(), "DVASPECT_CONTENT".into());
        assert!(qualify(&catalogue).is_err());
        Ok(())
    }

    #[test]
    #[ignore = "Requires XML_DIAG_LEFT and OLE_DIAG_SHEET retained finance workbook"]
    fn retained_finance_icon_has_absolute_inch_frame() -> Result<()> {
        let path = std::env::var("XML_DIAG_LEFT")?;
        let sheet = std::env::var("OLE_DIAG_SHEET")?;
        let catalogue = super::super::inspect(Path::new(&path), &sheet)?;
        let frames = qualify(&catalogue)?;
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].name, "Object 1");
        assert_eq!(frames[0].geometry.height, 72.0);
        assert_eq!(frames[0].geometry.width, 94.5);
        Ok(())
    }

    #[test]
    #[ignore = "Requires XML_DIAG_LEFT and OLE_DIAG_SHEET retained icon workbook"]
    fn retained_pdf_icon_requires_closed_metadata() -> Result<()> {
        let path = std::env::var("XML_DIAG_LEFT")?;
        let sheet = std::env::var("OLE_DIAG_SHEET")?;
        let mut catalogue = super::super::inspect(Path::new(&path), &sheet)?;
        let frames = qualify(&catalogue)?;
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].name, "Object 2");
        catalogue.objects[0]
            .attributes
            .insert("autoLoad".into(), "1".into());
        assert!(qualify(&catalogue).is_err());
        catalogue.objects[0].attributes.remove("autoLoad");
        let drawing = catalogue
            .representations
            .iter_mut()
            .find(|part| part.shapes[0].qualified_name == "xdr:cNvPr")
            .unwrap();
        drawing.shapes[0]
            .attributes
            .insert("hidden".into(), "0".into());
        assert!(qualify(&catalogue).is_err());
        let drawing = catalogue
            .representations
            .iter_mut()
            .find(|part| part.shapes[0].qualified_name == "xdr:cNvPr")
            .unwrap();
        drawing.shapes[0]
            .attributes
            .insert("hidden".into(), "1".into());
        let vml = catalogue
            .representations
            .iter_mut()
            .find(|part| part.shapes[0].qualified_name == "v:shape")
            .unwrap();
        vml.vml_picture_template = vml_picture::Observation::Unsupported {
            reason: "Synthetic unsupported effect".into(),
        };
        assert!(qualify(&catalogue).is_err());
        Ok(())
    }

    fn content_fixture(
        worksheet: &str,
        relationships: &str,
        drawing: &str,
        vml: &str,
    ) -> Result<std::path::PathBuf> {
        use std::io::Write;
        let path =
            std::env::temp_dir().join(format!("embedded-preview-{}.xlsx", uuid::Uuid::new_v4()));
        let mut writer = zip::ZipWriter::new(std::fs::File::create(&path)?);
        let files = [
            ("xl/workbook.xml", br#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Preview" sheetId="1" r:id="s"/></sheets></workbook>"#.as_slice()),
            ("xl/_rels/workbook.xml.rels", br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="s" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet3.xml"/></Relationships>"#.as_slice()),
            ("xl/worksheets/sheet3.xml", worksheet.as_bytes()),
            ("xl/worksheets/_rels/sheet3.xml.rels", relationships.as_bytes()),
            ("xl/drawings/drawing2.xml", drawing.as_bytes()),
            ("xl/drawings/vmlDrawing1.vml", vml.as_bytes()),
            ("xl/drawings/_rels/vmlDrawing1.vml.rels", include_bytes!("fixtures/embedded-content-vml-rels.xml").as_slice()),
            ("xl/embeddings/Microsoft_Word_97_-_2003_Document.doc", b"inert opaque document bytes".as_slice()),
            ("xl/media/image3.emf", b"inert cached preview bytes".as_slice()),
            ("xl/printerSettings/printerSettings3.bin", b"inert printer bytes".as_slice()),
        ];
        for (name, bytes) in files {
            writer.start_file(name, zip::write::FileOptions::default())?;
            writer.write_all(bytes)?;
        }
        writer.finish()?;
        Ok(path)
    }

    fn with_content_fixture(
        worksheet: &str,
        relationships: &str,
        drawing: &str,
        vml: &str,
        inspect: impl FnOnce(&Path) -> Result<()>,
    ) -> Result<()> {
        let path = content_fixture(worksheet, relationships, drawing, vml)?;
        let result = inspect(&path);
        std::fs::remove_file(&path)?;
        result
    }

    const CONTENT_WORKSHEET: &str = include_str!("fixtures/embedded-content-worksheet.xml");
    const CONTENT_RELATIONSHIPS: &str =
        include_str!("fixtures/embedded-content-worksheet-rels.xml");
    const CONTENT_DRAWING: &str = include_str!("fixtures/embedded-content-drawing.xml");
    const CONTENT_VML: &str = include_str!("fixtures/embedded-content-vml.xml");

    #[test]
    fn closed_nonloading_content_preview_retains_its_complete_frame() -> Result<()> {
        with_content_fixture(
            CONTENT_WORKSHEET,
            CONTENT_RELATIONSHIPS,
            CONTENT_DRAWING,
            CONTENT_VML,
            |path| {
                let frames = read_embedded_content(path, "Preview")?;
                assert_eq!(frames.len(), 1);
                let frame = &frames[0];
                assert_eq!(frame.name, "Object 1");
                assert_eq!(frame.anchor_last_row, 50);
                assert_eq!(frame.anchor_last_column, 7);
                assert_eq!(frame.geometry.left, 38.25);
                assert_eq!(frame.geometry.top, 6.0);
                assert_eq!(frame.geometry.width, 364.5);
                assert_eq!(frame.geometry.height, 627.0);
                Ok(())
            },
        )
    }

    #[test]
    fn absent_content_preview_auto_size_flag_still_requires_the_complete_frame() -> Result<()> {
        let worksheet = CONTENT_WORKSHEET.replace(" autoPict=\"0\"", "");
        assert_ne!(worksheet, CONTENT_WORKSHEET);
        with_content_fixture(
            &worksheet,
            CONTENT_RELATIONSHIPS,
            CONTENT_DRAWING,
            CONTENT_VML,
            |path| {
                let frames = read_embedded_content(path, "Preview")?;
                assert_eq!(frames.len(), 1);
                assert_eq!(frames[0].name, "Object 1");
                assert_eq!(frames[0].geometry.height, 627.0);
                assert_eq!(frames[0].anchor_last_row, 50);
                Ok(())
            },
        )
    }

    #[test]
    fn content_preview_allows_multiple_internal_printer_references_only() -> Result<()> {
        let prefix = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/";
        let printer = format!(
            "<Relationship Id=\"extraPrinter\" Type=\"{prefix}printerSettings\" Target=\"../printerSettings/printerSettings3.bin\"/>"
        );
        let relationships = CONTENT_RELATIONSHIPS
            .replace("</Relationships>", &format!("{printer}</Relationships>"));
        with_content_fixture(
            CONTENT_WORKSHEET,
            &relationships,
            CONTENT_DRAWING,
            CONTENT_VML,
            |path| {
                let frames = read_embedded_content(path, "Preview")?;
                assert_eq!(frames.len(), 1);
                assert_eq!(frames[0].geometry.height, 627.0);
                Ok(())
            },
        )?;
        for invalid in [
            printer.replace(" Target=", " TargetMode=\"External\" Target="),
            printer.replace(
                &format!("{prefix}printerSettings"),
                &format!("{prefix}image"),
            ),
            printer.replace(
                &format!("{prefix}printerSettings"),
                "http://example.test/printerSettings",
            ),
            printer.replace(
                "<Relationship ",
                "<Relationship xmlns=\"http://example.test\" ",
            ),
        ] {
            let relationships = CONTENT_RELATIONSHIPS
                .replace("</Relationships>", &format!("{invalid}</Relationships>"));
            with_content_fixture(
                CONTENT_WORKSHEET,
                &relationships,
                CONTENT_DRAWING,
                CONTENT_VML,
                |path| {
                    assert!(read_embedded_content(path, "Preview").is_err());
                    Ok(())
                },
            )?;
        }
        Ok(())
    }

    #[test]
    fn content_preview_rejects_loading_links_icons_and_unknown_flags() -> Result<()> {
        for replacement in [
            "progId=\"Unknown.Document\"",
            "progId=\"Document\" autoLoad=\"1\"",
            "progId=\"Document\" autoLoad=\"0\"",
            "progId=\"Document\" oleUpdate=\"OLEUPDATE_ALWAYS\"",
            "progId=\"Document\" link=\"remote\"",
            "progId=\"Document\" dvAspect=\"DVASPECT_ICON\"",
            "progId=\"Document\" unfamiliar=\"1\"",
        ] {
            let worksheet = CONTENT_WORKSHEET.replace("progId=\"Document\"", replacement);
            with_content_fixture(
                &worksheet,
                CONTENT_RELATIONSHIPS,
                CONTENT_DRAWING,
                CONTENT_VML,
                |path| {
                    assert!(
                        read_embedded_content(path, "Preview").is_err(),
                        "Accepted {replacement}"
                    );
                    Ok(())
                },
            )?;
        }
        for (before, after) in [
            ("autoPict=\"0\"", "autoPict=\"1\""),
            ("autoPict=\"0\"", "autoPict=\"invalid\""),
            ("defaultSize=\"0\"", "defaultSize=\"1\""),
            ("moveWithCells=\"1\"", "moveWithCells=\"0\""),
        ] {
            let worksheet = CONTENT_WORKSHEET.replace(before, after);
            assert_ne!(worksheet, CONTENT_WORKSHEET);
            with_content_fixture(
                &worksheet,
                CONTENT_RELATIONSHIPS,
                CONTENT_DRAWING,
                CONTENT_VML,
                |path| {
                    assert!(read_embedded_content(path, "Preview").is_err());
                    Ok(())
                },
            )?;
        }
        Ok(())
    }

    #[test]
    fn content_preview_rejects_unmodeled_relationships_effects_and_mixed_shapes() -> Result<()> {
        let extra = CONTENT_RELATIONSHIPS.replace("</Relationships>",
            "<Relationship Id=\"unknown\" Type=\"http://example.test/unknown\" Target=\"../media/image3.emf\"/></Relationships>");
        with_content_fixture(
            CONTENT_WORKSHEET,
            &extra,
            CONTENT_DRAWING,
            CONTENT_VML,
            |path| {
                assert!(read_embedded_content(path, "Preview").is_err());
                Ok(())
            },
        )?;
        let external = CONTENT_RELATIONSHIPS.replace(
            "Target=\"../embeddings/",
            "TargetMode=\"External\" Target=\"../embeddings/",
        );
        with_content_fixture(
            CONTENT_WORKSHEET,
            &external,
            CONTENT_DRAWING,
            CONTENT_VML,
            |path| {
                assert!(read_embedded_content(path, "Preview").is_err());
                Ok(())
            },
        )?;
        let mixed = CONTENT_DRAWING.replace(
            "</xdr:wsDr>",
            "<xdr:cNvPr id=\"44\" name=\"Extra\"/></xdr:wsDr>",
        );
        with_content_fixture(
            CONTENT_WORKSHEET,
            CONTENT_RELATIONSHIPS,
            &mixed,
            CONTENT_VML,
            |path| {
                assert!(read_embedded_content(path, "Preview").is_err());
                Ok(())
            },
        )?;
        let effect = CONTENT_VML.replace("<v:fill ", "<v:shadow on=\"t\"/><v:fill ");
        assert_ne!(effect, CONTENT_VML);
        with_content_fixture(
            CONTENT_WORKSHEET,
            CONTENT_RELATIONSHIPS,
            CONTENT_DRAWING,
            &effect,
            |path| {
                assert!(read_embedded_content(path, "Preview").is_err());
                Ok(())
            },
        )
    }

    #[test]
    #[ignore = "Requires the retained native Gewinn workbook; qualifies metadata, not pixel equality"]
    fn retained_gewinn_content_preview_has_closed_metadata() -> Result<()> {
        let path = std::env::var("XML_DIAG_LEFT")?;
        let sheet = std::env::var("OLE_DIAG_SHEET")?;
        let frames = read_embedded_content(Path::new(&path), &sheet)?;
        assert_eq!(frames.len(), 1);
        std::fs::write(
            std::env::var("XML_DIAG_OUTPUT")?,
            serde_json::to_vec_pretty(&frames)?,
        )?;
        Ok(())
    }
}

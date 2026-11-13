//! Closed PDF-icon metadata, still requiring a matching native object inventory.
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
                        "AcroExch.pdfxml.1" | "Acrobat Document"
                            | "AcroExch.Document.DC" | "AcroExch.Document.7"
                    )
                )
                && object.attributes.get("dvAspect").map(String::as_str) == Some("DVASPECT_ICON"),
            "Active, linked or unsupported OLE object properties"
        );
        if let Some(properties) = &object.properties {
            ensure!(
                properties.len() == 3
                    && properties.get("defaultSize").map(String::as_str) == Some("0")
                    && properties.get("autoPict").map(String::as_str) == Some("0")
                    && properties.contains_key("r:id"),
                "Unsupported icon preview properties"
            );
        }
    }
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
                ].into(),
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
        assert!(error.to_string().contains("unsupported OLE object properties"));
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
            catalogue.objects[0].attributes.insert(attribute.into(), "1".into());
            assert!(qualify(&catalogue).is_err());
            catalogue.objects[0].attributes.remove(attribute);
        }
        catalogue.objects[0].attributes.insert("dvAspect".into(), "DVASPECT_CONTENT".into());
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
}

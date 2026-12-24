//! Observe OLE package identities and anchors without constructing a worksheet DOM.
//! Observations do not qualify an object or change capture coverage.
use crate::regression::{
    office_plan::{decode_attr, formula_worksheet_parts, resolve_part_target},
    streaming_xml::{self, Event},
    xml_views::{Attributes, Kind, Reader},
};
use anyhow::{ensure, Context, Result};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::Read,
    path::Path,
};
use zip::ZipArchive;

mod correspondence;
mod chart_frames;
pub(super) use chart_frames::{read as chart_frames, Frame as ChartFrame};
mod drawing_lines;
mod drawing_style_bounds;
mod drawing_connector_bounds;
mod drawing_pictures;
mod mixed_static_frames;
mod static_text_bounds;
mod mixed_static_package;
pub(super) use mixed_static_package::read as mixed_static_frames;
mod icon_frame;
mod form_buttons;
pub(super) use form_buttons::{read_external_button_note_package, ExternalButtonNotePackage};
mod legacy_controls;
pub(super) use legacy_controls::package::{read as selection_control_package, Package as SelectionControlPackage};
pub(super) use legacy_controls::native::{required_envelope as required_selection_control_envelope, validate as validate_selection_control_sheet};
mod passive_sharepoint_metadata;
mod empty_external_cache;
mod empty_external_cache_graph;
mod mixed_button_note_vml;
mod package_parts;
pub(super) use form_buttons::{read_package as form_button_frames, PackageFrame as FormButtonFrame};
mod legacy_notes;
mod passive_cell_hyperlinks;
pub(super) use legacy_notes::{read as note_frames, Frame as NoteFrame};
pub(super) use legacy_notes::read_with_pictures as mixed_picture_note_frames;
pub(super) use legacy_notes::require_picture_sheet;
pub(super) use drawing_lines::Frame as LineFrame;
pub(super) use drawing_pictures::Frame as PictureFrame;
pub(super) use mixed_static_frames::{Frame as MixedStaticFrame, FrameKind as MixedStaticFrameKind};

#[cfg(test)]
pub(super) fn mixed_static_test_frames() -> Vec<MixedStaticFrame> {
    mixed_static_frames::read(include_bytes!("ole_metadata/fixtures/genesis-mixed-drawing.xml")).unwrap()
}
#[cfg(test)]
pub(super) use drawing_lines::FrameKind;
pub(super) use icon_frame::{read as icon_frames, read_embedded_content as embedded_content_frames, Frame as PreviewFrame};
pub(super) mod namespaces;
mod representations;
mod vml_geometry;
mod vml_picture;

/// Closed line metadata is used only when a native inventory reports geometric shapes.
pub(super) fn line_frames(path: &Path, sheet: &str) -> Result<Vec<LineFrame>> {
    let mut archive = ZipArchive::new(File::open(path)?)?;
    let part = formula_worksheet_parts(&mut archive)?.into_iter()
        .find_map(|(name, part)| (name == sheet).then_some(part))
        .context("Line metadata worksheet missing")?;
    let relationships = read_relationships(&mut archive, &part)?;
    let mut frames = Vec::new();
    for relationship in relationships.values().filter(|relation| relation.kind.ends_with("/drawing")) {
        ensure!(!relationship.external
            && relationship.kind == "http://schemas.openxmlformats.org/officeDocument/2006/relationships/drawing"
            && relationship.element_namespace.as_deref() == Some("http://schemas.openxmlformats.org/package/2006/relationships"),
            "Unsupported line drawing relationship");
        let mut entry = archive.by_name(&relationship.target)?;
        ensure!(entry.size() <= 1024 * 1024, "Oversized line drawing metadata");
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes)?;
        frames.extend(drawing_lines::read(&bytes)?);
    }
    let mut names = BTreeSet::new();
    ensure!(frames.iter().all(|frame| names.insert(frame.name.clone())), "Ambiguous line names");
    Ok(frames)
}

/// Picture metadata is not sufficient by itself to exclude any capture area.
/// The caller must also qualify worksheet relationships and native object bounds.
pub(super) fn picture_frames(path: &Path, sheet: &str) -> Result<Vec<PictureFrame>> {
    let mut archive = ZipArchive::new(File::open(path)?)?;
    let part = formula_worksheet_parts(&mut archive)?.into_iter()
        .find_map(|(name, part)| (name == sheet).then_some(part))
        .context("Picture worksheet missing")?;
    let relationships = read_relationships(&mut archive, &part)?;
    let drawings: Vec<_> = relationships.values()
        .filter(|relation| relation.kind.ends_with("/drawing")).collect();
    ensure!(drawings.len() == 1, "Expected one picture drawing");
    let drawing = drawings[0];
    ensure!(!drawing.external
        && drawing.kind == "http://schemas.openxmlformats.org/officeDocument/2006/relationships/drawing"
        && drawing.element_namespace.as_deref() == Some("http://schemas.openxmlformats.org/package/2006/relationships"),
        "Unsupported picture drawing relationship");
    let image_relationships = read_relationships(&mut archive, &drawing.target)?;
    let mut bytes = Vec::new();
    {
        let mut entry = archive.by_name(&drawing.target)?;
        ensure!(entry.size() <= 1024 * 1024, "Oversized picture drawing");
        entry.read_to_end(&mut bytes)?;
    }
    let frames = drawing_pictures::read(&bytes)?;
    let used: BTreeSet<_> = frames.iter().map(|frame| frame.image_relationship.as_str()).collect();
    ensure!(used.len() == image_relationships.len()
        && image_relationships.keys().all(|id| used.contains(id.as_str())),
        "Unmatched picture drawing relationships");
    for relation in image_relationships.values() {
        ensure!(!relation.external
            && relation.kind == "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image"
            && relation.element_namespace.as_deref() == Some("http://schemas.openxmlformats.org/package/2006/relationships"),
            "Unsupported picture image relationship");
        let entry = archive.by_name(&relation.target)?;
        ensure!(entry.size() > 0, "Empty picture image part");
    }
    Ok(frames)
}

#[derive(Debug, Default, Serialize)]
pub(super) struct Catalogue {
    worksheet_part: String,
    namespaces: BTreeMap<String, BTreeSet<String>>,
    objects: Vec<Object>,
    form_controls: Vec<Object>,
    relationships: BTreeMap<String, Relationship>,
    representations: Vec<representations::Representation>,
    correspondence: Vec<correspondence::Observation>,
}

impl Catalogue {
    pub(super) fn has_form_controls(&self) -> bool {
        !self.form_controls.is_empty()
    }
}

#[derive(Debug, Default, Serialize)]
struct Object {
    qualified_name: String,
    #[serde(flatten)]
    resolved_namespaces: namespaces::Observation,
    attributes: BTreeMap<String, String>,
    properties: Option<BTreeMap<String, String>>,
    anchor: BTreeMap<String, i64>,
    child_elements: BTreeSet<String>,
    child_attributes: BTreeMap<String, Vec<BTreeMap<String, String>>>,
}

#[derive(Debug, Serialize)]
struct Relationship {
    element_namespace: Option<String>,
    kind: String,
    target: String,
    external: bool,
    bytes: Option<u64>,
    sha256: Option<String>,
}

fn attributes(bytes: &[u8]) -> Result<BTreeMap<String, String>> {
    let mut result = BTreeMap::new();
    for attribute in Attributes::new(bytes) {
        let (key, value) = attribute?;
        let key = std::str::from_utf8(key)?.to_owned();
        ensure!(
            result.insert(key, decode_attr(value)?).is_none(),
            "Duplicate OLE metadata attribute"
        );
    }
    Ok(result)
}

/// Stream the worksheet body and retain only OLE records and their small anchor fields.
fn objects(input: impl Read) -> Result<(Vec<Object>, BTreeMap<String, BTreeSet<String>>)> {
    object_records(input, b"oleObject", b"objectPr")
}

/// Observe form controls separately: an observation never qualifies an Unsupported shape.
fn form_controls(input: impl Read) -> Result<(Vec<Object>, BTreeMap<String, BTreeSet<String>>)> {
    object_records(input, b"control", b"controlPr")
}

fn object_records(
    input: impl Read,
    element: &[u8],
    properties_element: &[u8],
) -> Result<(Vec<Object>, BTreeMap<String, BTreeSet<String>>)> {
    let mut result = Vec::<Object>::new();
    let mut namespaces = BTreeMap::<String, BTreeSet<String>>::new();
    let mut active = None;
    let mut marker = None;
    let mut coordinate: Option<(String, Vec<u8>)> = None;
    let mut scope = namespaces::Namespaces::default();
    streaming_xml::scan(input, |event| {
        match event {
            Event::Tag(tag) => {
                scope.observe(tag)?;
                if tag.kind != Kind::End
                    && (tag.depth == 0
                        || active.is_some()
                        || matches!(
                            tag.local(),
                            b"oleObjects"
                                | b"oleObject"
                                | b"AlternateContent"
                                | b"Choice"
                                | b"Fallback"
                        ))
                {
                    for attribute in Attributes::new(tag.attrs) {
                        let (key, value) = attribute?;
                        if key == b"xmlns" || key.starts_with(b"xmlns:") {
                            namespaces
                                .entry(std::str::from_utf8(key)?.to_owned())
                                .or_default()
                                .insert(decode_attr(value)?);
                        }
                    }
                }
                if tag.local() == element {
                    if tag.kind == Kind::End {
                        active = None;
                    } else {
                        ensure!(active.is_none(), "Nested OLE records");
                        let mut object = Object {
                            qualified_name: std::str::from_utf8(tag.name)?.to_owned(),
                            attributes: attributes(tag.attrs)?,
                            ..Default::default()
                        };
                        object.resolved_namespaces.observe(tag, &scope, b"r:id")?;
                        result.push(object);
                        active = (tag.kind == Kind::Start).then_some(result.len() - 1);
                    }
                    return Ok(());
                }
                let Some(index) = active else { return Ok(()) };
                let object = &mut result[index];
                if tag.kind != Kind::End {
                    object.resolved_namespaces.observe(tag, &scope, b"r:id")?;
                    object
                        .child_elements
                        .insert(std::str::from_utf8(tag.name)?.to_owned());
                    object
                        .child_attributes
                        .entry(std::str::from_utf8(tag.name)?.to_owned())
                        .or_default()
                        .push(attributes(tag.attrs)?);
                }
                match tag.local() {
                    name if name == properties_element && tag.kind != Kind::End => {
                        ensure!(object.properties.is_none(), "Multiple OLE property records");
                        object.properties = Some(attributes(tag.attrs)?);
                    }
                    b"from" | b"to" => {
                        marker = (tag.kind == Kind::Start)
                            .then(|| String::from_utf8_lossy(tag.local()).into_owned());
                    }
                    b"row" | b"col" | b"rowOff" | b"colOff" if marker.is_some() => {
                        if tag.kind == Kind::Start {
                            ensure!(coordinate.is_none(), "Nested OLE coordinates");
                            coordinate = Some((
                                format!(
                                    "{}.{}",
                                    marker.as_ref().unwrap(),
                                    std::str::from_utf8(tag.local())?
                                ),
                                Vec::new(),
                            ));
                        } else if tag.kind == Kind::End {
                            let (key, bytes) = coordinate
                                .take()
                                .context("OLE coordinate end without start")?;
                            let number = std::str::from_utf8(&bytes)?.trim().parse()?;
                            ensure!(
                                object.anchor.insert(key, number).is_none(),
                                "Duplicate OLE coordinate"
                            );
                        }
                    }
                    _ => {}
                }
            }
            Event::Text(bytes) | Event::Cdata(bytes) => {
                if let Some((_, text)) = &mut coordinate {
                    ensure!(text.len() + bytes.len() <= 64, "Oversized OLE coordinate");
                    text.extend_from_slice(bytes);
                }
            }
        }
        Ok(())
    })?;
    ensure!(
        active.is_none() && coordinate.is_none(),
        "Incomplete OLE metadata"
    );
    Ok((result, namespaces))
}

fn read_relationships(
    archive: &mut ZipArchive<File>,
    part: &str,
) -> Result<BTreeMap<String, Relationship>> {
    let (directory, file) = part
        .rsplit_once('/')
        .context("Worksheet part has no directory")?;
    let name = format!("{directory}/_rels/{file}.rels");
    let mut entry = match archive.by_name(&name) {
        Ok(entry) => entry,
        Err(zip::result::ZipError::FileNotFound) => return Ok(BTreeMap::new()),
        Err(error) => return Err(error.into()),
    };
    ensure!(
        entry.size() <= 1024 * 1024,
        "Oversized worksheet relationship metadata"
    );
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes)?;
    let mut reader = Reader::<64>::new(&bytes)?;
    let mut result = BTreeMap::new();
    let mut scope = namespaces::Namespaces::default();
    while let Some(tag) = reader.next()? {
        scope.observe(tag)?;
        if tag.local() != b"Relationship" || tag.kind == Kind::End {
            continue;
        }
        let id = decode_attr(tag.attr(b"Id")?.context("OLE relationship ID missing")?)?;
        let kind = decode_attr(
            tag.attr(b"Type")?
                .context("OLE relationship type missing")?,
        )?;
        let target = decode_attr(
            tag.attr(b"Target")?
                .context("OLE relationship target missing")?,
        )?;
        let mode = tag.attr(b"TargetMode")?;
        ensure!(
            mode.is_none_or(|value| value == b"Internal" || value == b"External"),
            "Unknown OLE relationship target mode"
        );
        let external = mode == Some(b"External");
        let target = if external {
            target
        } else {
            resolve_part_target(part, &target)?
        };
        ensure!(
            result
                .insert(
                    id,
                    Relationship {
                        element_namespace: scope.element(tag.name)?,
                        kind,
                        target,
                        external,
                        bytes: None,
                        sha256: None
                    }
                )
                .is_none(),
            "Duplicate worksheet relationship ID"
        );
    }
    Ok(result)
}

/// Bind observations to existing local parts. External references are recorded, never fetched.
pub(super) fn inspect(path: &Path, sheet: &str) -> Result<Catalogue> {
    let mut archive = ZipArchive::new(File::open(path)?)?;
    let part = formula_worksheet_parts(&mut archive)?
        .into_iter()
        .find_map(|(name, part)| (name == sheet).then_some(part))
        .context("OLE metadata worksheet missing")?;
    let mut relationships = read_relationships(&mut archive, &part)?;
    let (form_controls, control_namespaces) = form_controls(archive.by_name(&part)?)?;
    if !relationships
        .values()
        .any(|relationship| relationship.kind.ends_with("/oleObject"))
    {
        return Ok(Catalogue {
            worksheet_part: part,
            form_controls,
            namespaces: control_namespaces,
            ..Default::default()
        });
    }
    let (objects, namespaces) = objects(archive.by_name(&part)?)?;
    let representations = representations::inspect(&mut archive, &relationships)?;
    let used: BTreeSet<_> = objects
        .iter()
        .flat_map(|object| {
            object.attributes.get("r:id").into_iter().chain(
                object
                    .properties
                    .as_ref()
                    .and_then(|attrs| attrs.get("r:id")),
            )
        })
        .cloned()
        .collect();
    relationships.retain(|id, _| used.contains(id));
    ensure!(
        relationships.len() == used.len(),
        "OLE metadata references a missing relationship"
    );
    hash_local_parts(&mut archive, &mut relationships)?;
    let correspondence = correspondence::inspect(&objects, &relationships, &representations);
    Ok(Catalogue {
        worksheet_part: part,
        namespaces,
        objects,
        form_controls,
        relationships,
        representations,
        correspondence,
    })
}

fn hash_local_parts(
    archive: &mut ZipArchive<File>,
    relationships: &mut BTreeMap<String, Relationship>,
) -> Result<()> {
    for relationship in relationships
        .values_mut()
        .filter(|relationship| !relationship.external)
    {
        let mut entry = archive
            .by_name(&relationship.target)
            .context("OLE metadata part missing")?;
        let mut hash = Sha256::new();
        let mut buffer = [0; 8192];
        loop {
            let count = entry.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            hash.update(&buffer[..count]);
        }
        relationship.bytes = Some(entry.size());
        relationship.sha256 = Some(format!("{:x}", hash.finalize()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn form_control_observations_keep_identity_properties_and_anchor_separate_from_ole() -> Result<()> {
        let xml = br#"<worksheet xmlns="main" xmlns:r="relationships" xmlns:xdr="drawing"><controls><control shapeId="7180" name="Button 12" r:id="button"><controlPr macro="[0]!Unexecuted" unknown="retained"><anchor><from><xdr:row>9</xdr:row><xdr:col>4</xdr:col></from><to><xdr:row>10</xdr:row><xdr:col>4</xdr:col></to></anchor></controlPr></control></controls><oleObject shapeId="99" r:id="embedded"/></worksheet>"#;
        let (controls, _) = form_controls(xml.as_slice())?;
        let (ole, _) = objects(xml.as_slice())?;
        assert_eq!(controls.len(), 1);
        assert_eq!(ole.len(), 1);
        assert_eq!(controls[0].attributes["name"], "Button 12");
        assert_eq!(controls[0].attributes["shapeId"], "7180");
        assert_eq!(controls[0].properties.as_ref().unwrap()["macro"], "[0]!Unexecuted");
        assert_eq!(controls[0].properties.as_ref().unwrap()["unknown"], "retained");
        assert_eq!(controls[0].anchor["from.row"], 9);
        assert_eq!(controls[0].anchor["to.row"], 10);
        assert_eq!(ole[0].attributes["shapeId"], "99");
        let serialized = serde_json::to_value(&controls[0])?;
        assert_eq!(serialized["element_namespaces"]["control"][0], "main");
        Ok(())
    }

    #[test]
    fn form_control_observations_preserve_foreign_namespaces_instead_of_qualifying_them() -> Result<()> {
        let xml = br#"<worksheet xmlns="main" xmlns:r="relationships"><controls><control xmlns="foreign" name="Button" r:id="button"><controlPr xmlns:r="foreign-rel" r:id="other"/></control></controls></worksheet>"#;
        let (controls, _) = form_controls(xml.as_slice())?;
        assert_eq!(controls.len(), 1);
        assert_eq!(controls[0].resolved_namespaces.element_namespaces["control"],
            BTreeSet::from([Some("foreign".into())]));
        assert_eq!(controls[0].resolved_namespaces.relationship_namespaces,
            BTreeSet::from([Some("relationships".into()), Some("foreign-rel".into())]));
        Ok(())
    }

    #[test]
    fn ambiguous_form_control_observations_remain_errors() {
        for xml in [
            "<worksheet><control><control/></control></worksheet>",
            "<worksheet><control><controlPr/><controlPr/></control></worksheet>",
            "<worksheet><control><anchor><from><row>1</row><row>2</row></from></anchor></control></worksheet>",
        ] {
            assert!(form_controls(xml.as_bytes()).is_err(), "{xml}");
        }
    }

    #[test]
    #[ignore = "Requires XML_DIAG_LEFT and XML_DIAG_OUTPUT for retained drawing qualification"]
    fn inspect_retained_workbook_line_qualifications() -> Result<()> {
        let input = std::path::PathBuf::from(std::env::var("XML_DIAG_LEFT")?);
        let output = std::env::var("XML_DIAG_OUTPUT")?;
        let plan = crate::regression::office_plan::build_workbook_visual_plan(&input)?;
        let mut observations = Vec::new();
        for sheet in plan.sheets.into_iter().filter(|sheet| sheet.drawing_fallback_required) {
            let observation = match line_frames(&input, &sheet.sheet) {
                Ok(frames) => serde_json::json!({"sheet": sheet.sheet, "frames": frames}),
                Err(error) => serde_json::json!({"sheet": sheet.sheet, "error": format!("{error:#}")}),
            };
            observations.push(observation);
        }
        let report = serde_json::json!({
            "workbook_sha256": crate::regression::artifact_cache::hash_file(&input)?,
            "observations": observations,
        });
        std::fs::write(output, serde_json::to_vec_pretty(&report)?)?;
        Ok(())
    }

    /// abwasser-oeffentlich-2190212199005.xlsx, Inhalt, drawing2.xml.
    #[test]
    #[ignore = "Requires XML_DIAG_LEFT and XML_DIAG_OUTPUT for the retained Abwasser workbook"]
    fn inspect_retained_abwasser_line_frames() -> Result<()> {
        let input = std::env::var("XML_DIAG_LEFT")?;
        let frames = line_frames(Path::new(&input), "Inhalt")?;
        assert_eq!(frames.len(), 2);
        for (index, frame) in frames.iter().enumerate() {
            assert_eq!(frame.name, format!("Line {}", index + 1));
            assert_eq!(frame.geometry, super::super::capture_layout::Geometry {
                top: 25.5, left: 0.0, width: 781.5, height: 0.0,
            });
            assert_eq!(frame.stroke_points, 0.85);
        }
        std::fs::write(std::env::var("XML_DIAG_OUTPUT")?, serde_json::to_vec_pretty(&frames)?)?;
        Ok(())
    }

    const OBJECTS: &str = r#"
        <oleObjects>
          <mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">
            <mc:Choice Requires="x14">
              <oleObject shapeId="4099" progId="Document" r:id="object">
                <objectPr defaultSize="0" r:id="preview">
                  <anchor moveWithCells="1">
                    <from><xdr:col>0</xdr:col><xdr:row>0</xdr:row><xdr:colOff>0</xdr:colOff><xdr:rowOff>0</xdr:rowOff></from>
                    <to><xdr:col>7</xdr:col><xdr:row>50</xdr:row><xdr:colOff>295275</xdr:colOff><xdr:rowOff>57150</xdr:rowOff></to>
                  </anchor>
                </objectPr>
              </oleObject>
            </mc:Choice>
            <mc:Fallback><oleObject shapeId="4099" progId="Document" r:id="object"/></mc:Fallback>
          </mc:AlternateContent>
        </oleObjects>"#;

    fn workbook(path: &Path, metadata: &str, preview: bool, external: bool) -> Result<()> {
        let mut zip = zip::ZipWriter::new(File::create(path)?);
        let sheet = format!(
            r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:xdr="http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing"><sheetData><row r="1"><c r="A1"><v>7</v></c></row></sheetData>{metadata}</worksheet>"#
        );
        let mode = if external {
            " TargetMode=\"External\""
        } else {
            ""
        };
        let target = if external {
            "https://example.invalid/object"
        } else {
            "../embeddings/object.bin"
        };
        let preview_rel = if preview {
            r#"<Relationship Id="preview" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/preview.emf"/>"#
        } else {
            ""
        };
        let relationships = format!(
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="object" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject" Target="{target}"{mode}/>{preview_rel}</Relationships>"#
        );
        for (name, bytes) in [
            (
                "xl/workbook.xml",
                r#"<workbook><sheets><sheet name="Data" r:id="sheet"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<Relationships><Relationship Id="sheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            ("xl/worksheets/sheet1.xml", &sheet),
            ("xl/worksheets/_rels/sheet1.xml.rels", &relationships),
            ("xl/embeddings/object.bin", "embedded payload"),
            ("xl/media/preview.emf", "preview bytes, metadata test only"),
        ] {
            zip.start_file(name, zip::write::FileOptions::default())?;
            zip.write_all(bytes.as_bytes())?;
        }
        zip.finish()?;
        Ok(())
    }

    #[test]
    fn observes_choice_fallback_anchor_and_part_hashes_without_qualifying() -> Result<()> {
        let root = std::env::temp_dir().join(format!("ole-observations-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&root)?;
        let path = root.join("input.xlsx");
        workbook(&path, OBJECTS, true, false)?;
        let data = inspect(&path, "Data")?;
        assert_eq!(data.objects.len(), 2);
        assert_eq!(data.objects[0].anchor["to.row"], 50);
        assert_eq!(data.objects[0].anchor["to.colOff"], 295275);
        assert_eq!(data.objects[0].child_attributes["anchor"][0]["moveWithCells"], "1");
        assert!(data.objects[1].properties.is_none());
        assert_eq!(data.relationships.len(), 2);
        assert_eq!(
            data.relationships["object"].target,
            "xl/embeddings/object.bin"
        );
        assert_eq!(
            data.relationships["object"].sha256.as_deref(),
            Some(format!("{:x}", Sha256::digest(b"embedded payload")).as_str())
        );
        assert!(data.namespaces["xmlns:r"]
            .contains("http://schemas.openxmlformats.org/officeDocument/2006/relationships"));
        assert!(serde_json::to_value(data)?.get("qualified").is_none());
        std::fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn external_parts_are_recorded_without_access_and_missing_relations_fail() -> Result<()> {
        let root = std::env::temp_dir().join(format!("ole-external-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&root)?;
        let path = root.join("input.xlsx");
        workbook(&path, OBJECTS, true, true)?;
        let data = inspect(&path, "Data")?;
        assert!(data.relationships["object"].external);
        assert!(data.relationships["object"].sha256.is_none());
        workbook(&path, OBJECTS, false, false)?;
        assert!(inspect(&path, "Data")
            .unwrap_err()
            .to_string()
            .contains("missing relationship"));
        std::fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn retains_repeated_child_properties_and_unknown_attributes() -> Result<()> {
        let xml = br#"<worksheet><oleObject autoLoad="1"><anchor moveWithCells="1" sizeWithCells="0"/><anchor unknown="value"/></oleObject></worksheet>"#;
        let (records, _) = objects(&xml[..])?;
        assert_eq!(records[0].attributes["autoLoad"], "1");
        let anchors = &records[0].child_attributes["anchor"];
        assert_eq!(anchors.len(), 2);
        assert_eq!(anchors[0]["sizeWithCells"], "0");
        assert_eq!(anchors[1]["unknown"], "value");
        let serialized = serde_json::to_value(&records[0])?;
        assert_eq!(serialized["child_attributes"]["anchor"][1]["unknown"], "value");
        Ok(())
    }

    #[test]
    fn malformed_or_duplicate_coordinates_are_errors() {
        for input in [
            r#"<worksheet><oleObject><anchor><from><row>1</row><row>2</row></from></anchor></oleObject></worksheet>"#,
            r#"<worksheet><oleObject><anchor><from><row>unknown</row></from></anchor></oleObject></worksheet>"#,
        ] {
            assert!(objects(input.as_bytes()).is_err());
        }
    }

    #[test]
    fn observations_resolve_inherited_and_rebound_namespaces_per_object() -> Result<()> {
        let xml = br#"<worksheet xmlns="main" xmlns:r="relationships"><wrapper xmlns="foreign"><oleObject r:id="object"><objectPr xmlns="main" xmlns:r="foreign" r:id="preview"/><anchor><xdr:row>2</xdr:row></anchor></oleObject></wrapper><oleObject r:id="object"/></worksheet>"#;
        let (data, _) = objects(xml.as_slice())?;
        assert_eq!(data.len(), 2);
        assert_eq!(
            data[0].resolved_namespaces.element_namespaces["oleObject"],
            BTreeSet::from([Some("foreign".into())])
        );
        assert_eq!(
            data[0].resolved_namespaces.element_namespaces["objectPr"],
            BTreeSet::from([Some("main".into())])
        );
        assert_eq!(
            data[0].resolved_namespaces.element_namespaces["xdr:row"],
            BTreeSet::from([None])
        );
        assert_eq!(
            data[0].resolved_namespaces.relationship_namespaces,
            BTreeSet::from([Some("relationships".into()), Some("foreign".into()),])
        );
        assert_eq!(
            data[1].resolved_namespaces.element_namespaces["oleObject"],
            BTreeSet::from([Some("main".into())])
        );
        assert_eq!(
            data[1].resolved_namespaces.relationship_namespaces,
            BTreeSet::from([Some("relationships".into())])
        );
        Ok(())
    }

    #[test]
    #[ignore = "Requires XML_DIAG_LEFT, OLE_DIAG_SHEET and XML_DIAG_OUTPUT retained metadata paths"]
    fn inspect_retained_ole_metadata() -> Result<()> {
        let input = std::env::var("XML_DIAG_LEFT")?;
        let sheet = std::env::var("OLE_DIAG_SHEET")?;
        let output = std::env::var("XML_DIAG_OUTPUT")?;
        let observation = inspect(Path::new(&input), &sheet)?;
        std::fs::write(output, serde_json::to_vec_pretty(&observation)?)?;
        Ok(())
    }
}

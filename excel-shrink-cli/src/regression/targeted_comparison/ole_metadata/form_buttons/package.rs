//! Close every worksheet-owned button relationship before native qualification.
use super::super::{
    attributes, mixed_static_package::relationships, namespaces::Namespaces, Relationship,
};
use super::{drawing, read_vml, worksheet, Frame as VmlFrame};
use crate::regression::{
    office_plan::formula_worksheet_parts,
    streaming_xml::{self, Event},
    xml_views::Kind,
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

const PACKAGE_REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const OFFICE_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const CONTROL_NS: &str = "http://schemas.microsoft.com/office/spreadsheetml/2009/9/main";
// VML anchor offsets use 96-dpi pixels; DrawingML stores 914400 EMUs per inch.
const EMUS_PER_VML_PIXEL: u32 = 9525;

#[derive(Debug, Serialize)]
pub(in crate::regression::targeted_comparison) struct Frame {
    pub control: worksheet::Control,
    pub vml: VmlFrame,
    pub drawing: drawing::Frame,
    pub control_part: String,
    pub control_part_sha256: String,
}

pub(in crate::regression::targeted_comparison) fn read(
    path: &Path,
    sheet: &str,
) -> Result<Vec<Frame>> {
    let mut archive = ZipArchive::new(File::open(path)?)?;
    require_unambiguous_passive_parts(&mut archive)?;
    let parts: Vec<_> = formula_worksheet_parts(&mut archive)?
        .into_iter()
        .filter_map(|(name, part)| (name == sheet).then_some(part))
        .collect();
    ensure!(parts.len() == 1, "Missing or ambiguous button worksheet");
    let part = &parts[0];
    let controls = worksheet::read(&read_part(&mut archive, part, 32 * 1024 * 1024)?)?;
    let relations = relationships(&mut archive, part)?;
    let targets: BTreeSet<_> = relations
        .values()
        .map(|relation| relation.target.as_str())
        .collect();
    ensure!(
        targets.len() == relations.len(),
        "Button relationship targets alias"
    );
    let drawing = require_relationship(&relations, &controls.drawing_relationship, "drawing")?;
    let legacy = require_relationship(&relations, &controls.legacy_relationship, "vmlDrawing")?;
    ensure!(
        drawing.target != legacy.target,
        "DrawingML and VML targets alias"
    );
    let mut expected = BTreeSet::from([
        controls.drawing_relationship.clone(),
        controls.legacy_relationship.clone(),
    ]);
    for control in &controls.controls {
        ensure!(
            expected.insert(control.relationship_id.clone()),
            "Button relationship roles alias"
        );
        require_relationship(&relations, &control.relationship_id, "ctrlProp")?;
    }
    for (id, relation) in &relations {
        if expected.contains(id) {
            continue;
        }
        ensure!(
            internal(relation, "printerSettings"),
            "Additional or external button worksheet relationship"
        );
        ensure!(
            relation.target.starts_with("xl/printerSettings/") && relation.target.ends_with(".bin"),
            "Unknown printer settings part family"
        );
        ensure!(
            archive.by_name(&relation.target)?.size() <= 2 * 1024 * 1024,
            "Printer settings exceed budget"
        );
        ensure!(
            relationships(&mut archive, &relation.target)?.is_empty(),
            "Printer settings have relationships"
        );
    }
    let drawing_bytes = read_part(&mut archive, &drawing.target, 1024 * 1024)?;
    let vml_bytes = read_part(&mut archive, &legacy.target, 1024 * 1024)?;
    ensure!(
        relationships(&mut archive, &drawing.target)?.is_empty()
            && relationships(&mut archive, &legacy.target)?.is_empty(),
        "Button representation has additional relationships"
    );
    let drawings = drawing::read(&drawing_bytes)?;
    let vml = read_vml(&vml_bytes)?;
    let mut drawings: BTreeMap<_, _> = drawings
        .into_iter()
        .map(|frame| (frame.shape_id, frame))
        .collect();
    let mut vml: BTreeMap<_, _> = vml
        .into_iter()
        .map(|frame| (frame.shape_id, frame))
        .collect();
    ensure!(
        drawings.len() == controls.controls.len() && vml.len() == controls.controls.len(),
        "Unmatched button representation objects"
    );
    let mut property_targets = BTreeSet::new();
    let mut frames = Vec::new();
    for control in controls.controls {
        let drawing = drawings
            .remove(&control.shape_id)
            .context("Button DrawingML identity missing")?;
        let vml = vml
            .remove(&control.shape_id)
            .context("Button VML identity missing")?;
        ensure!(
            drawing.name == control.name
                && drawing.caption == vml.caption
                && control.macro_reference == vml.macro_reference,
            "Button representation identity, text or action differs"
        );
        require_matching_anchors(&control, &drawing, &vml)?;
        let relation = require_relationship(&relations, &control.relationship_id, "ctrlProp")?;
        ensure!(
            property_targets.insert(relation.target.clone()),
            "Button property targets alias"
        );
        let properties = read_part(&mut archive, &relation.target, 64 * 1024)?;
        require_button_properties(&properties)?;
        ensure!(
            relationships(&mut archive, &relation.target)?.is_empty(),
            "Button properties have relationships"
        );
        frames.push(Frame {
            control,
            vml,
            drawing,
            control_part: relation.target.clone(),
            control_part_sha256: format!("{:x}", Sha256::digest(&properties)),
        });
    }
    ensure!(
        drawings.is_empty() && vml.is_empty(),
        "Unmatched button objects remain"
    );
    Ok(frames)
}

pub(super) fn internal(relation: &Relationship, kind: &str) -> bool {
    !relation.external
        && relation.element_namespace.as_deref() == Some(PACKAGE_REL)
        && relation.kind == format!("{OFFICE_REL}/{kind}")
}

pub(super) fn require_relationship<'a>(
    relations: &'a BTreeMap<String, Relationship>,
    id: &str,
    kind: &str,
) -> Result<&'a Relationship> {
    let relation = relations.get(id).context("Button relationship missing")?;
    ensure!(
        internal(relation, kind),
        "Unknown or external button relationship role"
    );
    Ok(relation)
}

pub(super) fn read_part(archive: &mut ZipArchive<File>, part: &str, budget: u64) -> Result<Vec<u8>> {
    let mut entry = archive.by_name(part)?;
    ensure!(
        entry.size() <= budget,
        "Button metadata part exceeds byte budget"
    );
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes)?;
    super::super::super::shared_string_append::require_known_processing_instructions(&bytes)?;
    Ok(bytes)
}

fn require_unambiguous_passive_parts(archive: &mut ZipArchive<File>) -> Result<()> {
    let names = super::super::package_parts::canonical_names(archive)?;
    super::super::package_parts::require_passive(&names, &BTreeSet::new())
}

pub(super) fn require_button_properties(bytes: &[u8]) -> Result<()> {
    let mut namespaces = Namespaces::default();
    let mut root = false;
    streaming_xml::scan(bytes, |event| {
        match event {
            Event::Tag(tag) => {
                namespaces.observe(tag)?;
                if tag.kind == Kind::End {
                    return Ok(());
                }
                ensure!(
                    !root
                        && tag.depth == 0
                        && tag.local() == b"formControlPr"
                        && namespaces.element(tag.name)?.as_deref() == Some(CONTROL_NS),
                    "Unknown button property node"
                );
                let attrs = attributes(tag.attrs)?
                    .into_iter()
                    .filter(|(key, _)| key != "xmlns" && !key.starts_with("xmlns:"))
                    .collect();
                super::exact_attributes(
                    &super::Node {
                        attrs,
                        text: String::new(),
                    },
                    &[("objectType", "Button"), ("lockText", "1")],
                )?;
                root = true;
            }
            Event::Text(bytes) => ensure!(
                bytes.iter().all(u8::is_ascii_whitespace),
                "Unexpected button property text"
            ),
            Event::Cdata(_) => anyhow::bail!("Unsupported button property CDATA"),
        }
        Ok(())
    })?;
    ensure!(root, "Empty button property part");
    Ok(())
}

pub(super) fn require_matching_anchors(
    control: &worksheet::Control,
    drawing: &drawing::Frame,
    vml: &VmlFrame,
) -> Result<()> {
    for (endpoint, coordinates, base) in [("from", drawing.from, 0), ("to", drawing.to, 4)] {
        let expected = [
            vml.anchor[base],
            vml.anchor[base + 1]
                .checked_mul(EMUS_PER_VML_PIXEL)
                .context("VML horizontal offset overflows")?,
            vml.anchor[base + 2],
            vml.anchor[base + 3]
                .checked_mul(EMUS_PER_VML_PIXEL)
                .context("VML vertical offset overflows")?,
        ];
        ensure!(
            coordinates == expected,
            "VML and DrawingML button anchors disagree"
        );
        for (index, coordinate) in ["col", "colOff", "row", "rowOff"].into_iter().enumerate() {
            ensure!(
                control
                    .compatibility_anchor
                    .get(&format!("{endpoint}.{coordinate}"))
                    == Some(&Some(coordinates[index])),
                "Missing or disagreeing worksheet compatibility anchor"
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, io::Write};

    fn fixture_parts() -> BTreeMap<String, Vec<u8>> {
        let worksheet = include_bytes!("../fixtures/acropora-form-button-worksheet.xml").to_vec();
        let drawing = include_bytes!("../fixtures/acropora-form-button-drawing.xml").to_vec();
        let vml = include_bytes!("../fixtures/acropora-form-buttons.vml").to_vec();
        let properties =
            format!("<formControlPr xmlns=\"{CONTROL_NS}\" objectType=\"Button\" lockText=\"1\"/>")
                .into_bytes();
        let relations = format!(r#"<Relationships xmlns="{PACKAGE_REL}">
<Relationship Id="rId1" Type="{OFFICE_REL}/printerSettings" Target="../printerSettings/printerSettings2.bin"/>
<Relationship Id="rId2" Type="{OFFICE_REL}/drawing" Target="../drawings/drawing2.xml"/>
<Relationship Id="rId3" Type="{OFFICE_REL}/vmlDrawing" Target="../drawings/vmlDrawing2.vml"/>
<Relationship Id="rId4" Type="{OFFICE_REL}/ctrlProp" Target="../ctrlProps/ctrlProp3.xml"/>
<Relationship Id="rId5" Type="{OFFICE_REL}/ctrlProp" Target="../ctrlProps/ctrlProp4.xml"/>
</Relationships>"#).into_bytes();
        BTreeMap::from([
            ("xl/workbook.xml".into(), br#"<workbook><sheets><sheet name="MainMenu" r:id="sheet"/></sheets></workbook>"#.to_vec()),
            ("xl/_rels/workbook.xml.rels".into(), br#"<Relationships><Relationship Id="sheet" Target="worksheets/sheet2.xml"/></Relationships>"#.to_vec()),
            ("xl/worksheets/sheet2.xml".into(), worksheet),
            ("xl/worksheets/_rels/sheet2.xml.rels".into(), relations),
            ("xl/drawings/drawing2.xml".into(), drawing),
            ("xl/drawings/vmlDrawing2.vml".into(), vml),
            ("xl/ctrlProps/ctrlProp3.xml".into(), properties.clone()),
            ("xl/ctrlProps/ctrlProp4.xml".into(), properties),
            ("xl/printerSettings/printerSettings2.bin".into(), vec![0]),
        ])
    }

    fn inspect_fixture(parts: BTreeMap<String, Vec<u8>>) -> Result<Vec<Frame>> {
        let root =
            std::env::temp_dir().join(format!("form-button-package-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root)?;
        let path = root.join("metadata.xlsx");
        let mut output = zip::ZipWriter::new(File::create(&path)?);
        for (name, data) in parts {
            output.start_file(name, zip::write::FileOptions::default())?;
            output.write_all(&data)?;
        }
        output.finish()?;
        let result = read(&path, "MainMenu");
        fs::remove_dir_all(&root)?;
        result
    }

    fn replace(parts: &mut BTreeMap<String, Vec<u8>>, name: &str, before: &str, after: &str) {
        let original = String::from_utf8(parts[name].clone()).unwrap();
        assert!(
            original.contains(before),
            "Counterexample did not change {name}"
        );
        parts.insert(name.into(), original.replace(before, after).into_bytes());
    }

    #[test]
    fn complete_package_correspondence_preserves_every_button() -> Result<()> {
        let frames = inspect_fixture(fixture_parts())?;
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].control.name, "Button 12");
        assert_eq!(frames[0].vml.caption, frames[0].drawing.caption);
        assert_eq!(frames[0].vml.geometry.left, 243.0);
        let mut changed = fixture_parts();
        replace(
            &mut changed,
            "xl/drawings/vmlDrawing2.vml",
            "View Data",
            "WRONG LABEL",
        );
        replace(
            &mut changed,
            "xl/drawings/drawing2.xml",
            "View Data",
            "WRONG LABEL",
        );
        assert_eq!(inspect_fixture(changed)?[0].drawing.caption, "WRONG LABEL");
        Ok(())
    }

    #[test]
    fn missing_mismatched_external_and_additional_package_features_retain_fallback() {
        let mut cases = Vec::new();
        let mut missing = fixture_parts();
        missing.remove("xl/ctrlProps/ctrlProp3.xml");
        cases.push(missing);
        for (part, before, after) in [
            (
                "xl/drawings/vmlDrawing2.vml",
                "View Data",
                "Different caption",
            ),
            (
                "xl/ctrlProps/ctrlProp3.xml",
                "objectType=\"Button\"",
                "objectType=\"Checkbox\"",
            ),
            (
                "xl/worksheets/_rels/sheet2.xml.rels",
                "../ctrlProps/ctrlProp4.xml",
                "../ctrlProps/ctrlProp3.xml",
            ),
            (
                "xl/worksheets/_rels/sheet2.xml.rels",
                "Id=\"rId4\"",
                "Id=\"rId4\" TargetMode=\"External\"",
            ),
            (
                "xl/worksheets/_rels/sheet2.xml.rels",
                "Id=\"rId4\"",
                "Id=\"rId4\" xmlnsFake=\"unknown\"",
            ),
            (
                "xl/worksheets/_rels/sheet2.xml.rels",
                "</Relationships>",
                "unknown text</Relationships>",
            ),
            (
                "xl/drawings/drawing2.xml",
                "<xdr:row>9</xdr:row>",
                "<xdr:row>8</xdr:row>",
            ),
        ] {
            let mut changed = fixture_parts();
            replace(&mut changed, part, before, after);
            cases.push(changed);
        }
        let mut additional = fixture_parts();
        additional.insert("xl/drawings/_rels/drawing2.xml.rels".into(), format!(
            "<Relationships xmlns=\"{PACKAGE_REL}\"><Relationship Id=\"external\" Type=\"{OFFICE_REL}/hyperlink\" Target=\"https://example.invalid\" TargetMode=\"External\"/></Relationships>"
        ).into_bytes());
        cases.push(additional);
        let mut active = fixture_parts();
        active.insert("xl/vbaProject.bin".into(), vec![0]);
        cases.push(active);
        for parts in cases {
            assert!(inspect_fixture(parts).is_err());
        }
    }

    #[test]
    fn only_the_closed_button_property_record_is_supported() -> Result<()> {
        let original =
            format!("<formControlPr xmlns=\"{CONTROL_NS}\" objectType=\"Button\" lockText=\"1\"/>");
        require_button_properties(original.as_bytes())?;
        for changed in [
            original.replace("Button", "Checkbox"),
            original.replace("lockText=\"1\"", "lockText=\"0\""),
            original.replace(CONTROL_NS, "urn:foreign"),
            original.replace("/>", "><unknown/></formControlPr>"),
            original.replace("lockText=\"1\"", "lockText=\"1\" unknown=\"1\""),
            format!("{original}{original}"),
        ] {
            assert_ne!(changed, original);
            assert!(require_button_properties(changed.as_bytes()).is_err());
        }
        Ok(())
    }
}

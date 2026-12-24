//! Join complete control representations before a ZIP/package or native coverage gate.
//! Relationship IDs here identify supplied parts; their ZIP targets and roles
//! still require package closure. This function never grants capture coverage.
use super::{properties, Frame};
use crate::regression::targeted_comparison::ole_metadata::form_buttons::{
    read_selection_controls, read_selection_drawing, SelectionDrawingAnchor,
};
use anyhow::{ensure, Context, Result};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Serialize)]
pub(in crate::regression::targeted_comparison) struct Control {
    pub shape_id: u32,
    pub name: String,
    pub property_relationship: String,
    pub property_attributes: BTreeMap<String, String>,
    pub vml: Frame,
    pub compatibility_anchor: BTreeMap<String, Option<u32>>,
}

#[derive(Debug, Serialize)]
pub(in crate::regression::targeted_comparison) struct Metadata {
    pub drawing_relationship: String,
    pub legacy_relationship: String,
    pub controls: Vec<Control>,
    pub drawing_anchors: Vec<SelectionDrawingAnchor>,
}

pub(super) fn read(
    worksheet: &[u8],
    vml: &[u8],
    drawing: &[u8],
    property_parts: &BTreeMap<String, Vec<u8>>,
) -> Result<Metadata> {
    let worksheet = read_selection_controls(worksheet)?;
    let frames = super::read(vml)?;
    let mut frames: BTreeMap<_, _> = frames
        .into_iter()
        .map(|frame| (frame.shape_id, frame))
        .collect();
    let drawing_anchors = read_selection_drawing(drawing)?;
    let proxies: BTreeMap<_, _> = drawing_anchors
        .iter()
        .flat_map(|anchor| &anchor.objects)
        .filter(|object| object.kind == "control_proxy")
        .map(|object| (object.shape_id, object))
        .collect();
    let worksheet_ids: BTreeSet<_> = worksheet
        .controls
        .iter()
        .map(|control| control.shape_id)
        .collect();
    ensure!(
        frames.keys().copied().collect::<BTreeSet<_>>() == worksheet_ids
            && proxies.keys().copied().collect::<BTreeSet<_>>() == worksheet_ids,
        "Missing or additional control representation"
    );
    let property_ids: BTreeSet<_> = worksheet
        .controls
        .iter()
        .map(|control| control.relationship_id.as_str())
        .collect();
    ensure!(
        property_parts
            .keys()
            .map(String::as_str)
            .collect::<BTreeSet<_>>()
            == property_ids,
        "Missing or additional control property part"
    );
    let mut controls = Vec::new();
    for control in worksheet.controls {
        let frame = frames
            .remove(&control.shape_id)
            .context("Missing VML control identity")?;
        let proxy = proxies[&control.shape_id];
        ensure!(
            proxy.hidden_proxy && proxy.name == control.name,
            "Control proxy visibility or name differs"
        );
        ensure!(
            control.macro_reference.is_empty(),
            "Selection control has an action"
        );
        let captions: Vec<_> = frame
            .caption
            .iter()
            .map(|text| html_caption_text(text))
            .collect();
        ensure!(
            proxy.captions == captions,
            "Control representation captions differ"
        );
        require_compatibility_anchor(&control.compatibility_anchor, &frame.anchor)?;
        let properties = properties::read(&property_parts[&control.relationship_id])?;
        properties::require_matching_vml(&properties, &frame)?;
        controls.push(Control {
            shape_id: control.shape_id,
            name: control.name,
            property_relationship: control.relationship_id,
            property_attributes: properties,
            vml: frame,
            compatibility_anchor: control.compatibility_anchor,
        });
    }
    Ok(Metadata {
        drawing_relationship: worksheet.drawing_relationship,
        legacy_relationship: worksheet.legacy_relationship,
        controls,
        drawing_anchors,
    })
}

fn html_caption_text(text: &str) -> String {
    // The closed VML template has ordinary HTML div/font text, with no preformatted
    // whitespace styling. Preserve NBSP and all other non-HTML whitespace.
    text.split(|character| matches!(character, ' ' | '\t' | '\n' | '\r' | '\u{000c}'))
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn require_compatibility_anchor(
    actual: &BTreeMap<String, Option<u32>>,
    anchor: &[u32; 8],
) -> Result<()> {
    // Both are legacy compatibility coordinates, not native group placement.
    // VML offsets are 96-dpi pixels; worksheet compatibility offsets are EMUs.
    for (index, key) in [
        "from.col",
        "from.colOff",
        "from.row",
        "from.rowOff",
        "to.col",
        "to.colOff",
        "to.row",
        "to.rowOff",
    ]
    .iter()
    .enumerate()
    {
        let value = actual
            .get(*key)
            .copied()
            .flatten()
            .context("Missing control compatibility coordinate")?;
        let expected = u64::from(anchor[index]) * if index % 2 == 1 { 9525 } else { 1 };
        ensure!(
            u64::from(value) == expected,
            "Worksheet and VML compatibility anchors differ"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHEET: &[u8] = include_bytes!("../fixtures/raspberry-selection-worksheet.xml");
    const DRAWING: &[u8] = include_bytes!("../fixtures/raspberry-selection-drawing.xml");

    fn property_parts() -> Result<BTreeMap<String, Vec<u8>>> {
        let fixture: serde_json::Value = serde_json::from_slice(include_bytes!(
            "../fixtures/raspberry-control-properties.json"
        ))?;
        fixture
            .as_array()
            .unwrap()
            .iter()
            .map(|item| {
                Ok((
                    item["relationship_id"]
                        .as_str()
                        .context("Fixture relationship missing")?
                        .to_owned(),
                    item["xml"].as_str().unwrap().as_bytes().to_vec(),
                ))
            })
            .collect()
    }

    #[test]
    fn joins_every_actual_control_and_preserves_chart_group_metadata() -> Result<()> {
        let metadata = read(SHEET, super::super::TEMPLATE, DRAWING, &property_parts()?)?;
        assert_eq!(metadata.controls.len(), 18);
        assert_eq!(metadata.drawing_anchors.len(), 18);
        assert_eq!(
            metadata
                .drawing_anchors
                .iter()
                .map(|anchor| anchor.objects.len())
                .sum::<usize>(),
            28
        );
        assert_eq!(metadata.controls[0].name, "Option Button 5");
        Ok(())
    }

    #[test]
    fn mismatched_caption_anchor_and_missing_properties_are_rejected() -> Result<()> {
        let parts = property_parts()?;
        let drawing = std::str::from_utf8(DRAWING)?;
        let changed = drawing.replace(">Canada<", ">OTHER<");
        assert_ne!(changed, drawing);
        assert!(read(SHEET, super::super::TEMPLATE, changed.as_bytes(), &parts).is_err());
        let mut missing = parts.clone();
        missing.remove("rId4");
        assert!(read(SHEET, super::super::TEMPLATE, DRAWING, &missing).is_err());
        let actual = read(SHEET, super::super::TEMPLATE, DRAWING, &parts)?;
        let control = &actual.controls[0];
        let mut coordinates = control.compatibility_anchor.clone();
        coordinates.insert("from.col".into(), Some(control.vml.anchor[0] + 1));
        assert!(require_compatibility_anchor(&coordinates, &control.vml.anchor).is_err());
        Ok(())
    }

    #[test]
    fn html_indentation_collapses_but_nonbreaking_spaces_remain_distinct() {
        assert_eq!(html_caption_text("\n United\n   States\t"), "United States");
        assert_eq!(
            html_caption_text("\u{00a0}United\u{00a0}States\u{00a0}"),
            "\u{00a0}United\u{00a0}States\u{00a0}"
        );
    }
}

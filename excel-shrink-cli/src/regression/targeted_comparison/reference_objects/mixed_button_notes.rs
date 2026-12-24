//! Complete paired native note/control censuses for the mixed metadata family.
//! Geometry checks alone still need renderer/pixel-control qualification.
use super::{closed_note_anchors, contains, Geometry, NativeObject};
use crate::regression::targeted_comparison::ole_metadata::ExternalButtonNotePackage;
use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
struct Census {
    complete: bool,
    source: String,
    sheet: String,
    owned_excel_pid: u32,
    owned_excel_started_unix_ms: u64,
    top_level_shape_count: usize,
    objects: Vec<Shape>,
}

#[derive(Deserialize)]
struct Shape {
    shape_id: u32,
    name: String,
    shape_kind: u32,
    visible: i32,
    rotation: f64,
    geometry: Geometry,
    parent_shape_ids: Vec<u32>,
    form_control_type: Option<u32>,
}

pub(in crate::regression::targeted_comparison) fn required_envelope(
    inventory: &Value,
    sheet: &str,
    package: &ExternalButtonNotePackage,
) -> Result<Geometry> {
    ensure!(
        inventory["ok"] == true,
        "Mixed native object request failed"
    );
    let census: Census = serde_json::from_value(inventory["legacy_controls"].clone())
        .context("Mixed native control census missing")?;
    let notes = &inventory["legacy_notes"];
    let count = package.buttons.len() + package.notes.len();
    ensure!(
        !package.buttons.is_empty() && !package.notes.is_empty() && count <= 256,
        "Incomplete or excessive mixed source family"
    );
    ensure!(
        census.complete
            && census.source == "native_com"
            && census.sheet == sheet
            && census.owned_excel_pid > 0
            && census.owned_excel_started_unix_ms > 0
            && census.top_level_shape_count == count
            && census.objects.len() == count
            && notes["owned_excel_pid"].as_u64() == Some(u64::from(census.owned_excel_pid))
            && notes["owned_excel_started_unix_ms"].as_u64()
                == Some(census.owned_excel_started_unix_ms),
        "Mixed censuses are incomplete, unrelated or from different Excel instances"
    );
    let buttons: BTreeMap<_, _> = package
        .buttons
        .iter()
        .map(|frame| (frame.control.shape_id, frame))
        .collect();
    let note_ids: BTreeSet<_> = package.notes.iter().map(|frame| frame.shape_id).collect();
    ensure!(
        buttons.len() == package.buttons.len()
            && note_ids.len() == package.notes.len()
            && buttons.keys().all(|id| !note_ids.contains(id)),
        "Mixed source identities alias"
    );
    let mut identities = BTreeSet::new();
    let mut names = BTreeSet::new();
    for shape in &census.objects {
        ensure!(
            shape.shape_id > 0
                && identities.insert(shape.shape_id)
                && !shape.name.is_empty()
                && shape.name.len() <= 256
                && names.insert(&shape.name)
                && shape.parent_shape_ids.is_empty()
                && shape.rotation == 0.0,
            "Mixed native identities, grouping or rotation differ"
        );
        let geometry = shape.geometry.validate()?;
        if let Some(frame) = buttons.get(&shape.shape_id) {
            ensure!(
                shape.name == frame.control.name
                    && shape.shape_kind == 8
                    && shape.form_control_type == Some(0)
                    && shape.visible == -1
                    && !geometry.empty()
                    && geometry == frame.vml.geometry.validate()?,
                "Mixed native button identity, subtype, visibility or bounds differ"
            );
        } else {
            ensure!(
                note_ids.contains(&shape.shape_id)
                    && shape.shape_kind == 4
                    && shape.form_control_type.is_none()
                    && shape.visible == 0,
                "Visible or unknown object in mixed native census"
            );
        }
    }
    let anchors = closed_note_anchors(notes, sheet, &package.notes, package.buttons.len())?;
    // Office.js compatibility coordinates can differ from COM/VML points.
    // Capture their padded union after matching identities; keep both raw
    // observations in the report rather than discarding either rectangle.
    let mut required = button_envelope(inventory, package)?;
    for anchor in anchors {
        let right = (required.left + required.width).max(anchor.left + anchor.width);
        let bottom = (required.top + required.height).max(anchor.top + anchor.height);
        required.left = required.left.min(anchor.left);
        required.top = required.top.min(anchor.top);
        required.width = right - required.left;
        required.height = bottom - required.top;
    }
    required.validate()
}

fn button_envelope(inventory: &Value, package: &ExternalButtonNotePackage) -> Result<Geometry> {
    let objects: Vec<NativeObject> = serde_json::from_value(inventory["objects"].clone())
        .context("Mixed Office.js button inventory missing")?;
    ensure!(
        objects.len() == package.buttons.len(),
        "Mixed Office.js object census differs"
    );
    let mut ids = BTreeSet::new();
    let mut rectangles = Vec::new();
    for frame in &package.buttons {
        let matches: Vec<_> = objects
            .iter()
            .filter(|object| object.name == frame.control.name)
            .collect();
        ensure!(
            matches.len() == 1,
            "Missing or duplicated mixed Office.js button"
        );
        let object = matches[0];
        let id = uuid::Uuid::parse_str(
            object
                .shape_id
                .as_deref()
                .context("Office.js button creation identity missing")?,
        )?;
        let expected = uuid::Uuid::parse_str(&frame.drawing.creation_id)?;
        ensure!(
            ids.insert(id)
                && id == expected
                && object.kind == "Unsupported"
                && object.rotation == 0.0,
            "Mixed Office.js button identity, kind or rotation differs"
        );
        let native = object.geometry.validate()?;
        let source = frame.vml.geometry.validate()?;
        ensure!(
            !native.empty() && !source.empty(),
            "Empty mixed button rectangle"
        );
        rectangles.extend([source, native]);
    }
    let left = (rectangles
        .iter()
        .map(|area| area.left)
        .fold(f64::INFINITY, f64::min)
        - 2.0)
        .max(0.0);
    let top = (rectangles
        .iter()
        .map(|area| area.top)
        .fold(f64::INFINITY, f64::min)
        - 2.0)
        .max(0.0);
    let right = rectangles
        .iter()
        .map(|area| area.left + area.width)
        .fold(0.0, f64::max)
        + 2.0;
    let bottom = rectangles
        .iter()
        .map(|area| area.top + area.height)
        .fold(0.0, f64::max)
        + 2.0;
    Geometry {
        left,
        top,
        width: right - left,
        height: bottom - top,
    }
    .validate()
}

pub(in crate::regression::targeted_comparison) fn validate(
    inventory: &Value,
    sheet: &str,
    areas: &[Geometry],
    package: &ExternalButtonNotePackage,
) -> Result<()> {
    let required = required_envelope(inventory, sheet, package)?;
    for area in areas {
        area.validate()?;
    }
    ensure!(
        areas.iter().any(|area| contains(*area, required)),
        "Mixed buttons or note indicators extend outside capture coverage"
    );
    Ok(())
}

#[cfg(test)]
mod tests;

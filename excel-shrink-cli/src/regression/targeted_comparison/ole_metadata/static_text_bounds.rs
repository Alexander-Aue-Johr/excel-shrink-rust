//! Compute a conservative frame/text union after source-package qualification.
//!
//! This module checks native correspondence and finite geometry only. Its caller
//! must first close the literal-text styles, effects and worksheet relationships;
//! these measurements alone do not authorize a capture exclusion.
use super::super::capture_layout::Geometry;
use anyhow::{ensure, Context, Result};
use serde_json::Value;
use std::collections::BTreeSet;

const MAX_OBJECTS: usize = 32;
const MAX_TEXT_UNITS: u32 = 65_536;
const MAX_COORDINATE_POINTS: f64 = 1_000_000_000.0;
// The native overflow witness checked four export pixels at 96 dpi (three points).
const PADDING_POINTS: f64 = 3.0;

#[derive(Clone, Debug)]
pub(super) enum Kind {
    TextBox { utf16_length: u32, word_wrap: bool },
    Button,
}

#[derive(Clone, Debug)]
pub(super) struct Object {
    pub shape_id: u32,
    pub name: String,
    pub source_geometry: Geometry,
    pub kind: Kind,
}

/// Keep source frames, live frames and actual text extents in the same envelope.
/// The owned-session transport must bind this response to the saved workbook.
pub(super) fn required_envelope(
    inventory: &Value,
    sheet: &str,
    source: &[Object],
) -> Result<Geometry> {
    validate_inventory(inventory, sheet, source.len())?;
    let objects = inventory["objects"]
        .as_array()
        .context("Missing native objects")?;
    let mut identities = BTreeSet::new();
    let mut names = BTreeSet::new();
    let mut envelope = None;
    for expected in source {
        ensure!(
            expected.shape_id > 0
                && identities.insert(expected.shape_id)
                && !expected.name.is_empty()
                && expected.name.len() <= 512
                && names.insert(expected.name.as_str()),
            "Ambiguous static text source identity"
        );
        let matches: Vec<_> = objects
            .iter()
            .filter(|object| object["shape_id"].as_u64() == Some(u64::from(expected.shape_id)))
            .collect();
        ensure!(
            matches.len() == 1,
            "Missing or repeated native static object"
        );
        let object = matches[0];
        ensure!(
            object["name"].as_str() == Some(expected.name.as_str())
                && object["parent_shape_ids"]
                    .as_array()
                    .is_some_and(Vec::is_empty)
                && object["rotation"].as_f64() == Some(0.0)
                && matches!(object["visible"].as_i64(), Some(-1 | 0)),
            "Static object name, parent, rotation or visibility is unqualified"
        );
        let frame = parse_rectangle(&object["geometry"], false)?;
        ensure!(
            !frame.empty(),
            "Collapsed static object needs conservative fallback"
        );
        let stored = expected.source_geometry.validate()?;
        if !stored.empty() {
            include_padded(&mut envelope, stored)?;
        }
        include_padded(&mut envelope, frame)?;
        match expected.kind {
            Kind::TextBox {
                utf16_length,
                word_wrap,
            } => {
                ensure!(
                    object["shape_kind"].as_u64() == Some(17),
                    "Native object is not a textbox"
                );
                include_padded(
                    &mut envelope,
                    read_text_bounds(object, utf16_length, word_wrap)?,
                )?;
            }
            Kind::Button => {
                ensure!(
                    object["shape_kind"].as_u64() == Some(8)
                        && object["form_control_type"].as_u64() == Some(0),
                    "Native object is not a closed command button"
                );
            }
        }
    }
    envelope.context("Empty static text envelope")
}

fn validate_inventory(inventory: &Value, sheet: &str, count: usize) -> Result<()> {
    ensure!(
        (1..=MAX_OBJECTS).contains(&count),
        "Static text object budget exceeded"
    );
    let objects = inventory["objects"]
        .as_array()
        .context("Missing native object array")?;
    ensure!(
        inventory["complete"].as_bool() == Some(true)
            && inventory["source"].as_str() == Some("native_com")
            && inventory["sheet"].as_str() == Some(sheet)
            && inventory["owned_excel_pid"]
                .as_u64()
                .is_some_and(|pid| pid > 0)
            && inventory["owned_excel_started_unix_ms"]
                .as_u64()
                .is_some_and(|birth| birth > 0)
            && inventory["top_level_shape_count"].as_u64() == Some(count as u64)
            && objects.len() == count,
        "Incomplete or mismatched native static text census"
    );
    Ok(())
}

fn read_text_bounds(object: &Value, length: u32, word_wrap: bool) -> Result<Geometry> {
    ensure!(
        (1..=MAX_TEXT_UNITS).contains(&length),
        "Static textbox text exceeds budget"
    );
    let text = &object["text_bounds"];
    ensure!(
        text["complete"].as_bool() == Some(true)
            && text["source"].as_str() == Some("native_com_text_range2")
            && text["units"].as_str() == Some("points")
            && text["capture_bounds_qualified"].as_bool() == Some(false)
            && text["text_length"].as_u64() == Some(u64::from(length))
            && text["has_text"].as_i64() == Some(-1)
            && text["word_wrap"].as_i64() == Some(if word_wrap { -1 } else { 0 })
            && text["auto_size"].as_i64() == Some(0),
        "TextRange2 identity, layout or completeness is unqualified"
    );
    let bounds = parse_rectangle(&text["geometry"], true)?;
    ensure!(
        !bounds.empty(),
        "Nonempty source text has empty native bounds"
    );
    Ok(bounds)
}

fn parse_rectangle(value: &Value, text_can_extend_off_sheet: bool) -> Result<Geometry> {
    validate_rectangle(
        serde_json::from_value(value.clone())?,
        text_can_extend_off_sheet,
    )
}

fn validate_rectangle(rectangle: Geometry, text_can_extend_off_sheet: bool) -> Result<Geometry> {
    ensure!(
        [
            rectangle.left,
            rectangle.top,
            rectangle.width,
            rectangle.height
        ]
        .iter()
        .all(|number| number.is_finite() && number.abs() <= MAX_COORDINATE_POINTS)
            && rectangle.width >= 0.0
            && rectangle.height >= 0.0
            && (rectangle.left + rectangle.width).abs() <= MAX_COORDINATE_POINTS
            && (rectangle.top + rectangle.height).abs() <= MAX_COORDINATE_POINTS,
        "Invalid static text rectangle"
    );
    if !text_can_extend_off_sheet {
        rectangle.validate()?;
    }
    Ok(rectangle)
}

fn include_padded(envelope: &mut Option<Geometry>, rectangle: Geometry) -> Result<()> {
    let rectangle = validate_rectangle(rectangle, true)?;
    let left = (rectangle.left - PADDING_POINTS).max(0.0);
    let top = (rectangle.top - PADDING_POINTS).max(0.0);
    let right = (rectangle.left + rectangle.width + PADDING_POINTS).max(0.0);
    let bottom = (rectangle.top + rectangle.height + PADDING_POINTS).max(0.0);
    *envelope = Some(match *envelope {
        None => Geometry {
            left,
            top,
            width: right - left,
            height: bottom - top,
        },
        Some(previous) => {
            let start_left = previous.left.min(left);
            let start_top = previous.top.min(top);
            Geometry {
                left: start_left,
                top: start_top,
                width: (previous.left + previous.width).max(right) - start_left,
                height: (previous.top + previous.height).max(bottom) - start_top,
            }
        }
    });
    Ok(())
}

#[cfg(test)]
#[path = "static_text_bounds_tests.rs"]
mod tests;

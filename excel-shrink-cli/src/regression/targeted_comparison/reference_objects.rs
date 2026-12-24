//! Native object bounds qualify an explicit reference area without using selector proofs.
use super::{capture_layout::Geometry, host::ExcelHost, telemetry::Telemetry, Candidate, LaneId};
use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::Path;

mod mixed_static;
mod chart_frames;
mod form_buttons;
mod mixed_button_notes;
pub(super) use mixed_button_notes::required_envelope as required_mixed_button_note_envelope;
pub(super) use mixed_button_notes::validate as validate_mixed_button_note_sheet;
pub(super) use form_buttons::required_envelope as required_form_button_envelope;
pub(super) use form_buttons::validate as validate_form_button_sheet;
pub(super) use chart_frames::validate as validate_chart_frame_sheet;
pub(super) use chart_frames::required_envelope as required_chart_frame_envelope;
pub(super) use mixed_static::validate as validate_mixed_static_sheet;
pub(super) use mixed_static::required_envelope as required_mixed_static_envelope;

#[derive(Deserialize)]
struct NativeObject {
    #[serde(default)]
    shape_id: Option<String>,
    name: String,
    kind: String,
    rotation: f64,
    geometry: Geometry,
}

fn matches_horizontal_frame(object: &NativeObject, line: &super::ole_metadata::LineFrame) -> bool {
    object.kind == line.native_kind()
        && object.name == line.name
        && object.rotation == 0.0
        && line.matches_horizontal_geometry(object.geometry)
        && object.geometry.height == 0.0
        && object.geometry.top.is_finite()
        && object.geometry.top >= 0.0
}

pub(super) fn verify(
    host: &mut ExcelHost,
    regions: &[Candidate],
    telemetry: &Telemetry,
    receipt: &mut Value,
    workbooks: [&Path; 2],
) -> Result<()> {
    receipt["object_coverage"] = json!([]);
    let sheets: BTreeSet<_> = regions.iter().map(|region| &region.sheet).collect();
    for (index, lane) in [LaneId::O, LaneId::SD].into_iter().enumerate() {
        for sheet in &sheets {
            let areas: Vec<_> = regions
                .iter()
                .filter(|region| &region.sheet == *sheet)
                .cloned()
                .collect();
            let measured = host.measure_ranges(&[(lane, areas)], telemetry)?;
            let inventory = host.reference_objects(lane, sheet, telemetry)?;
            // Retain the native observation even when qualification fails.
            receipt["object_coverage"]
                .as_array_mut()
                .unwrap()
                .push(json!({
                    "lane":lane.key(),"sheet":sheet,"inventory":inventory,"areas":measured[0],
                }));
            let observation = receipt["object_coverage"]
                .as_array_mut()
                .unwrap()
                .last_mut()
                .unwrap();
            let has_form_controls = match super::ole_metadata::inspect(workbooks[index], sheet) {
                Ok(metadata) => {
                    let has_form_controls = metadata.has_form_controls();
                    observation["ole_metadata"] = serde_json::to_value(metadata)?;
                    has_form_controls
                }
                Err(error) => {
                    observation["ole_metadata_error"] = json!(format!("{error:#}"));
                    return Err(error.context("Read native reference OLE metadata"));
                }
            };
            if has_form_controls {
                match super::ole_metadata::form_button_frames(workbooks[index], sheet) {
                    Ok(frames) => {
                        observation["form_button_frames"] = serde_json::to_value(&frames)?;
                        form_buttons::validate(&inventory, &measured[0], &frames)?;
                    }
                    Err(standard_error) => {
                        let package = super::ole_metadata::read_external_button_note_package(workbooks[index], sheet)
                            .with_context(|| format!("Mixed control package rejected; standard family: {standard_error:#}"))?;
                        let mixed_inventory = host.mixed_button_note_objects(lane, sheet, telemetry)?;
                        observation["unaugmented_inventory"] = inventory.clone();
                        observation["inventory"] = mixed_inventory.clone();
                        observation["mixed_button_note_package"] = serde_json::to_value(&package)?;
                        mixed_button_notes::validate(&mixed_inventory, sheet, &measured[0], &package)?;
                    }
                }
                continue;
            }
            let lines = if inventory["objects"].as_array().is_some_and(|objects| {
                objects.iter().any(|object| matches!(object["kind"].as_str(), Some("GeometricShape" | "TextBox")))
            }) {
                super::ole_metadata::line_frames(workbooks[index], sheet)?
            } else {
                Vec::new()
            };
            observation["line_frames"] = serde_json::to_value(&lines)?;
            validate_with_lines(&inventory, &measured[0], &lines)?;
        }
    }
    Ok(())
}

#[cfg(test)]
fn validate(inventory: &Value, areas: &[Geometry]) -> Result<()> {
    validate_with_lines(inventory, areas, &[])
}

/// Background-tail qualification accounts for every object through the closed line family.
pub(super) fn validate_line_sheet(
    inventory: &Value,
    areas: &[Geometry],
    lines: &[super::ole_metadata::LineFrame],
) -> Result<()> {
    let objects = inventory["objects"].as_array().context("Native object inventory missing")?;
    ensure!(
        !lines.is_empty() && objects.len() == lines.len(),
        "Native sheet contains objects outside the closed horizontal-frame family");
    validate_with_lines(inventory, areas, lines)
}

fn validate_with_lines(
    inventory: &Value,
    areas: &[Geometry],
    lines: &[super::ole_metadata::LineFrame],
) -> Result<()> {
    let objects: Vec<NativeObject> = serde_json::from_value(
        inventory
            .get("objects")
            .context("Native object inventory missing")?
            .clone(),
    )?;
    if !lines.is_empty() {
        let native_line_count = objects.iter()
            .filter(|object| matches!(object.kind.as_str(), "GeometricShape" | "TextBox"))
            .count();
        let all_lines_match = lines.iter().all(|line| {
            objects.iter().filter(|object| {
                matches_horizontal_frame(object, line)
            }).count() == 1
        });
        ensure!(
            lines.len() == native_line_count && all_lines_match,
            "Line XML and native identities do not correspond one-to-one"
        );
    }
    for object in &objects {
        if matches!(object.kind.as_str(), "GeometricShape" | "TextBox") && object.rotation == 0.0 {
            if let Some(line) = lines.iter().find(|line| {
                matches_horizontal_frame(object, line)
            }) {
                // Include half the stroke and two points of rasterization context.
                let padding = line.stroke_points / 2.0 + 2.0;
                // Excel may resolve a row anchor at a different height than the
                // stored transform. Capture both positions, including stroke.
                let left = (line.geometry.left.min(object.geometry.left) - padding).max(0.0);
                let top = (line.geometry.top.min(object.geometry.top) - padding).max(0.0);
                let envelope = Geometry {
                    left,
                    top,
                    width: (line.geometry.left + line.geometry.width)
                        .max(object.geometry.left + object.geometry.width) + padding - left,
                    height: line.geometry.top.max(object.geometry.top) + padding - top,
                }.validate()?;
                ensure!(
                    areas.iter().any(|area| contains(*area, envelope)),
                    "Reference line {} extends outside its padded supplied rectangle",
                    object.name
                );
                continue;
            }
        }
        // Excel also exposes chart containers as Unsupported shapes. Accept an
        // alias only when the named native chart has exactly the same rectangle.
        if object.kind == "Unsupported"
            && object.rotation == 0.0
            && objects.iter().any(|chart| {
                chart.kind == "Chart"
                    && chart.name == object.name
                    && chart.geometry == object.geometry
            })
        {
            continue;
        }
        ensure!(
            matches!(object.kind.as_str(), "Image" | "Chart"),
            "Reference object {} has unsupported kind {}",
            object.name,
            object.kind
        );
        ensure!(
            object.rotation == 0.0,
            "Rotated reference object requires a separate envelope"
        );
        let bounds = object.geometry.validate()?;
        ensure!(
            areas.iter().any(|area| contains(*area, bounds)),
            "Reference object {} extends outside a single supplied rectangle",
            object.name
        );
    }
    Ok(())
}

/// One closed stored preview must match the complete native inventory exactly.
pub(super) fn validate_preview_sheet(
    inventory: &Value,
    areas: &[Geometry],
    frames: &[super::ole_metadata::PreviewFrame],
) -> Result<()> {
    let objects: Vec<NativeObject> = serde_json::from_value(
        inventory.get("objects").context("Native object inventory missing")?.clone(),
    )?;
    ensure!(objects.len() == 1 && frames.len() == 1, "Mixed or missing native preview objects");
    let object = &objects[0];
    let frame = &frames[0];
    ensure!(
        object.kind == "Unsupported" && object.name == frame.name
            && object.rotation == 0.0 && object.geometry == frame.geometry,
        "Native preview identity or geometry differs from closed metadata"
    );
    let geometry = frame.geometry.validate()?;
    ensure!(!geometry.empty(), "Empty native preview frame");
    // The closed VML template permits only its default stroke. Two points
    // cover that stroke plus rasterization context on every side.
    let left = (geometry.left - 2.0).max(0.0);
    let top = (geometry.top - 2.0).max(0.0);
    let padded = Geometry {
        left, top,
        width: geometry.left + geometry.width + 2.0 - left,
        height: geometry.top + geometry.height + 2.0 - top,
    }.validate()?;
    ensure!(areas.iter().any(|area| contains(*area, padded)),
        "Native preview extends outside the padded capture rectangle");
    Ok(())
}

fn contains(area: Geometry, object: Geometry) -> bool {
    object.left >= area.left
        && object.top >= area.top
        && object.left + object.width <= area.left + area.width
        && object.top + object.height <= area.top + area.height
}

/// Hidden note bodies may be excluded only after a complete native observation.
/// Their anchor cells remain inside the measured area to retain note indicators.
pub(super) fn validate_note_sheet(
    inventory: &Value,
    sheet: &str,
    areas: &[Geometry],
    frames: &[super::ole_metadata::NoteFrame],
) -> Result<()> {
    validate_picture_note_sheet(inventory, sheet, areas, frames, &[])
}

/// Every picture remains captured, including a padded union of XML/native bounds.
/// Only independently confirmed hidden note bodies may lie outside that area.
pub(super) fn validate_picture_note_sheet(
    inventory: &Value,
    sheet: &str,
    areas: &[Geometry],
    frames: &[super::ole_metadata::NoteFrame],
    pictures: &[super::ole_metadata::PictureFrame],
) -> Result<()> {
    ensure!(!frames.is_empty(), "Mixed note family requires note frames");
    validate_picture_and_note_inventory(inventory, sheet, areas, frames, pictures)
}

pub(super) fn validate_picture_sheet(
    inventory: &Value,
    sheet: &str,
    areas: &[Geometry],
    pictures: &[super::ole_metadata::PictureFrame],
) -> Result<()> {
    ensure!(inventory["ok"] == true, "Native picture inventory failed");
    ensure!(!pictures.is_empty(), "Picture family requires picture frames");
    validate_picture_and_note_inventory(inventory, sheet, areas, &[], pictures)
}

fn validate_picture_and_note_inventory(
    inventory: &Value,
    sheet: &str,
    areas: &[Geometry],
    frames: &[super::ole_metadata::NoteFrame],
    pictures: &[super::ole_metadata::PictureFrame],
) -> Result<()> {
    let objects = inventory["objects"].as_array().context("Native objects missing")?;
    ensure!(objects.len() == pictures.len(), "Native picture object count differs");
    let anchors = closed_note_anchors(&inventory["legacy_notes"], sheet, frames, pictures.len())?;
    for area in areas { area.validate()?; }
    let mut picture_names = BTreeSet::new();
    for picture in pictures {
        ensure!(picture_names.insert(&picture.name), "Duplicate XML picture name");
        let matches: Vec<_> = objects.iter()
            .filter(|object| object["name"].as_str() == Some(picture.name.as_str()))
            .collect();
        ensure!(matches.len() == 1, "Picture XML/native identities do not correspond");
        let object: NativeObject = serde_json::from_value(matches[0].clone())?;
        ensure!(object.kind == "Image" && object.rotation == 0.0, "Unsupported native picture kind or rotation");
        let xml = picture.geometry.validate()?;
        let native = object.geometry.validate()?;
        let left = (xml.left.min(native.left) - 2.0).max(0.0);
        let top = (xml.top.min(native.top) - 2.0).max(0.0);
        let envelope = Geometry {
            left, top,
            width: (xml.left + xml.width).max(native.left + native.width) + 2.0 - left,
            height: (xml.top + xml.height).max(native.top + native.height) + 2.0 - top,
        }.validate()?;
        ensure!(areas.iter().any(|area| contains(*area, envelope)), "Picture exceeds padded capture area");
    }
    for anchor in anchors {
        ensure!(areas.iter().any(|area| contains(*area, anchor)),
            "Legacy-note indicator lies outside the measured area");
    }
    Ok(())
}

/// Share the complete note census rule across picture and button families.
/// Every non-note shape must be independently closed by the caller's family.
fn closed_note_anchors(
    native: &Value,
    sheet: &str,
    frames: &[super::ole_metadata::NoteFrame],
    other_shape_count: usize,
) -> Result<Vec<Geometry>> {
    let expected_shapes = frames.len().checked_add(other_shape_count)
        .context("Legacy-note shape count overflows")?;
    let notes = native["notes"].as_array().context("Native legacy notes missing")?;
    ensure!(
        native["complete"] == true
            && native["source"] == "native_com"
            && native["sheet"] == sheet
            && matches!(native["display_comment_indicator"].as_i64(), Some(0 | -1))
            && native["owned_excel_pid"].as_u64().is_some_and(|pid| pid > 0)
            && native["owned_excel_started_unix_ms"].as_u64().is_some_and(|birth| birth > 0)
            && frames.len() <= 512
            && notes.len() == frames.len()
            && native["note_count"].as_u64() == Some(frames.len() as u64)
            && native["shape_count"].as_u64() == Some(expected_shapes as u64),
        "Incomplete or mixed native legacy-note inventory"
    );
    let mut anchors = Vec::new();
    let mut identities = BTreeSet::new();
    for note in notes {
        let identity = (
            note["shape_id"].as_u64().context("Note shape identity missing")?,
            note["row"].as_u64().context("Note row missing")?,
            note["column"].as_u64().context("Note column missing")?,
        );
        ensure!(
            identities.insert(identity)
                && frames.iter().filter(|frame| {
                    identity == (u64::from(frame.shape_id), u64::from(frame.row), u64::from(frame.column))
                }).count() == 1
                && note["visible"] == false
                && note["shape_visible"].as_i64() == Some(0)
                && note["shape_kind"].as_i64() == Some(4),
            "Visible, duplicate or unmatched native legacy note"
        );
        let anchor: Geometry = serde_json::from_value(note["anchor_geometry"].clone())?;
        let anchor = anchor.validate()?;
        anchors.push(anchor);
    }
    Ok(anchors)
}

#[cfg(test)]
mod tests {
    #[test]
    fn pure_picture_requires_a_complete_zero_note_census_and_padded_bounds() -> Result<()> {
        use super::super::ole_metadata::PictureFrame;
        let picture = PictureFrame {
            name: "Picture 2".into(),
            image_relationship: "rId1".into(),
            geometry: Geometry { left: 10.0, top: 10.0, width: 20.0, height: 20.0 },
            anchor_last_row: 3,
            anchor_last_column: 3,
        };
        let inventory = serde_json::json!({
            "ok": true,
            "objects": [{"name": "Picture 2", "kind": "Image", "rotation": 0,
                "geometry": picture.geometry}],
            "legacy_notes": {"complete": true, "source": "native_com", "sheet": "Pictures",
                "display_comment_indicator": 0, "owned_excel_pid": 1,
                "owned_excel_started_unix_ms": 1, "notes": [], "note_count": 0, "shape_count": 1}
        });
        let area = Geometry { left: 0.0, top: 0.0, width: 50.0, height: 50.0 };
        validate_picture_sheet(&inventory, "Pictures", &[area], std::slice::from_ref(&picture))?;
        let mut failed = inventory.clone();
        failed["ok"] = serde_json::json!(false);
        assert!(validate_picture_sheet(&failed, "Pictures", &[area],
            std::slice::from_ref(&picture)).is_err());
        assert!(validate_picture_note_sheet(&inventory, "Pictures", &[area], &[],
            std::slice::from_ref(&picture)).is_err());
        for (key, value) in [
            ("complete", serde_json::json!(false)),
            ("note_count", serde_json::json!(1)),
            ("shape_count", serde_json::json!(2)),
            ("owned_excel_pid", serde_json::json!(0)),
        ] {
            let mut changed = inventory.clone();
            changed["legacy_notes"][key] = value;
            assert!(validate_picture_sheet(&changed, "Pictures", &[area],
                std::slice::from_ref(&picture)).is_err(), "{key}");
        }
        assert!(validate_picture_sheet(&inventory, "Pictures", &[picture.geometry], &[picture]).is_err());
        Ok(())
    }
    use super::*;

    #[test]
    fn clipped_textbox_requires_exact_native_kind_and_padded_coverage() -> Result<()> {
        let frame = super::super::ole_metadata::LineFrame {
            kind: super::super::ole_metadata::FrameKind::ClippedZeroHeightTextBox,
            name: "Text Box 14".into(),
            geometry: Geometry { left: 0.0, top: 77.25, width: 164.25, height: 0.0 },
            stroke_points: 0.0,
        };
        let inventory = json!({"objects":[{
            "name":"Text Box 14", "kind":"GeometricShape", "rotation":0.0,
            "geometry":{"left":0.0,"top":77.25,"width":164.25,"height":0.0}
        }]});
        let area = Geometry { left: 0.0, top: 70.0, width: 200.0, height: 20.0 };
        validate_line_sheet(&inventory, &[area], std::slice::from_ref(&frame))?;
        let mut wrong_kind = inventory.clone();
        wrong_kind["objects"][0]["kind"] = json!("TextBox");
        assert!(validate_line_sheet(&wrong_kind, &[area], std::slice::from_ref(&frame)).is_err());
        let mut positive_height = inventory.clone();
        positive_height["objects"][0]["geometry"]["height"] = json!(1.0);
        assert!(validate_line_sheet(&positive_height, &[area], std::slice::from_ref(&frame)).is_err());
        let clipped_area = Geometry { height: 8.0, ..area };
        assert!(validate_line_sheet(&inventory, &[clipped_area], std::slice::from_ref(&frame)).is_err());
        let fractional = super::super::ole_metadata::LineFrame {
            geometry: Geometry { width: 164.24055118110238, ..frame.geometry },
            ..frame
        };
        let mut serialized = inventory.clone();
        serialized["objects"][0]["geometry"]["width"] = json!(164.240551181102);
        validate_line_sheet(&serialized, &[area], std::slice::from_ref(&fractional))?;
        serialized["objects"][0]["geometry"]["width"] = json!(164.25);
        assert!(validate_line_sheet(&serialized, &[area], std::slice::from_ref(&fractional)).is_err());
        Ok(())
    }

    #[test]
    fn mixed_pictures_and_notes_require_complete_native_census_and_padding() -> Result<()> {
        let pictures = [super::super::ole_metadata::PictureFrame {
            name: "Logo".into(), image_relationship: "rId1".into(),
            geometry: Geometry { left: 10.0, top: 10.0, width: 100.0, height: 50.0 },
            anchor_last_row: 5, anchor_last_column: 3,
        }];
        let notes = [super::super::ole_metadata::NoteFrame { shape_id: 1026, row: 3, column: 3 }];
        let area = Geometry { left: 0.0, top: 0.0, width: 200.0, height: 100.0 };
        let inventory = json!({"objects":[{"name":"Logo","kind":"Image","rotation":0,
            "geometry":pictures[0].geometry}],"legacy_notes":{
            "complete":true,"source":"native_com","sheet":"Mixed",
            "display_comment_indicator":-1,"owned_excel_pid":123,"owned_excel_started_unix_ms":1234,
            "note_count":1,"shape_count":2,"notes":[{"shape_id":1026,"row":3,"column":3,
                "visible":false,"shape_visible":0,"shape_kind":4,
                "anchor_geometry":{"top":30,"left":100,"width":50,"height":15}}]}});
        validate_picture_note_sheet(&inventory, "Mixed", &[area], &notes, &pictures)?;
        assert!(validate_note_sheet(&inventory, "Mixed", &[area], &notes).is_err());
        assert!(validate_picture_note_sheet(&inventory, "Mixed", &[pictures[0].geometry], &notes, &pictures).is_err());
        for (field, value) in [("kind", json!("Chart")), ("name", json!("Unknown")), ("rotation", json!(1))] {
            let mut changed = inventory.clone();
            changed["objects"][0][field] = value;
            assert!(validate_picture_note_sheet(&changed, "Mixed", &[area], &notes, &pictures).is_err());
        }
        let mut visible = inventory.clone();
        visible["legacy_notes"]["notes"][0]["visible"] = json!(true);
        assert!(validate_picture_note_sheet(&visible, "Mixed", &[area], &notes, &pictures).is_err());
        let mut extra = inventory.clone();
        extra["objects"].as_array_mut().unwrap().push(inventory["objects"][0].clone());
        assert!(validate_picture_note_sheet(&extra, "Mixed", &[area], &notes, &pictures).is_err());
        let mut moved = inventory.clone();
        moved["objects"][0]["geometry"]["left"] = json!(500);
        assert!(validate_picture_note_sheet(&moved, "Mixed", &[area], &notes, &pictures).is_err());
        Ok(())
    }

    #[test]
    fn hidden_notes_require_complete_native_identity_and_anchor_coverage() -> Result<()> {
        let frame = super::super::ole_metadata::NoteFrame { shape_id: 1026, row: 3, column: 3 };
        let area = Geometry { top: 0.0, left: 0.0, width: 400.0, height: 200.0 };
        let inventory = json!({"objects":[],"legacy_notes":{
            "complete":true,"source":"native_com","sheet":"Notes",
            "display_comment_indicator":-1,"owned_excel_pid":123,"owned_excel_started_unix_ms":1234,
            "note_count":1,"shape_count":1,"notes":[{
                "shape_id":1026,"row":3,"column":3,"visible":false,
                "shape_visible":0,"shape_kind":4,
                "anchor_geometry":{"top":30,"left":100,"width":50,"height":15}
            }]
        }});
        let frames = [frame];
        validate_note_sheet(&inventory, "Notes", &[area], &frames)?;
        for (key, value) in [
            ("complete", json!(false)), ("source", json!("officejs")),
            ("sheet", json!("Other")), ("display_comment_indicator", json!(1)),
            ("note_count", json!(2)), ("shape_count", json!(2)),
            ("owned_excel_pid", json!(0)), ("notes", json!([])),
        ] {
            let mut changed = inventory.clone();
            changed["legacy_notes"][key] = value;
            assert!(validate_note_sheet(&changed, "Notes", &[area], &frames).is_err(), "{key}");
        }
        for (key, value) in [
            ("visible", json!(true)), ("shape_visible", json!(-1)),
            ("shape_kind", json!(1)), ("shape_id", json!(1027)),
            ("row", json!(4)), ("column", json!(4)),
            ("anchor_geometry", json!({"top":300,"left":100,"width":50,"height":15})),
        ] {
            let mut changed = inventory.clone();
            changed["legacy_notes"]["notes"][0][key] = value;
            assert!(validate_note_sheet(&changed, "Notes", &[area], &frames).is_err(), "{key}");
        }
        assert!(validate_note_sheet(&json!({"objects":[]}), "Notes", &[area], &frames).is_err());
        Ok(())
    }

    #[test]
    #[ignore = "Requires LEGACY_NOTE_NATIVE_PROOF retained native observations"]
    fn retained_native_notes_accept_hidden_and_reject_visible_bodies() -> Result<()> {
        let proof: Value = serde_json::from_slice(&std::fs::read(
            std::env::var("LEGACY_NOTE_NATIVE_PROOF")?,
        )?)?;
        let observations = proof["observations"].as_array().context("Observations missing")?;
        assert_eq!(observations.len(), 6);
        let area = Geometry { top: 0.0, left: 0.0, width: 1000.0, height: 1000.0 };
        let frames = [super::super::ole_metadata::NoteFrame { shape_id: 1026, row: 3, column: 3 }];
        for observation in observations {
            let inventory = json!({"objects":[],"legacy_notes":observation["legacy_notes"]});
            let accepted = validate_note_sheet(&inventory, "Note fixture", &[area], &frames).is_ok();
            assert_eq!(accepted, observation["mode"] != 1, "{observation}");
            assert_eq!(observation["officejs_object_count"], 0);
        }
        Ok(())
    }

    #[test]
    fn qualified_pdf_icon_requires_exact_native_identity_and_padding() -> Result<()> {
        let frame = super::super::ole_metadata::PreviewFrame {
            name: "Object 2".into(),
            geometry: Geometry { left: 65.25, top: 114.75, width: 114.0, height: 85.5 },
            anchor_last_row: 15,
            anchor_last_column: 3,
        };
        let inventory = json!({"objects":[{
            "name":frame.name,"kind":"Unsupported","rotation":0,"geometry":frame.geometry,
        }]});
        let area = Geometry { left: 0.0, top: 0.0, width: 600.0, height: 330.0 };
        let frames = std::slice::from_ref(&frame);
        validate_preview_sheet(&inventory, &[area], frames)?;
        assert!(validate_preview_sheet(&inventory, &[frame.geometry], frames).is_err());
        assert!(validate_preview_sheet(&json!({"objects":[]}), &[area], frames).is_err());
        for (key, value) in [("name", json!("Other")), ("kind", json!("Image")), ("rotation", json!(1))] {
            let mut changed = inventory.clone();
            changed["objects"][0][key] = value;
            assert!(validate_preview_sheet(&changed, &[area], frames).is_err());
        }
        let mut moved = inventory.clone();
        moved["objects"][0]["geometry"]["left"] = json!(66);
        assert!(validate_preview_sheet(&moved, &[area], frames).is_err());
        let mut extra = inventory.clone();
        extra["objects"].as_array_mut().unwrap().push(inventory["objects"][0].clone());
        assert!(validate_preview_sheet(&extra, &[area], frames).is_err());
        Ok(())
    }

    #[test]
    #[ignore = "Requires LINE_DIAG_REFERENCE with the retained Abwasser native inventory"]
    fn retained_abwasser_inventory_matches_closed_line_frames() -> Result<()> {
        let path = std::path::PathBuf::from(std::env::var("LINE_DIAG_REFERENCE")?);
        let report: Value = serde_json::from_slice(&std::fs::read(&path)?)?;
        let workbook = path.parent().context("Missing reference directory")?.join("original.xlsx");
        assert_eq!(
            crate::regression::artifact_cache::hash_file(&workbook)?,
            report["original_rebuilt_sha256"].as_str().context("Missing rebuilt identity")?,
        );
        let observation = &report["object_coverage"][0];
        assert_eq!(observation["sheet"], "Inhalt");
        let lines = super::super::ole_metadata::line_frames(&workbook, "Inhalt")?;
        assert_eq!(lines.len(), 2);
        let areas: Vec<Geometry> = serde_json::from_value(observation["areas"].clone())?;
        validate_with_lines(&observation["inventory"], &areas, &lines)?;
        validate_line_sheet(&observation["inventory"], &areas, &lines)?;
        Ok(())
    }

    #[test]
    fn qualified_lines_need_matching_native_frames_and_stroke_margin() -> Result<()> {
        let line = super::super::ole_metadata::LineFrame {
            kind: super::super::ole_metadata::FrameKind::Line,
            name: "Line 1".into(),
            geometry: Geometry { top: 10.0, left: 10.0, width: 70.0, height: 0.0 },
            stroke_points: 0.85,
        };
        let inventory = json!({"objects":[{
            "name":"Line 1", "kind":"GeometricShape", "rotation":0,
            "geometry":line.geometry,
        }]});
        let area = Geometry { top: 0.0, left: 0.0, width: 100.0, height: 100.0 };
        validate_with_lines(&inventory, &[area], std::slice::from_ref(&line))?;
        validate_line_sheet(&inventory, &[area], std::slice::from_ref(&line))?;
        let mut extra = inventory.clone();
        extra["objects"].as_array_mut().unwrap().push(json!({"kind":"Image"}));
        assert!(validate_line_sheet(&extra, &[area], std::slice::from_ref(&line)).is_err());
        assert!(validate_line_sheet(&json!({"objects":[]}), &[area], &[]).is_err());
        assert!(validate(&inventory, &[area]).is_err());
        assert!(validate_with_lines(&inventory, &[line.geometry], std::slice::from_ref(&line)).is_err());
        let mut moved = inventory.clone();
        moved["objects"][0]["geometry"]["top"] = json!(11);
        validate_with_lines(&moved, &[area], std::slice::from_ref(&line))?;
        moved["objects"][0]["geometry"]["top"] = json!(99);
        assert!(validate_with_lines(&moved, &[area], std::slice::from_ref(&line)).is_err());
        moved["objects"][0]["geometry"]["top"] = json!(11);
        moved["objects"][0]["geometry"]["width"] = json!(71);
        assert!(validate_with_lines(&moved, &[area], std::slice::from_ref(&line)).is_err());
        let mut rotated = inventory;
        rotated["objects"][0]["rotation"] = json!(45);
        assert!(validate_with_lines(&rotated, &[area], &[line]).is_err());
        Ok(())
    }

    #[test]
    fn six_point_line_requires_its_full_stroke_and_rasterization_margin() -> Result<()> {
        let line = super::super::ole_metadata::LineFrame {
            kind: super::super::ole_metadata::FrameKind::Line,
            name: "Thick line".into(),
            geometry: Geometry { left: 10.0, top: 10.0, width: 70.0, height: 0.0 },
            stroke_points: 6.0,
        };
        let inventory = json!({"objects": [{
            "name": line.name, "kind": "GeometricShape", "rotation": 0,
            "geometry": line.geometry,
        }]});
        let full = Geometry { left: 5.0, top: 5.0, width: 80.0, height: 10.0 };
        validate_line_sheet(&inventory, &[full], std::slice::from_ref(&line))?;
        let thin_margin = Geometry { left: 7.5, top: 7.5, width: 75.0, height: 5.0 };
        assert!(validate_line_sheet(&inventory, &[thin_margin], std::slice::from_ref(&line)).is_err());
        let mut shifted = inventory;
        shifted["objects"][0]["geometry"]["top"] = json!(11.0);
        assert!(validate_line_sheet(&shifted, &[full], std::slice::from_ref(&line)).is_err());
        let union = Geometry { height: 11.0, ..full };
        validate_line_sheet(&shifted, &[union], std::slice::from_ref(&line))?;
        Ok(())
    }

    #[test]
    fn zero_length_line_still_requires_a_padded_native_envelope() -> Result<()> {
        let line = super::super::ole_metadata::LineFrame {
            kind: super::super::ole_metadata::FrameKind::Line,
            name: "Point line".into(),
            geometry: Geometry {
                left: 10.0,
                top: 20.0,
                width: 0.0,
                height: 0.0,
            },
            stroke_points: 0.75,
        };
        let inventory = json!({"objects": [{
            "name": line.name, "kind": "GeometricShape", "rotation": 0,
            "geometry": line.geometry,
        }]});
        let area = Geometry {
            left: 0.0,
            top: 0.0,
            width: 30.0,
            height: 40.0,
        };
        validate_line_sheet(&inventory, &[area], std::slice::from_ref(&line))?;
        assert!(validate_line_sheet(
            &inventory, &[line.geometry], std::slice::from_ref(&line),
        ).is_err());
        let mut shifted = inventory.clone();
        shifted["objects"][0]["geometry"]["left"] = json!(11.0);
        assert!(validate_line_sheet(&shifted, &[area], &[line]).is_err());
        Ok(())
    }

    #[test]
    fn only_supported_unrotated_contained_objects_qualify() -> Result<()> {
        let area = Geometry {
            top: 0.0,
            left: 0.0,
            width: 100.0,
            height: 100.0,
        };
        let picture = json!({"name":"logo","kind":"Image","rotation":0,
            "geometry":{"top":10,"left":10,"width":90,"height":90}});
        validate(&json!({"objects":[picture.clone()]}), &[area])?;
        validate(&json!({"objects":[]}), &[area])?;
        for (field, value) in [("kind", json!("Group")), ("rotation", json!(45))] {
            let mut changed = picture.clone();
            changed[field] = value;
            assert!(validate(&json!({"objects":[changed]}), &[area]).is_err());
        }
        let mut outside = picture;
        outside["geometry"]["width"] = json!(91);
        assert!(validate(&json!({"objects":[outside]}), &[area]).is_err());
        assert!(validate(&json!({}), &[area]).is_err());
        let chart = json!({"name":"plot","kind":"Chart","rotation":0,
            "geometry":{"top":10,"left":10,"width":90,"height":90}});
        let mut alias = chart.clone();
        alias["kind"] = json!("Unsupported");
        validate(&json!({"objects":[alias.clone(),chart.clone()]}), &[area])?;
        alias["name"] = json!("other-object");
        assert!(validate(&json!({"objects":[alias,chart]}), &[area]).is_err());
        Ok(())
    }
}

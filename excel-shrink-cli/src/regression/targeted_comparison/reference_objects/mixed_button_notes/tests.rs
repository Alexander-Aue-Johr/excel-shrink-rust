//! Synthetic observation controls, not native renderer qualification.
use super::*;
use crate::regression::targeted_comparison::ole_metadata;
use serde_json::json;
use std::{fs, path::PathBuf};

fn synthetic_inventory(package: &ExternalButtonNotePackage, sheet: &str) -> Value {
    let mut shapes = Vec::new();
    let mut objects = Vec::new();
    let mut notes = Vec::new();
    for frame in &package.buttons {
        shapes.push(
            json!({"shape_id":frame.control.shape_id,"name":frame.control.name,
            "shape_kind":8,"visible":-1,"rotation":0,"parent_shape_ids":[],
            "geometry":frame.vml.geometry,"form_control_type":0}),
        );
        objects.push(
            json!({"name":frame.control.name,"kind":"Unsupported","rotation":0,
            "geometry":frame.vml.geometry,"shape_id":frame.drawing.creation_id}),
        );
    }
    for frame in &package.notes {
        shapes.push(
            json!({"shape_id":frame.shape_id,"name":format!("Note{}",frame.shape_id),
            "shape_kind":4,"visible":0,"rotation":0,"parent_shape_ids":[],
            "geometry":{"left":0,"top":0,"width":10,"height":10}}),
        );
        notes.push(
            json!({"shape_id":frame.shape_id,"row":frame.row,"column":frame.column,
            "visible":false,"shape_visible":0,"shape_kind":4,
            "anchor_geometry":{"left":f64::from(frame.column)*60.0,"top":f64::from(frame.row)*13.0,
                "width":60,"height":13}}),
        );
    }
    json!({"ok":true,"objects":objects,"synthetic_observation":true,
        "legacy_notes":{"complete":true,"source":"native_com","sheet":sheet,
            "owned_excel_pid":123456,"owned_excel_started_unix_ms":10000,
            "display_comment_indicator":-1,"notes":notes,"note_count":package.notes.len(),
            "shape_count":shapes.len()},
        "legacy_controls":{"complete":true,"source":"native_com","sheet":sheet,
            "owned_excel_pid":123456,"owned_excel_started_unix_ms":10000,
            "top_level_shape_count":shapes.len(),"objects":shapes}})
}

#[test]
#[ignore = "Requires hash-bound POWER_EAST_CONTROL_PLAN and POWER_EAST_MIXED_NATIVE_UNIT_OUTPUT"]
fn synthetic_censuses_for_actual_packages_require_every_object_and_indicator() -> Result<()> {
    let plan: Value =
        serde_json::from_slice(&fs::read(std::env::var("POWER_EAST_CONTROL_PLAN")?)?)?;
    let records = plan["records"]
        .as_array()
        .context("Actual inventory missing")?;
    ensure!(records.len() == 4, "Expected four actual saved states");
    let mut observations = Vec::new();
    for record in records {
        let source = PathBuf::from(record["source"].as_str().context("Source missing")?);
        let sha = record["sha256"].as_str().context("Source SHA missing")?;
        ensure!(
            deltasieve_engine::reuse::file_sha256(&source)? == sha,
            "Actual metadata input changed"
        );
        let sheet = record["sheet"].as_str().context("Worksheet missing")?;
        let package = ole_metadata::read_external_button_note_package(&source, sheet)?;
        let inventory = synthetic_inventory(&package, sheet);
        let required = required_envelope(&inventory, sheet, &package)?;
        validate(&inventory, sheet, &[required], &package)?;
        let mut rejected = Vec::new();
        for (label, pointer, replacement) in [
            (
                "incomplete-controls",
                "/legacy_controls/complete",
                json!(false),
            ),
            ("incomplete-notes", "/legacy_notes/complete", json!(false)),
            (
                "different-pid",
                "/legacy_notes/owned_excel_pid",
                json!(123457),
            ),
            (
                "different-birth",
                "/legacy_notes/owned_excel_started_unix_ms",
                json!(10001),
            ),
            (
                "wrong-root-count",
                "/legacy_controls/top_level_shape_count",
                json!(999),
            ),
            (
                "wrong-note-shape-count",
                "/legacy_notes/shape_count",
                json!(999),
            ),
            (
                "wrong-control-subtype",
                "/legacy_controls/objects/0/form_control_type",
                json!(7),
            ),
            (
                "hidden-button",
                "/legacy_controls/objects/0/visible",
                json!(0),
            ),
            (
                "grouped-button",
                "/legacy_controls/objects/0/parent_shape_ids",
                json!([999]),
            ),
            (
                "shifted-button",
                "/legacy_controls/objects/0/geometry/left",
                json!(1),
            ),
            (
                "visible-note-shape",
                "/legacy_controls/objects/2/visible",
                json!(-1),
            ),
            (
                "visible-note-body",
                "/legacy_notes/notes/0/visible",
                json!(true),
            ),
            (
                "unknown-note-id",
                "/legacy_notes/notes/0/shape_id",
                json!(999999),
            ),
            ("wrong-officejs-kind", "/objects/0/kind", json!("Chart")),
        ] {
            let mut changed = inventory.clone();
            let destination = changed
                .pointer_mut(pointer)
                .context("Synthetic mutation path missing")?;
            ensure!(
                *destination != replacement,
                "Synthetic negative control was a no-op"
            );
            *destination = replacement;
            ensure!(
                validate(&changed, sheet, &[required], &package).is_err(),
                "Accepted {label}"
            );
            rejected.push(label);
        }
        let mut missing = inventory.clone();
        missing["legacy_controls"]["objects"]
            .as_array_mut()
            .unwrap()
            .pop();
        ensure!(
            validate(&missing, sheet, &[required], &package).is_err(),
            "Accepted missing object"
        );
        let mut extra = inventory.clone();
        let duplicate = extra["legacy_controls"]["objects"][0].clone();
        extra["legacy_controls"]["objects"]
            .as_array_mut()
            .unwrap()
            .push(duplicate);
        ensure!(
            validate(&extra, sheet, &[required], &package).is_err(),
            "Accepted extra object"
        );
        let button_only = button_envelope(&inventory, &package)?;
        ensure!(
            validate(&inventory, sheet, &[button_only], &package).is_err(),
            "Lost note indicators"
        );
        let clipped = Geometry {
            width: required.width / 2.0,
            ..required
        };
        ensure!(
            validate(&inventory, sheet, &[clipped], &package).is_err(),
            "Accepted clipped family"
        );
        observations.push(json!({"source_sha256":sha,"synthetic_observation":true,
            "required_envelope":required,"rejected_field_mutations":rejected,
            "missing_and_extra_objects_rejected":true,"indicator_omission_rejected":true,
            "clipped_area_rejected":true,"native_renderer_qualification":false}));
    }
    fs::write(
        std::env::var("POWER_EAST_MIXED_NATIVE_UNIT_OUTPUT")?,
        serde_json::to_vec_pretty(&observations)?,
    )?;
    Ok(())
}

#[test]
#[ignore = "Requires POWER_EAST_NATIVE_DISAGREEMENT_CASE and POWER_EAST_NATIVE_DISAGREEMENT_OUTPUT"]
fn retained_native_coordinate_disagreement_requires_both_rectangles() -> Result<()> {
    let case = PathBuf::from(std::env::var("POWER_EAST_NATIVE_DISAGREEMENT_CASE")?);
    let proof: Value = serde_json::from_slice(&fs::read(
        case.parent()
            .context("Case parent missing")?
            .join("proof.json"),
    )?)?;
    let receipt_path = PathBuf::from(
        proof["native_receipt"]
            .as_str()
            .context("Receipt missing")?,
    );
    ensure!(
        deltasieve_engine::reuse::file_sha256(&receipt_path)?
            == proof["native_receipt_sha256"].as_str().unwrap(),
        "Failed native receipt changed"
    );
    let receipt: Value = serde_json::from_slice(&fs::read(receipt_path)?)?;
    ensure!(
        receipt["returncode"] == 1 && receipt["job_counters"]["active_processes"] == 0,
        "Expected closed prior gate refusal"
    );
    let observations: Vec<Value> = serde_json::from_slice(&fs::read(
        case.join("comparison/native-drawing-bounds.json"),
    )?)?;
    let mut checked = Vec::new();
    for observation in observations
        .iter()
        .filter(|value| matches!(value["lane"].as_str(), Some("OR" | "SDR")))
    {
        ensure!(
            observation["reason"]
                == "Native button rectangle differs from closed source point geometry",
            "Unexpected prior refusal"
        );
        let lane = observation["lane"].as_str().unwrap();
        let path = case.join(format!("comparison/{lane}-rebuilt.xlsx"));
        let sha = deltasieve_engine::reuse::file_sha256(&path)?;
        ensure!(
            Some(sha.as_str()) == observation["workbook_sha256"].as_str(),
            "Retained snapshot changed"
        );
        let sheet = observation["sheet"].as_str().context("Sheet missing")?;
        let package = ole_metadata::read_external_button_note_package(&path, sheet)?;
        let inventory = &observation["inventory"];
        let areas: Vec<Geometry> = serde_json::from_value(observation["geometries"].clone())?;
        let required = required_envelope(inventory, sheet, &package)?;
        validate(inventory, sheet, &areas, &package)?;
        let mut differences = Vec::new();
        for frame in &package.buttons {
            let object = inventory["objects"]
                .as_array()
                .unwrap()
                .iter()
                .find(|object| object["name"] == frame.control.name)
                .context("Office.js button missing")?;
            let geometry: Geometry = serde_json::from_value(object["geometry"].clone())?;
            ensure!(
                geometry != frame.vml.geometry,
                "Expected actual coordinate disagreement"
            );
            ensure!(
                contains(required, geometry) && contains(required, frame.vml.geometry),
                "Union lost one rectangle"
            );
            differences.push(json!({"name":frame.control.name,"source_com":frame.vml.geometry,"officejs":geometry}));
        }
        let clipped = Geometry {
            width: required.width - 3.0,
            ..required
        };
        ensure!(
            validate(inventory, sheet, &[clipped], &package).is_err(),
            "Accepted clipped observed union"
        );
        let mut wrong_id = inventory.clone();
        wrong_id["objects"][0]["shape_id"] = json!("{00000000-0000-0000-0000-000000000001}");
        ensure!(
            validate(&wrong_id, sheet, &areas, &package).is_err(),
            "Accepted unrelated Office.js creation ID"
        );
        let mut wrong_com = inventory.clone();
        wrong_com["legacy_controls"]["objects"][0]["geometry"]["left"] = json!(1);
        ensure!(
            validate(&wrong_com, sheet, &areas, &package).is_err(),
            "Relaxed COM/source geometry correspondence"
        );
        checked.push(json!({"lane":lane,"source_sha256":sha,"differences":differences,"required_envelope":required,
            "clipped_union_rejected":true,"unrelated_creation_id_rejected":true,"wrong_com_geometry_rejected":true,
            "recorded_native_observation_only":true,"new_native_pixel_control_pending":true}));
    }
    ensure!(checked.len() == 2, "Expected both saved final states");
    fs::write(
        std::env::var("POWER_EAST_NATIVE_DISAGREEMENT_OUTPUT")?,
        serde_json::to_vec_pretty(&checked)?,
    )?;
    Ok(())
}

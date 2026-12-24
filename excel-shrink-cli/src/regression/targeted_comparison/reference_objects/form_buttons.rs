//! Require every native object to match the closed source button family and padded coverage.
use super::{contains, Geometry, NativeObject};
use crate::regression::targeted_comparison::ole_metadata::FormButtonFrame;
use anyhow::{ensure, Context, Result};
use serde_json::Value;
use std::collections::BTreeSet;

const MAX_BUTTONS: usize = 32;
const PADDING_POINTS: f64 = 2.0;

pub(in crate::regression::targeted_comparison) fn required_envelope(
    inventory: &Value,
    frames: &[FormButtonFrame],
) -> Result<Geometry> {
    ensure!(
        inventory["ok"] == true,
        "Native button inventory did not succeed"
    );
    let entries = inventory["objects"]
        .as_array()
        .context("Native button inventory missing")?;
    ensure!(
        !frames.is_empty() && frames.len() <= MAX_BUTTONS && entries.len() == frames.len(),
        "Native census does not match the complete button family"
    );
    let objects: Vec<NativeObject> = serde_json::from_value(inventory["objects"].clone())?;
    let mut names = BTreeSet::new();
    let mut ids = BTreeSet::new();
    let mut left = f64::INFINITY;
    let mut top = f64::INFINITY;
    let mut right: f64 = 0.0;
    let mut bottom: f64 = 0.0;
    for frame in frames {
        ensure!(
            names.insert(frame.control.name.as_str()) && ids.insert(frame.control.shape_id),
            "Ambiguous source button identities"
        );
        let matches: Vec<_> = objects
            .iter()
            .filter(|object| object.name == frame.control.name)
            .collect();
        ensure!(
            matches.len() == 1,
            "Missing or duplicated native button identity"
        );
        let object = matches[0];
        // Unsupported alone never identifies a form control. The caller supplies
        // only frames from the complete closed Worksheet/VML/DrawingML package reader.
        ensure!(
            object.kind == "Unsupported" && object.rotation == 0.0,
            "Native object is outside the qualified form-button family"
        );
        let geometry = object.geometry.validate()?;
        let source = frame.vml.geometry.validate()?;
        ensure!(
            !geometry.empty() && geometry == source,
            "Native button rectangle differs from closed source point geometry"
        );
        left = left.min((geometry.left - PADDING_POINTS).max(0.0));
        top = top.min((geometry.top - PADDING_POINTS).max(0.0));
        right = right.max(geometry.left + geometry.width + PADDING_POINTS);
        bottom = bottom.max(geometry.top + geometry.height + PADDING_POINTS);
    }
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
    areas: &[Geometry],
    frames: &[FormButtonFrame],
) -> Result<()> {
    let required = required_envelope(inventory, frames)?;
    ensure!(
        areas
            .iter()
            .any(|area| area.validate().is_ok() && contains(*area, required)),
        "Native button family extends outside its complete padded capture area"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    #[ignore = "Requires hash-bound FORM_NATIVE_OR/SDR reports, saved snapshots and FORM_NATIVE_PROFILE output"]
    fn retained_native_censuses_match_the_complete_source_button_family() -> Result<()> {
        use std::{fs, path::PathBuf};
        let mut observations = Vec::new();
        for role in ["OR", "SDR"] {
            let folder = PathBuf::from(std::env::var(format!("FORM_NATIVE_{role}"))?);
            let report_path = folder.join("comparison/reference.json");
            let expected = std::env::var(format!("FORM_NATIVE_{role}_REPORT_SHA256"))?;
            ensure!(
                deltasieve_engine::reuse::file_sha256(&report_path)? == expected,
                "Native form report identity mismatch"
            );
            let report: Value = serde_json::from_slice(&fs::read(&report_path)?)?;
            ensure!(
                report["status"] == "failed"
                    && report["verify_objects"] == true
                    && report["error"]
                        == "Reference object Button 12 has unsupported kind Unsupported",
                "Unexpected original native reference disposition"
            );
            let snapshot = folder.join("comparison/original.xlsx");
            let snapshot_sha = deltasieve_engine::reuse::file_sha256(&snapshot)?;
            ensure!(
                report["original_rebuilt_sha256"] == snapshot_sha,
                "Native snapshot identity mismatch"
            );
            let receipt_path = folder.join("native-control.receipt.json");
            let receipt_sha = std::env::var(format!("FORM_NATIVE_{role}_RECEIPT_SHA256"))?;
            ensure!(
                deltasieve_engine::reuse::file_sha256(&receipt_path)? == receipt_sha,
                "Native receipt identity mismatch"
            );
            let receipt: Value = serde_json::from_slice(&fs::read(&receipt_path)?)?;
            ensure!(
                receipt["returncode"] == 1 && receipt["job_counters"]["active_processes"] == 0,
                "Native diagnostic has not closed"
            );
            let frames = crate::regression::targeted_comparison::ole_metadata::form_button_frames(
                &snapshot, "MainMenu",
            )?;
            let observation = &report["object_coverage"][0];
            ensure!(
                observation["sheet"] == "MainMenu" && observation["lane"] == "O",
                "Wrong native observation"
            );
            let areas: Vec<Geometry> = serde_json::from_value(observation["areas"].clone())?;
            validate(&observation["inventory"], &areas, &frames)?;
            let required = required_envelope(&observation["inventory"], &frames)?;
            // These are deliberate corruptions of recorded observations, never a
            // substitute for new native capture or independent whole-workflow coverage.
            let mut cases = Vec::new();
            let mut missing = observation["inventory"].clone();
            missing["objects"].as_array_mut().unwrap().pop();
            cases.push(missing);
            for (field, value) in [
                ("name", json!("Unknown object")),
                ("kind", json!("Chart")),
                ("rotation", json!(1)),
            ] {
                let mut changed = observation["inventory"].clone();
                changed["objects"][0][field] = value;
                cases.push(changed);
            }
            let mut moved = observation["inventory"].clone();
            moved["objects"][0]["geometry"]["left"] = json!(999);
            cases.push(moved);
            let mut additional = observation["inventory"].clone();
            additional["objects"].as_array_mut().unwrap().push(json!({
                "name":"Extra","kind":"Unsupported","rotation":0,
                "geometry":{"left":0,"top":0,"width":10,"height":10}}));
            cases.push(additional);
            for changed in cases {
                assert!(validate(&changed, &areas, &frames).is_err());
            }
            assert!(validate(
                &observation["inventory"],
                &[Geometry {
                    left: required.left,
                    top: required.top,
                    width: required.width / 2.0,
                    height: required.height,
                }],
                &frames
            )
            .is_err());
            ensure!(
                deltasieve_engine::reuse::file_sha256(&snapshot)? == snapshot_sha,
                "Native snapshot changed"
            );
            observations.push(
                json!({"role":role,"report_sha256":expected,"source_sha256":snapshot_sha,
                "frames":frames,"required_envelope":required,"native_objects":2,
                "corrupted_inventory_controls_rejected":6,"truncated_area_rejected":true}),
            );
        }
        fs::write(
            std::env::var("FORM_NATIVE_PROFILE")?,
            serde_json::to_vec_pretty(&observations)?,
        )?;
        Ok(())
    }
}

//! Require the complete owned native census and a finite padded envelope.
//! The proposed padding still needs renderer/pixel-control qualification before
//! deployment. Passing this geometry gate alone does not grant visual coverage.
use super::package::Package;
use crate::regression::targeted_comparison::capture_layout::Geometry;
use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const PROPOSED_PADDING_POINTS: f64 = 14.0;

#[derive(Deserialize)]
struct Census {
    complete: bool,
    source: String,
    sheet: String,
    owned_excel_pid: u32,
    owned_excel_started_unix_ms: u64,
    top_level_shape_count: usize,
    objects: Vec<NativeShape>,
}

#[derive(Deserialize)]
struct NativeShape {
    shape_id: u32,
    name: String,
    shape_kind: u32,
    visible: i32,
    rotation: f64,
    parent_shape_ids: Vec<u32>,
    geometry: Geometry,
    form_control_type: Option<u32>,
}

pub(in crate::regression::targeted_comparison) fn required_envelope(value: &Value, package: &Package, sheet: &str) -> Result<Geometry> {
    let census: Census =
        serde_json::from_value(value.clone()).context("Invalid native control census")?;
    let source: BTreeMap<_, _> = package
        .metadata
        .drawing_anchors
        .iter()
        .flat_map(|anchor| &anchor.objects)
        .map(|object| (object.shape_id, object))
        .collect();
    ensure!(
        census.complete
            && census.source == "native_com"
            && census.sheet == sheet
            && census.owned_excel_pid > 0
            && census.owned_excel_started_unix_ms > 0
            && !source.is_empty()
            && source.len() <= 256
            && census.objects.len() == source.len(),
        "Incomplete or unrelated native control census"
    );
    let roots = source
        .values()
        .filter(|object| object.parent_shape_id.is_none())
        .count();
    ensure!(
        census.top_level_shape_count == roots,
        "Native group/root census differs"
    );
    let controls: BTreeMap<_, _> = package
        .metadata
        .controls
        .iter()
        .map(|control| (control.shape_id, control))
        .collect();
    let charts: BTreeMap<_, _> = package
        .charts
        .iter()
        .map(|chart| (chart.shape_id, chart))
        .collect();
    let mut identities = BTreeSet::new();
    let mut rectangles = Vec::new();
    for native in census.objects {
        ensure!(
            identities.insert(native.shape_id),
            "Duplicate native shape identity"
        );
        let expected = source
            .get(&native.shape_id)
            .context("Native object outside the source family")?;
        let kind = match expected.kind.as_str() {
            "chart" => 3,
            "group" => 6,
            "control_proxy" => 8,
            _ => anyhow::bail!("Unknown source object kind"),
        };
        ensure!(
            native.name == expected.name
                && native.shape_kind == kind
                && native.visible == -1
                && native.rotation == 0.0,
            "Native object identity, type, visibility or rotation differs"
        );
        let mut parents = Vec::new();
        let mut parent = expected.parent_shape_id;
        while let Some(identity) = parent {
            ensure!(parents.len() < 8, "Source group chain exceeds budget");
            let group = source
                .get(&identity)
                .context("Source group parent missing")?;
            ensure!(group.kind == "group", "Source parent is not a group");
            parents.push(identity);
            parent = group.parent_shape_id;
        }
        parents.reverse();
        ensure!(
            native.parent_shape_ids == parents,
            "Native group membership differs"
        );
        if kind == 8 {
            let control = controls
                .get(&native.shape_id)
                .context("Source control missing")?;
            let expected_type = match control.vml.object_type.as_str() {
                "Radio" => 7,
                "GBox" => 4,
                "Scroll" => 8,
                _ => anyhow::bail!("Unknown source control type"),
            };
            ensure!(
                native.form_control_type == Some(expected_type),
                "Native control subtype differs"
            );
            // Retain both source and actual bounds; their placement need not agree.
            rectangles.push(control.vml.geometry.validate()?);
        } else {
            ensure!(
                native.form_control_type.is_none(),
                "Unexpected native control subtype"
            );
        }
        if kind == 3 {
            let chart = charts
                .get(&native.shape_id)
                .context("Source chart missing")?;
            ensure!(
                chart.border_outset_points.is_finite()
                    && chart.border_outset_points >= 0.0
                    && chart.border_outset_points <= PROPOSED_PADDING_POINTS,
                "Chart border exceeds proposed padding"
            );
        }
        let geometry = native.geometry.validate()?;
        ensure!(!geometry.empty(), "Empty native object rectangle");
        rectangles.push(geometry);
    }
    ensure!(
        identities == source.keys().copied().collect(),
        "Missing native source object"
    );
    let left = (rectangles
        .iter()
        .map(|area| area.left)
        .fold(f64::INFINITY, f64::min)
        - PROPOSED_PADDING_POINTS)
        .max(0.0);
    let top = (rectangles
        .iter()
        .map(|area| area.top)
        .fold(f64::INFINITY, f64::min)
        - PROPOSED_PADDING_POINTS)
        .max(0.0);
    let right = rectangles
        .iter()
        .map(|area| area.left + area.width)
        .fold(0.0, f64::max)
        + PROPOSED_PADDING_POINTS;
    let bottom = rectangles
        .iter()
        .map(|area| area.top + area.height)
        .fold(0.0, f64::max)
        + PROPOSED_PADDING_POINTS;
    let envelope = Geometry {
        left,
        top,
        width: right - left,
        height: bottom - top,
    }
    .validate()?;
    ensure!(
        envelope.fits(),
        "Native control envelope exceeds capture limits"
    );
    Ok(envelope)
}

pub(in crate::regression::targeted_comparison) fn validate(
    value: &Value,
    package: &Package,
    sheet: &str,
    areas: &[Geometry],
) -> Result<Geometry> {
    let envelope = required_envelope(value, package, sheet)?;
    for area in areas {
        area.validate()?;
        // This is a geometry probe, potentially full-width to preserve text overflow.
        // Final images still pass the ordinary capture_layout pixel/edge budgets.
    }
    ensure!(
        areas.iter().any(|area| area.left <= envelope.left
            && area.top <= envelope.top
            && area.left + area.width >= envelope.left + envelope.width
            && area.top + area.height >= envelope.top + envelope.height),
        "Native control family exceeds measured capture area"
    );
    Ok(envelope)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "Requires hash-bound SELECTION_NATIVE_PLAN and SELECTION_NATIVE_OUTPUT"]
    fn actual_owned_censuses_and_corrupted_witnesses() -> Result<()> {
        let plan: Value =
            serde_json::from_slice(&std::fs::read(std::env::var("SELECTION_NATIVE_PLAN")?)?)?;
        let mut observations = Vec::new();
        for state in plan["states"]
            .as_array()
            .context("Native plan states missing")?
        {
            let path = std::path::Path::new(state["source"].as_str().unwrap());
            ensure!(
                deltasieve_engine::reuse::file_sha256(path)? == state["source_sha256"],
                "Native source changed"
            );
            let census_path = std::path::Path::new(state["census"].as_str().unwrap());
            ensure!(
                deltasieve_engine::reuse::file_sha256(census_path)? == state["census_sha256"],
                "Native census changed"
            );
            let census: Value = serde_json::from_slice(&std::fs::read(census_path)?)?;
            let package = super::super::package::read(path, "By Country")?;
            let area = Geometry {
                left: 0.0,
                top: 0.0,
                width: 2500.0,
                height: 1100.0,
            };
            let envelope = validate(&census, &package, "By Country", &[area])?;
            let mut rejected = Vec::new();
            for mutation in [
                "missing",
                "duplicate",
                "kind",
                "parent",
                "rotation",
                "visibility",
                "negative_width",
                "incomplete",
                "wrong_sheet",
                "missing_owner",
            ] {
                let mut changed = census.clone();
                match mutation {
                    "missing" => {
                        changed["objects"].as_array_mut().unwrap().pop();
                    }
                    "duplicate" => {
                        changed["objects"][1]["shape_id"] =
                            changed["objects"][0]["shape_id"].clone();
                    }
                    "kind" => changed["objects"][0]["shape_kind"] = serde_json::json!(12),
                    "parent" => {
                        changed["objects"][0]["parent_shape_ids"] = serde_json::json!([999])
                    }
                    "rotation" => changed["objects"][0]["rotation"] = serde_json::json!(90),
                    "visibility" => changed["objects"][0]["visible"] = serde_json::json!(0),
                    "negative_width" => {
                        changed["objects"][0]["geometry"]["width"] = serde_json::json!(-1)
                    }
                    "incomplete" => changed["complete"] = serde_json::json!(false),
                    "wrong_sheet" => changed["sheet"] = serde_json::json!("OTHER"),
                    "missing_owner" => changed["owned_excel_pid"] = serde_json::json!(0),
                    _ => unreachable!(),
                }
                assert!(
                    required_envelope(&changed, &package, "By Country").is_err(),
                    "Accepted {mutation}"
                );
                rejected.push(mutation);
            }
            assert!(validate(
                &census,
                &package,
                "By Country",
                &[Geometry { width: 1.0, ..area }]
            )
            .is_err());
            observations.push(
                serde_json::json!({"lane": state["lane"], "envelope": envelope,
                "rejected_witnesses": rejected, "clipped_area_rejected": true,
                "synthetic_enclosing_area_only": true, "renderer_coverage_qualified": false}),
            );
        }
        std::fs::write(
            std::env::var("SELECTION_NATIVE_OUTPUT")?,
            serde_json::to_vec_pretty(&observations)?,
        )?;
        Ok(())
    }
}

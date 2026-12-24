//! A complete native inventory must agree with the closed XML frame family.
//! This check alone does not qualify package relationships or capture coverage.
use super::{contains, Geometry, NativeObject};
use crate::regression::targeted_comparison::ole_metadata::{
    MixedStaticFrame, MixedStaticFrameKind,
};
use anyhow::{ensure, Context, Result};
use serde_json::Value;
use std::collections::BTreeSet;

pub(in crate::regression::targeted_comparison) fn validate(
    inventory: &Value,
    areas: &[Geometry],
    frames: &[MixedStaticFrame],
) -> Result<()> {
    for area in areas {
        area.validate()?;
    }
    for envelope in padded_envelopes(inventory, frames)? {
        ensure!(
            areas.iter().any(|area| contains(*area, envelope)),
            "Mixed object extends outside a single padded measured capture area"
        );
    }
    Ok(())
}

/// Derive a required envelope only after complete XML/native correspondence.
pub(in crate::regression::targeted_comparison) fn required_envelope(
    inventory: &Value,
    frames: &[MixedStaticFrame],
) -> Result<Geometry> {
    let envelopes = padded_envelopes(inventory, frames)?;
    let mut union = envelopes[0];
    for next in &envelopes[1..] {
        let left = union.left.min(next.left);
        let top = union.top.min(next.top);
        union = Geometry {
            left,
            top,
            width: (union.left + union.width).max(next.left + next.width) - left,
            height: (union.top + union.height).max(next.top + next.height) - top,
        }
        .validate()?;
    }
    Ok(union)
}

fn padded_envelopes(inventory: &Value, frames: &[MixedStaticFrame]) -> Result<Vec<Geometry>> {
    let objects: Vec<NativeObject> = serde_json::from_value(
        inventory
            .get("objects")
            .context("Native mixed inventory missing")?
            .clone(),
    )?;
    ensure!(
        !frames.is_empty() && frames.len() <= 32 && objects.len() == frames.len(),
        "Native mixed inventory is incomplete or contains extra objects"
    );
    let mut names = BTreeSet::new();
    ensure!(
        objects.iter().all(|object| names.insert(&object.name)),
        "Duplicate native mixed object names"
    );
    let mut envelopes = Vec::new();
    for frame in frames {
        let matching: Vec<_> = objects
            .iter()
            .filter(|object| frame.matches_native_identity(&object.name, object.shape_id.as_deref()))
            .collect();
        ensure!(matching.len() == 1, "Mixed XML/native object identity missing or ambiguous");
        let object = matching[0];
        let expected_kind = match frame.kind {
            MixedStaticFrameKind::Picture => "Image",
            MixedStaticFrameKind::Connector => "Line",
            MixedStaticFrameKind::ClippedRectangle | MixedStaticFrameKind::ClippedUpArrow => {
                "GeometricShape"
            }
        };
        ensure!(
            object.kind == expected_kind && object.rotation == frame.native_rotation_degrees(),
            "Native mixed object kind or rotation differs from closed metadata"
        );
        let source = frame.geometry.validate()?;
        let native = frame.native_path_bounds(object.geometry)?;
        ensure!(
            !source.empty() || (matches!(frame.kind, MixedStaticFrameKind::Connector)
                && (source.width > 0.0 || source.height > 0.0)),
            "Empty XML mixed object geometry"
        );
        ensure!(
            !native.empty() || !matches!(frame.kind, MixedStaticFrameKind::Picture),
            "Empty native picture geometry"
        );
        // Anchors can move or collapse a clipped shape while its stored xfrm
        // retains the previous layout. Capture both extents rather than treating
        // geometry equality as a prerequisite for coverage. The closed family
        // excludes overflowing text and unbounded effects; identity, kind,
        // rotation, finite geometry and padded containment remain mandatory.
        let padding = frame.padding_points;
        ensure!(
            padding.is_finite() && (2.0..=14.0).contains(&padding),
            "Invalid mixed object rasterization padding"
        );
        let left = (source.left.min(native.left) - padding).max(0.0);
        let top = (source.top.min(native.top) - padding).max(0.0);
        let envelope = Geometry {
            left,
            top,
            width: (source.left + source.width).max(native.left + native.width) + padding - left,
            height: (source.top + source.height).max(native.top + native.height) + padding - top,
        }
        .validate()?;
        envelopes.push(envelope);
    }
    Ok(envelopes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frames() -> Vec<MixedStaticFrame> {
        super::super::super::ole_metadata::mixed_static_test_frames()
    }

    #[test]
    fn accepts_all_four_recorded_native_lanes() -> Result<()> {
        let lanes: Value =
            serde_json::from_str(include_str!("fixtures/genesis-mixed-native.json"))?;
        for lane in lanes.as_array().unwrap() {
            let area: Geometry = serde_json::from_value(lane["area"].clone())?;
            validate(&lane["inventory"], &[area], &frames())?;
        }
        Ok(())
    }

    #[test]
    fn rejects_incomplete_rotated_invalid_and_uncontained_objects() -> Result<()> {
        let lanes: Value =
            serde_json::from_str(include_str!("fixtures/genesis-mixed-native.json"))?;
        let inventory = &lanes[0]["inventory"];
        let area: Geometry = serde_json::from_value(lanes[0]["area"].clone())?;
        for label in [
            "missing",
            "extra",
            "duplicate",
            "empty_picture",
            "rotated",
            "kind",
            "nonfinite",
        ] {
            let mut altered = inventory.clone();
            let objects = altered["objects"].as_array_mut().unwrap();
            match label {
                "missing" => {
                    objects.pop();
                }
                "extra" => objects.push(objects[0].clone()),
                "duplicate" => objects[1] = objects[0].clone(),
                "empty_picture" => objects[0]["geometry"]["height"] = serde_json::json!(0),
                "rotated" => objects[0]["rotation"] = serde_json::json!(1),
                "kind" => objects[0]["kind"] = serde_json::json!("Unsupported"),
                "nonfinite" => objects[0]["geometry"]["width"] = Value::Null,
                _ => unreachable!(),
            }
            assert!(
                validate(&altered, &[area], &frames()).is_err(),
                "Accepted {label}"
            );
        }
        let clipped = Geometry {
            width: 900.0,
            ..area
        };
        assert!(validate(inventory, &[clipped], &frames()).is_err());
        assert!(validate(inventory, &[], &frames()).is_err());
        let invalid = Geometry {
            width: f64::INFINITY,
            ..area
        };
        assert!(validate(inventory, &[invalid], &frames()).is_err());
        Ok(())
    }

    #[test]
    fn moved_and_resized_objects_require_the_complete_source_native_union() -> Result<()> {
        let lanes: Value =
            serde_json::from_str(include_str!("fixtures/genesis-mixed-native.json"))?;
        let mut inventory = lanes[0]["inventory"].clone();
        let original_area: Geometry = serde_json::from_value(lanes[0]["area"].clone())?;
        inventory["objects"][0]["geometry"]["left"] = serde_json::json!(2048);
        inventory["objects"][0]["geometry"]["width"] = serde_json::json!(700);
        let frames = frames();
        assert!(validate(&inventory, &[original_area], &frames).is_err());
        let envelope = required_envelope(&inventory, &frames)?;
        validate(&inventory, &[envelope], &frames)?;
        let moved: Geometry = serde_json::from_value(inventory["objects"][0]["geometry"].clone())?;
        assert!(contains(envelope, moved));
        assert!(contains(envelope, frames[0].geometry));
        Ok(())
    }

    #[test]
    fn covers_all_recorded_anchor_relayouts_including_a_collapsed_clipped_shape() -> Result<()> {
        let lanes: Value =
            serde_json::from_str(include_str!("fixtures/genesis-mixed-anchor-relayout.json"))?;
        let mut collapsed = false;
        for lane in lanes.as_array().unwrap() {
            let mut frames = frames();
            for (frame, recorded) in frames
                .iter_mut()
                .zip(lane["mixed_static_frames"].as_array().unwrap())
            {
                assert_eq!(serde_json::to_value(&frame.kind)?, recorded["kind"]);
                assert_eq!(
                    frame.padding_points,
                    recorded["padding_points"].as_f64().unwrap()
                );
                // This workbook uses different names for the same closed frame
                // kinds. Keep its recorded source identity and geometry paired
                // with its actual native inventory, not the older fixture names.
                frame.name = recorded["name"].as_str().unwrap().to_owned();
                frame.geometry = serde_json::from_value(recorded["geometry"].clone())?;
            }
            let area: Geometry = serde_json::from_value(lane["geometries"][0].clone())?;
            let envelope = required_envelope(&lane["inventory"], &frames)?;
            if contains(area, envelope) {
                validate(&lane["inventory"], &[area], &frames)?;
            } else {
                assert!(validate(&lane["inventory"], &[area], &frames).is_err());
            }
            validate(&lane["inventory"], &[envelope], &frames)?;
            for object in lane["inventory"]["objects"].as_array().unwrap() {
                let native: Geometry = serde_json::from_value(object["geometry"].clone())?;
                collapsed |= native.empty();
                assert!(contains(envelope, native));
            }
            frames[0].geometry.height = 0.0;
            assert!(validate(&lane["inventory"], &[area], &frames).is_err());
        }
        assert!(
            collapsed,
            "Recorded CP lane must retain the collapsed-shape control"
        );
        Ok(())
    }
}

//! Match every closed chart frame to a live chart and its optional shape alias.
use super::{contains, Geometry, NativeObject};
use crate::regression::targeted_comparison::ole_metadata::ChartFrame;
use anyhow::{ensure, Context, Result};
use serde_json::Value;
use std::collections::BTreeSet;

pub(in crate::regression::targeted_comparison) fn validate(
    inventory: &Value,
    areas: &[Geometry],
    frames: &[ChartFrame],
) -> Result<()> {
    for area in areas {
        area.validate()?;
    }
    for envelope in envelopes(inventory, frames)? {
        ensure!(
            areas.iter().any(|area| contains(*area, envelope)),
            "Chart extends outside its padded measured capture area"
        );
    }
    Ok(())
}

pub(in crate::regression::targeted_comparison) fn required_envelope(
    inventory: &Value,
    frames: &[ChartFrame],
) -> Result<Option<Geometry>> {
    let envelopes = envelopes(inventory, frames)?;
    let Some(mut result) = envelopes.first().copied() else {
        return Ok(None);
    };
    for next in &envelopes[1..] {
        let left = result.left.min(next.left);
        let top = result.top.min(next.top);
        result = Geometry {
            left,
            top,
            width: (result.left + result.width).max(next.left + next.width) - left,
            height: (result.top + result.height).max(next.top + next.height) - top,
        }
        .validate()?;
    }
    Ok(Some(result))
}

fn envelopes(inventory: &Value, frames: &[ChartFrame]) -> Result<Vec<Geometry>> {
    let objects: Vec<NativeObject> = serde_json::from_value(
        inventory
            .get("objects")
            .context("Native chart inventory missing")?
            .clone(),
    )?;
    ensure!(
        !frames.is_empty() && frames.len() <= 64,
        "Invalid chart frame census"
    );
    let mut names = BTreeSet::new();
    ensure!(
        frames.iter().all(|frame| names.insert(frame.name.clone())),
        "Duplicate XML chart names"
    );
    ensure!(
        objects.len() >= frames.len() && objects.len() <= frames.len() * 2,
        "Native chart census has missing or extra objects"
    );
    let mut result = Vec::new();
    for frame in frames {
        let charts: Vec<_> = objects
            .iter()
            .filter(|object| object.name == frame.name && object.kind == "Chart")
            .collect();
        ensure!(charts.len() == 1, "XML chart has no unique native chart");
        let chart = charts[0];
        let geometry = chart.geometry.validate()?;
        ensure!(
            chart.rotation == 0.0,
            "Rotated native chart"
        );
        let aliases: Vec<_> = objects
            .iter()
            .filter(|object| object.name == frame.name && object.kind == "Unsupported")
            .collect();
        ensure!(aliases.len() <= 1, "Duplicate native chart shape alias");
        for alias in &aliases {
            let alias_geometry = alias.geometry.validate()?;
            ensure!(
                alias.rotation == 0.0 && same_chart_coordinate_precision(alias_geometry, geometry),
                "Unmatched native chart shape alias"
            );
        }
        // Keep both raw measurements in the envelope. Common float precision
        // establishes correspondence only; it never replaces observed geometry.
        for surface in std::iter::once(chart).chain(aliases) {
            let geometry = surface.geometry;
            // Explicit no-stroke/empty-effect metadata closes this empty surface.
            // Ordinary chart comparison still reports collapsed-chart geometry.
            if geometry.empty() {
                continue;
            }
            let left = (geometry.left - 2.0).max(0.0);
            let top = (geometry.top - 2.0).max(0.0);
            result.push(
                Geometry {
                    left,
                    top,
                    width: geometry.left + geometry.width + 2.0 - left,
                    height: geometry.top + geometry.height + 2.0 - top,
                }
                .validate()?,
            );
        }
    }
    ensure!(
        objects.iter().all(|object| names.contains(&object.name)
            && matches!(object.kind.as_str(), "Chart" | "Unsupported")),
        "Native worksheet contains objects outside the closed chart family"
    );
    Ok(result)
}

fn same_chart_coordinate_precision(left: Geometry, right: Geometry) -> bool {
    [left.left, left.top, left.width, left.height]
        .into_iter()
        .zip([right.left, right.top, right.width, right.height])
        .all(|(left, right)| {
            let left = left as f32;
            let right = right as f32;
            left.is_finite() && right.is_finite() && left.to_bits() == right.to_bits()
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn frames() -> Vec<ChartFrame> {
        vec![ChartFrame {
            name: "Chart 11".into(),
            shape_id: 12,
            chart_part: "xl/charts/chart23.xml".into(),
            anchor_last_row: 225,
            anchor_last_column: 14,
        }]
    }

    fn chart(kind: &str) -> Value {
        json!({"name":"Chart 11", "kind":kind, "rotation":0,
            "geometry":{"left":100,"top":200,"width":300,"height":150}})
    }

    #[test]
    fn requires_exact_native_census_and_padding() -> Result<()> {
        let area = Geometry {
            left: 98.0,
            top: 198.0,
            width: 304.0,
            height: 154.0,
        };
        for objects in [
            vec![chart("Chart")],
            vec![chart("Chart"), chart("Unsupported")],
        ] {
            let inventory = json!({"objects":objects});
            validate(&inventory, &[area], &frames())?;
            assert_eq!(required_envelope(&inventory, &frames())?, Some(area));
            assert!(validate(
                &inventory,
                &[Geometry {
                    width: 302.0,
                    ..area
                }],
                &frames()
            )
            .is_err());
        }
        Ok(())
    }

    #[test]
    fn rejects_missing_extra_rotated_and_mismatched_objects() {
        let mut rotated = chart("Chart");
        rotated["rotation"] = json!(1);
        let mut alias = chart("Unsupported");
        alias["geometry"]["left"] = json!(101);
        let mut empty = chart("Chart");
        empty["geometry"]["height"] = json!(-1);
        for objects in [
            vec![],
            vec![chart("Unsupported")],
            vec![chart("Chart"), chart("Chart")],
            vec![chart("Chart"), chart("TextBox")],
            vec![rotated],
            vec![empty],
            vec![chart("Chart"), alias],
            vec![chart("Chart"), chart("Unsupported"), chart("Unsupported")],
        ] {
            assert!(required_envelope(&json!({"objects":objects}), &frames()).is_err());
        }
    }

    #[test]
    fn zero_area_chart_keeps_census_without_claiming_pixel_equality() -> Result<()> {
        let mut empty = chart("Chart");
        empty["geometry"]["height"] = json!(0);
        let mut alias = empty.clone();
        alias["kind"] = json!("Unsupported");
        for objects in [vec![empty.clone()], vec![empty, alias.clone()]] {
            let inventory = json!({"objects":objects});
            assert_eq!(required_envelope(&inventory, &frames())?, None);
            validate(&inventory, &[], &frames())?;
        }
        assert!(required_envelope(&json!({"objects":[alias]}), &frames()).is_err());
        Ok(())
    }

    #[test]
    fn retained_alias_rounding_keeps_both_raw_padded_surfaces() -> Result<()> {
        let typed = json!({"name":"Chart 11", "kind":"Chart", "rotation":0,
            "geometry":{"left":176.434875488281,"top":367.756622314453,
                "width":1074.93493652344,"height":594.91455078125}});
        let alias = json!({"name":"Chart 11", "kind":"Unsupported", "rotation":0,
            "geometry":{"left":176.434881889764,"top":367.756614173228,
                "width":1074.93496062992,"height":594.914566929134}});
        let inventory = json!({"objects":[typed, alias]});
        let envelope = required_envelope(&inventory, &frames())?.context("Expected painted chart")?;
        validate(&inventory, &[envelope], &frames())?;
        for object in inventory["objects"].as_array().unwrap() {
            let geometry: Geometry = serde_json::from_value(object["geometry"].clone())?;
            assert!(envelope.left <= geometry.left - 2.0);
            assert!(envelope.top <= geometry.top - 2.0);
            assert!(envelope.left + envelope.width >= geometry.left + geometry.width + 2.0);
            assert!(envelope.top + envelope.height >= geometry.top + geometry.height + 2.0);
        }
        Ok(())
    }
}

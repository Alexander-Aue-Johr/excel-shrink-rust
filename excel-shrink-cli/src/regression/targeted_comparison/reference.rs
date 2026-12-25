//! Native reference observations from an explicit plan independent of candidate selection.

use super::reference_objects as objects;
use super::{content_bounds::Rectangle, telemetry::LaneId, Candidate, Comparison};
use anyhow::{ensure, Context, Result};
use clap::Parser;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::BTreeSet, fs, path::PathBuf, time::Instant};

#[derive(Debug, Parser)]
pub(crate) struct Args {
    #[arg(long)]
    original: PathBuf,
    #[arg(long)]
    default: PathBuf,
    /// JSON array of {sheet, range}, frozen independently of candidate selection.
    #[arg(long)]
    plan: PathBuf,
    #[arg(long)]
    output: PathBuf,
    /// Observe the supplied cached values without recalculating or saving them.
    /// Intended for explicit fixed-value controls, not Full-Rebuild validation.
    #[arg(long, conflicts_with_all = ["verify_objects", "observe_hidden_tail_aliases"])]
    saved_state: bool,
    #[arg(long, default_value_t = 120, value_parser = clap::value_parser!(u64).range(1..))]
    operation_timeout_seconds: u64,
    /// Require supported native picture/chart bounds to fit inside the supplied areas.
    #[arg(long)]
    verify_objects: bool,
    /// Record full-grid geometry and native shapes alongside anchored-prefix captures.
    /// These observations do not qualify the prefix as a complete capture alias.
    #[arg(long)]
    observe_hidden_tail_aliases: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Region {
    sheet: String,
    range: String,
}

/// Render exactly the supplied reference areas in the explicitly selected state.
/// Production selection, content clipping, CF proofs and chart exclusion never
/// choose these ranges. The plan author owns their asserted full-area coverage.
pub(crate) fn run(input: Args) -> Result<()> {
    let saved_state = input.saved_state;
    let plan_bytes = fs::read(&input.plan)?;
    let regions = parse_plan(&plan_bytes)?;
    if input.observe_hidden_tail_aliases {
        for region in &regions {
            ensure!(
                anchored_prefix(region)?,
                "Hidden-tail control requires a proper A1 prefix"
            );
        }
    }
    let args = super::Args {
        original: input.original,
        default: input.default,
        output: input.output,
        xml_scratch_root: None,
        host_script: None,
        observatory_group_dir: None,
        workbook_label: Some("Independent reference comparison".into()),
        operation_timeout_seconds: input.operation_timeout_seconds,
        skip_check_performance: true,
        check_performance: false,
        serial_captures: false,
        chart_capture_mode: Default::default(),
        worksheet_view: None,
        prepare_artifacts_only: false,
    };
    let mut receipt = json!({
        "version": 1, "status": "running", "regions": [],
        "selection": if saved_state { "explicit_saved_state_reference_plan" }
            else { "explicit_independent_reference_plan" },
        "plan": serde_json::from_slice::<Value>(&plan_bytes)?,
        "plan_sha256": digest(&plan_bytes),
        "original_sha256": deltasieve_engine::reuse::file_sha256(&args.original)?,
        "default_sha256": deltasieve_engine::reuse::file_sha256(&args.default)?,
        "producer_sha256": deltasieve_engine::reuse::file_sha256(&std::env::current_exe()?)?,
        "started_at": chrono::Utc::now().to_rfc3339(),
        "limitations": [
            "Coverage is exactly the supplied areas; the command does not establish their completeness.",
            if saved_state {
                "Supplied cached values are observed with manual calculation; no Full Rebuild or save is performed."
            } else {
                "Both workbooks are rebuilt and saved in the native renderer before reference captures."
            },
            "Oversized images and failed commands remain failed reference cases."
        ]
    });
    receipt["full_rebuild_performed"] = json!(false);
    receipt["save_performed"] = json!(false);
    receipt["rebuilt_lanes"] = json!([]);
    receipt["saved_lanes"] = json!([]);
    let started = Instant::now();
    let mut comparison = Comparison::prepare(&args)?;
    comparison.telemetry.update(|state| {
        state.capture_policy = if saved_state {
            "explicit-saved-state-reference-plan-v1"
        } else {
            "explicit-reference-plan-v1"
        };
        state.execution_strategy = if saved_state {
            "reference-paired-saved-state-v1"
        } else {
            "reference-paired-rebuild-v1"
        };
    })?;
    receipt["verify_objects"] = json!(input.verify_objects);
    receipt["observe_hidden_tail_aliases"] = json!(input.observe_hidden_tail_aliases);
    if input.observe_hidden_tail_aliases {
        receipt["limitations"].as_array_mut().unwrap().push(json!(
            "Hidden-tail controls record full-grid/prefix geometry and complete native shape observations. Source membership and independent renderer coverage still require separate qualification; this flag grants no capture exclusion."
        ));
    }
    if input.verify_objects {
        receipt["limitations"].as_array_mut().unwrap().push(json!(
            "Object qualification covers native image/chart rectangles, not decorative ink outside their reported bounds."
        ));
    }
    let result = observe(
        &mut comparison,
        &regions,
        &mut receipt,
        input.verify_objects,
        input.observe_hidden_tail_aliases,
        saved_state,
    );
    let cleanup = comparison.release_excel_and_wait_for_exit();
    let error = result.as_ref().err().or(cleanup.as_ref().err());
    receipt["status"] = json!(if error.is_none() {
        "completed"
    } else {
        "failed"
    });
    receipt["error"] = json!(error.map(|error| format!("{error:#}")));
    receipt["elapsed_seconds"] = json!(started.elapsed().as_secs_f64());
    receipt["finished_at"] = json!(chrono::Utc::now().to_rfc3339());
    publish(&args.output, &receipt)?;
    comparison.telemetry.update(|state| {
        state.status = receipt["status"].as_str().unwrap().into();
        state.finished_at = Some(chrono::Utc::now().timestamp_millis());
    })?;
    result?;
    cleanup
}

fn parse_plan(bytes: &[u8]) -> Result<Vec<Candidate>> {
    let input: Vec<Region> = serde_json::from_slice(bytes)?;
    ensure!(!input.is_empty(), "Reference plan is empty");
    let mut unique = BTreeSet::new();
    let mut regions = Vec::new();
    for region in input {
        ensure!(
            !region.sheet.trim().is_empty(),
            "Reference sheet name is empty"
        );
        let rectangle = Rectangle::parse(&region.range)?;
        ensure!(
            rectangle.top > 0
                && rectangle.left > 0
                && rectangle.bottom <= 1_048_576
                && rectangle.right <= 16_384,
            "Reference range exceeds Excel's grid"
        );
        let candidate = Candidate {
            sheet: region.sheet,
            cell: rectangle.address(),
        };
        ensure!(unique.insert(candidate.clone()), "Duplicate reference area");
        regions.push(candidate);
    }
    Ok(regions)
}

fn observe(
    comparison: &mut Comparison<'_>,
    regions: &[Candidate],
    receipt: &mut Value,
    verify_objects: bool,
    observe_alias_controls: bool,
    saved_state: bool,
) -> Result<()> {
    publish(&comparison.args.output, receipt)?;
    comparison.open_workbooks(true)?;
    let host = comparison
        .excel
        .as_mut()
        .context("Reference Excel host is missing")?;
    if !saved_state {
        for lane in [LaneId::O, LaneId::SD] {
            host.recalculate_workbook(lane, &comparison.telemetry)?;
            let rebuilt = receipt["rebuilt_lanes"].as_array_mut().unwrap();
            rebuilt.push(json!(lane.key()));
            receipt["full_rebuild_performed"] = json!(rebuilt.len() == 2);
            host.save_workbook(lane, &comparison.telemetry)?;
            let saved = receipt["saved_lanes"].as_array_mut().unwrap();
            saved.push(json!(lane.key()));
            receipt["save_performed"] = json!(saved.len() == 2);
        }
    }
    let original_identity = if saved_state {
        "original_observed_sha256"
    } else {
        "original_rebuilt_sha256"
    };
    let default_identity = if saved_state {
        "default_observed_sha256"
    } else {
        "default_rebuilt_sha256"
    };
    receipt[original_identity] = json!(deltasieve_engine::reuse::file_sha256(
        &comparison.paths.original
    )?);
    receipt[default_identity] = json!(deltasieve_engine::reuse::file_sha256(
        &comparison.paths.default
    )?);
    if observe_alias_controls {
        observe_hidden_tail_aliases(host, regions, &comparison.telemetry, receipt)?;
        publish(&comparison.args.output, receipt)?;
    }
    observe_diagnostic_shape_exports(
        host,
        regions,
        &comparison.telemetry,
        &comparison.args.output,
        receipt,
    )?;
    if verify_objects {
        objects::verify(
            host,
            regions,
            &comparison.telemetry,
            receipt,
            [&comparison.paths.original, &comparison.paths.default],
        )?;
        publish(&comparison.args.output, receipt)?;
    }
    for (index, region) in regions.iter().enumerate() {
        // First activation can settle Excel's lazy layout. Measure in the same
        // gridline-free view used by capture, retaining the exact drift check.
        for lane in [LaneId::O, LaneId::SD] {
            host.prepare_capture_view(lane, &region.sheet, &comparison.telemetry)?;
        }
        let measured = host.measure_ranges(
            &[
                (LaneId::O, vec![region.clone()]),
                (LaneId::SD, vec![region.clone()]),
            ],
            &comparison.telemetry,
        )?;
        let geometries = [measured[0][0], measured[1][0]];
        ensure!(
            geometries.iter().all(|geometry| geometry.fits()),
            "Reference area exceeds image limits; split its frozen plan independently"
        );
        let mut images = Vec::new();
        let mut retained = Vec::new();
        for (lane, geometry) in [LaneId::O, LaneId::SD].into_iter().zip(geometries) {
            if geometry.empty() {
                images.push(None);
                retained.push(Value::Null);
                continue;
            }
            let path = comparison
                .args
                .output
                .join(format!("reference-{index}-{}.png", lane.key()));
            let observed = host.capture_range(
                lane,
                &region.sheet,
                &region.cell,
                &path,
                &comparison.telemetry,
            )?;
            let observed: super::capture_layout::Geometry = serde_json::from_value(observed)?;
            ensure!(
                observed == geometry,
                "Reference geometry changed during capture: {geometry:?} -> {observed:?}"
            );
            images.push(Some(read_image(&path)?));
            retained.push(json!({
                "file": path.file_name().context("Reference image has no filename")?.to_string_lossy(),
                "sha256": deltasieve_engine::reuse::file_sha256(&path)?,
                "bytes": fs::metadata(&path)?.len()
            }));
        }
        let pixels_differ = match (&images[0], &images[1]) {
            (Some(left), Some(right)) => Some(left != right),
            _ => None,
        };
        receipt["regions"].as_array_mut().unwrap().push(json!({
            "sheet": region.sheet, "range": region.cell,
            "original_geometry": geometries[0], "default_geometry": geometries[1],
            "pixels_differ": pixels_differ,
            "pixels_compared": pixels_differ.is_some(),
            "rendering_differs": images[0].is_some() != images[1].is_some(),
            "original_rendered": images[0].is_some(), "default_rendered": images[1].is_some(),
            "geometry_differs": geometries[0] != geometries[1],
            "images": retained,
            "image_dimensions": images.iter().map(|image| image.as_ref().map(|image|
                [image.width(), image.height()])).collect::<Vec<_>>()
        }));
        publish(&comparison.args.output, receipt)?;
    }
    for lane in [LaneId::O, LaneId::SD] {
        comparison.close_workbook(lane)?;
    }
    Ok(())
}

/// Supplement one explicitly requested sheet; diagnostics never grant coverage.
fn observe_diagnostic_shape_exports(
    host: &mut super::host::ExcelHost,
    regions: &[Candidate],
    telemetry: &super::telemetry::Telemetry,
    output: &std::path::Path,
    receipt: &mut Value,
) -> Result<()> {
    let Ok(sheet) = std::env::var("EXCEL_SHRINK_DIAGNOSTIC_SHAPE_SHEET") else {
        return Ok(());
    };
    ensure!(
        regions.iter().any(|region| region.sheet == sheet),
        "Diagnostic worksheet is outside the frozen reference plan"
    );
    let mut exports = Vec::new();
    for (lane, snapshot_key) in [
        (LaneId::O, "original_rebuilt_sha256"),
        (LaneId::SD, "default_rebuilt_sha256"),
    ] {
        let padded_group = std::env::var("EXCEL_SHRINK_DIAGNOSTIC_PADDED_GROUP").ok();
        let diagnosis =
            host.diagnostic_shape_images(lane, &sheet, padded_group.as_deref(), telemetry)?;
        ensure!(
            diagnosis["diagnostic_only"] == true && diagnosis["coverage_qualified"] == false,
            "Shape export unexpectedly claims qualified coverage"
        );
        ensure!(
            diagnosis["traversal"] == "group-preorder-v1",
            "Stale or incomplete grouped-shape diagnostic asset"
        );
        let snapshot = receipt[snapshot_key]
            .as_str()
            .context("Diagnostic snapshot identity is absent")?;
        let filename = format!("diagnostic-shape-images-{}.json", lane.key());
        let path = output.join(&filename);
        crate::regression::write_atomic_artifact(
            &path,
            &serde_json::to_vec_pretty(&json!({
                "lane": lane.key(), "sheet": sheet, "workbook_sha256": snapshot,
                "diagnosis": diagnosis,
                "scope": "Supplementary grouped-object exports only; source/native correspondence and complete ink coverage require independent audit.",
            }))?,
        )?;
        exports.push(json!({
            "lane": lane.key(), "file": filename,
            "sha256": deltasieve_engine::reuse::file_sha256(&path)?,
            "workbook_sha256": snapshot, "coverage_qualified": false,
        }));
    }
    receipt["diagnostic_shape_exports"] = json!(exports);
    publish(output, receipt)
}

/// Observe the proposed replacement without ever exporting the full logical grid.
/// Every measurement and census belongs to the same already-rebuilt resident pair.
fn observe_hidden_tail_aliases(
    host: &mut super::host::ExcelHost,
    regions: &[Candidate],
    telemetry: &super::telemetry::Telemetry,
    receipt: &mut Value,
) -> Result<()> {
    let mut observations = Vec::new();
    for region in regions {
        ensure!(
            anchored_prefix(region)?,
            "Hidden-tail control requires a proper A1 prefix"
        );
        let full = Candidate {
            sheet: region.sheet.clone(),
            cell: "A1:XFD1048576".into(),
        };
        let measured = host.measure_ranges(
            &[
                (LaneId::O, vec![full.clone(), region.clone()]),
                (LaneId::SD, vec![full, region.clone()]),
            ],
            telemetry,
        )?;
        ensure!(
            measured.len() == 2 && measured.iter().all(|values| values.len() == 2),
            "Incomplete hidden-tail geometry observations"
        );
        for (index, lane) in [LaneId::O, LaneId::SD].into_iter().enumerate() {
            let inventory = host.legacy_control_objects(lane, &region.sheet, telemetry)?;
            let full_geometry = measured[index][0];
            let prefix_geometry = measured[index][1];
            observations.push(json!({
                "lane": lane.key(), "sheet": region.sheet,
                "full_range": "A1:XFD1048576", "prefix_range": region.cell,
                "full_geometry": full_geometry, "prefix_geometry": prefix_geometry,
                "exact_nonempty_geometry_match": same_physical_rectangle(full_geometry, prefix_geometry),
                "inventory": inventory,
                "capture_alias_qualified": false,
            }));
        }
    }
    receipt["hidden_tail_alias_observations"] = json!(observations);
    Ok(())
}

fn anchored_prefix(candidate: &Candidate) -> Result<bool> {
    let range = Rectangle::parse(&candidate.cell)?;
    Ok(range.top == 1 && range.left == 1 && (range.bottom < 1_048_576 || range.right < 16_384))
}

fn same_physical_rectangle(
    full: super::capture_layout::Geometry,
    prefix: super::capture_layout::Geometry,
) -> bool {
    full.validate().is_ok()
        && prefix.validate().is_ok()
        && !full.empty()
        && !prefix.empty()
        && full.left == prefix.left
        && full.top == prefix.top
        && full.width == prefix.width
        && full.height == prefix.height
}

fn read_image(path: &std::path::Path) -> Result<image::RgbaImage> {
    let (width, height) = image::image_dimensions(path)?;
    ensure!(
        width <= super::capture_layout::MAX_EDGE
            && height <= super::capture_layout::MAX_EDGE
            && u64::from(width) * u64::from(height) <= super::capture_layout::MAX_PIXELS,
        "Actual reference image exceeds its decode budget"
    );
    Ok(image::open(path)?.into_rgba8())
}

fn digest(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(bytes))
}

fn publish(root: &std::path::Path, receipt: &Value) -> Result<()> {
    crate::regression::write_atomic_artifact(
        &root.join("reference.json"),
        &serde_json::to_vec_pretty(receipt)?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_tail_observation_is_explicitly_opt_in() -> Result<()> {
        let arguments = [
            "reference",
            "--original",
            "a.xlsx",
            "--default",
            "b.xlsx",
            "--plan",
            "plan.json",
            "--output",
            "result",
        ];
        assert!(!Args::try_parse_from(arguments)?.observe_hidden_tail_aliases);
        assert!(
            Args::try_parse_from(
                arguments
                    .into_iter()
                    .chain(["--observe-hidden-tail-aliases"])
            )?
            .observe_hidden_tail_aliases
        );
        Ok(())
    }

    #[test]
    fn hidden_tail_controls_preserve_the_full_grid_origin() -> Result<()> {
        for range in ["A1:AI168", "A1:XFD10", "A1:B1048576"] {
            assert!(anchored_prefix(&Candidate {
                sheet: "Data".into(),
                cell: range.into()
            })?);
        }
        for range in ["B1:AI168", "A2:AI168", "A1:XFD1048576"] {
            assert!(!anchored_prefix(&Candidate {
                sheet: "Data".into(),
                cell: range.into()
            })?);
        }
        Ok(())
    }

    #[test]
    fn hidden_tail_geometry_requires_exact_nonempty_finite_equality() {
        let full = super::super::capture_layout::Geometry {
            left: 0.0,
            top: 0.0,
            width: 3220.5,
            height: 1323.0,
        };
        assert!(same_physical_rectangle(full, full));
        for changed in [
            super::super::capture_layout::Geometry {
                height: 1323.25,
                ..full
            },
            super::super::capture_layout::Geometry { top: 0.25, ..full },
            super::super::capture_layout::Geometry { width: 0.0, ..full },
            super::super::capture_layout::Geometry {
                height: f64::NAN,
                ..full
            },
        ] {
            assert!(!same_physical_rectangle(full, changed));
        }
    }

    #[test]
    fn reference_plan_preserves_explicit_areas_and_rejects_ambiguous_input() -> Result<()> {
        let plan = parse_plan(br#"[{"sheet":"Data","range":"B3:D9"}]"#)?;
        assert_eq!(plan[0].cell, "B3:D9");
        for text in [
            "[]",
            r#"[{"sheet":"","range":"A1"}]"#,
            r#"[{"sheet":"Data","range":"A0:B2"}]"#,
            r#"[{"sheet":"Data","range":"A1:XFE2"}]"#,
            r#"[{"sheet":"Data","range":"B3:A1"}]"#,
            r#"[{"sheet":"Data","range":"A1","unknown":true}]"#,
            r#"[{"sheet":"Data","range":"A1"},{"sheet":"Data","range":"A1:A1"}]"#,
        ] {
            assert!(parse_plan(text.as_bytes()).is_err(), "Accepted {text}");
        }
        Ok(())
    }

    #[test]
    fn saved_state_requires_an_explicit_request_and_disallows_rebuilt_scene_extensions() {
        let base = [
            "reference-compare",
            "--original",
            "left.xlsx",
            "--default",
            "right.xlsx",
            "--plan",
            "plan.json",
            "--output",
            "output",
        ];
        assert!(!Args::try_parse_from(base).unwrap().saved_state);
        let mut saved = base.to_vec();
        saved.push("--saved-state");
        assert!(Args::try_parse_from(saved.clone()).unwrap().saved_state);
        for extension in ["--verify-objects", "--observe-hidden-tail-aliases"] {
            let mut invalid = saved.clone();
            invalid.push(extension);
            assert!(Args::try_parse_from(invalid).is_err());
        }
    }
}

//! Preserve the selected cell coverage; partition images by measured visible geometry.
use super::{content_bounds::Rectangle, telemetry::LaneId, Candidate};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

// Conservatively allow two export pixels per point. Native exports are checked
// again against these limits; an unsupported scale fails instead of losing evidence.
pub(super) const PIXELS_PER_POINT: f64 = 2.0;
pub(super) const MAX_EDGE: u32 = 30_000;
pub(super) const MAX_PIXELS: u64 = 32_000_000;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
pub(super) struct Geometry {
    pub top: f64,
    pub left: f64,
    pub width: f64,
    pub height: f64,
}

impl Geometry {
    pub fn validate(self) -> Result<Self> {
        ensure!(
            [self.top, self.left, self.width, self.height]
                .iter()
                .all(|v| v.is_finite() && *v >= 0.0),
            "Invalid measured capture geometry"
        );
        Ok(self)
    }

    pub fn empty(self) -> bool {
        self.width == 0.0 || self.height == 0.0
    }

    pub fn estimated_pixels(self) -> u64 {
        if self.empty() {
            return 0;
        }
        let width = (self.width * PIXELS_PER_POINT).ceil() + 2.0;
        let height = (self.height * PIXELS_PER_POINT).ceil() + 2.0;
        (width * height) as u64
    }

    pub fn fits(self) -> bool {
        self.fits_pixel_budget(MAX_PIXELS)
    }

    pub fn fits_pixel_budget(self, pixel_budget: u64) -> bool {
        if self.empty() {
            return true;
        }
        let width = (self.width * PIXELS_PER_POINT).ceil() + 2.0;
        let height = (self.height * PIXELS_PER_POINT).ceil() + 2.0;
        width <= f64::from(MAX_EDGE)
            && height <= f64::from(MAX_EDGE)
            && width * height <= pixel_budget as f64
    }
}

#[derive(Debug)]
struct FullGridImageBudgetExceeded {
    sheet: String,
}

impl std::fmt::Display for FullGridImageBudgetExceeded {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "Full worksheet capture {}!A1:XFD1048576 exceeds the single-image budget; refusing partition", self.sheet)
    }
}

impl std::error::Error for FullGridImageBudgetExceeded {}

pub(super) fn full_grid_budget_exceeded(error: &anyhow::Error) -> bool {
    error.is::<FullGridImageBudgetExceeded>()
}

/// Coalescing emits canonical addresses before either this guard or reporting.
pub(super) fn is_full_grid(candidate: &Candidate) -> bool {
    candidate.cell == "A1:XFD1048576"
}

/// Merge adjacent grid cells without filling holes or changing selected coverage.
/// The grid remains an internal candidate index, never an image-size decision.
pub(super) fn coalesce(selected: &BTreeSet<Candidate>) -> Result<BTreeSet<Candidate>> {
    let mut bands: BTreeMap<(String, u32, u32), Vec<Rectangle>> = BTreeMap::new();
    for candidate in selected {
        let rect = Rectangle::parse(&candidate.cell)?;
        bands
            .entry((candidate.sheet.clone(), rect.top, rect.bottom))
            .or_default()
            .push(rect);
    }
    let mut columns: BTreeMap<(String, u32, u32), Vec<Rectangle>> = BTreeMap::new();
    for ((sheet, _, _), mut band) in bands {
        band.sort_by_key(|rect| rect.left);
        let mut merged: Vec<Rectangle> = Vec::new();
        for rect in band {
            if let Some(last) = merged.last_mut().filter(|last| last.right + 1 == rect.left) {
                last.right = rect.right;
            } else {
                merged.push(rect);
            }
        }
        for rect in merged {
            columns
                .entry((sheet.clone(), rect.left, rect.right))
                .or_default()
                .push(rect);
        }
    }
    let mut result = BTreeSet::new();
    for ((sheet, _, _), mut column) in columns {
        column.sort_by_key(|rect| rect.top);
        let mut merged: Vec<Rectangle> = Vec::new();
        for rect in column {
            if let Some(last) = merged.last_mut().filter(|last| last.bottom + 1 == rect.top) {
                last.bottom = rect.bottom;
            } else {
                merged.push(rect);
            }
        }
        result.extend(merged.into_iter().map(|rect| Candidate {
            sheet: sheet.clone(),
            cell: rect.address(),
        }));
    }
    Ok(result)
}

/// Bound pending Office.js range objects without limiting capture coverage.
#[cfg(test)]
pub(super) const MEASUREMENT_BATCH_SIZE: usize = crate::capture_settings::DEFAULT_GEOMETRY_RANGES;

/// Measure independent ranges together while preserving every state's image limits.
/// Oversized children enter later batches; zero-area leaves retain explicit coverage.
pub(super) fn plan_batched(
    selected: &BTreeSet<Candidate>,
    pixel_budget: u64,
    mut batch_size: impl FnMut() -> Result<usize>,
    mut measure: impl FnMut(&[Candidate]) -> Result<Vec<BTreeMap<LaneId, Geometry>>>,
) -> Result<BTreeMap<Candidate, BTreeMap<LaneId, Geometry>>> {
    ensure!((500_000..=MAX_PIXELS).contains(&pixel_budget), "Invalid image partition budget");
    let mut pending: Vec<_> = coalesce(selected)?.into_iter().collect();
    // Check whole-sheet single-image obligations before subdividing other ranges.
    // A later rejection must not require thousands of unrelated geometry calls.
    pending.sort_by_key(is_full_grid);
    let mut leaves = BTreeMap::new();
    while let Some(first) = pending.pop() {
        let limit = batch_size()?;
        ensure!(
            (1..=crate::capture_settings::MAX_GEOMETRY_RANGES).contains(&limit),
            "Invalid geometry package size"
        );
        let mut batch = vec![first];
        while batch.len() < limit
            && pending
                .last()
                .is_some_and(|next| next.sheet == batch[0].sheet)
        {
            batch.push(pending.pop().unwrap());
        }
        let measured = measure(&batch)?;
        ensure!(
            measured.len() == batch.len(),
            "Incomplete geometry batch coverage"
        );
        for (candidate, geometries) in batch.into_iter().zip(measured) {
            ensure!(!geometries.is_empty(), "No live capture states to measure");
            for geometry in geometries.values() {
                geometry.validate()?;
            }
            let oversized = geometries
                .iter()
                .filter(|(_, g)| !g.fits_pixel_budget(pixel_budget))
                .max_by(|(_, a), (_, b)| (a.width * a.height).total_cmp(&(b.width * b.height)));
            let Some((_, &geometry)) = oversized else {
                leaves.insert(candidate, geometries);
                continue;
            };
            if is_full_grid(&candidate) {
                return Err(FullGridImageBudgetExceeded { sheet: candidate.sheet }.into());
            }
            let rect = Rectangle::parse(&candidate.cell)?;
            let vertical = if rect.left == rect.right {
                true
            } else if rect.top == rect.bottom {
                false
            } else {
                geometry.height >= geometry.width
            };
            let (start, end) = if vertical {
                (rect.top, rect.bottom)
            } else {
                (rect.left, rect.right)
            };
            ensure!(
                start < end,
                "A single cell exceeds the safe image export budget: {}!{}",
                candidate.sheet,
                candidate.cell
            );
            // Estimate a useful fan-out from the measured excess, then validate every
            // child in every state. Uneven or hidden rows can require further splits.
            // Bound each expansion, not the final coverage or number of captures.
            let width = geometry.width * PIXELS_PER_POINT + 2.0;
            let height = geometry.height * PIXELS_PER_POINT + 2.0;
            let edge = if vertical { height } else { width };
            let estimate = (edge / f64::from(MAX_EDGE))
                .max(width * height / pixel_budget as f64)
                .ceil() as u32;
            let length = end - start + 1;
            let parts = estimate.clamp(2, length.min(128));
            for index in (0..parts).rev() {
                let mut child = rect;
                let low = start + length * index / parts;
                let high = start + length * (index + 1) / parts - 1;
                if vertical {
                    child.top = low;
                    child.bottom = high;
                } else {
                    child.left = low;
                    child.right = high;
                }
                pending.push(Candidate {
                    sheet: candidate.sheet.clone(),
                    cell: child.address(),
                });
            }
        }
    }
    Ok(leaves)
}

/// Keep scalar experiment fixtures available through the same partition algorithm.
#[cfg(test)]
fn plan(
    selected: &BTreeSet<Candidate>,
    mut measure: impl FnMut(&Candidate) -> Result<BTreeMap<LaneId, Geometry>>,
) -> Result<BTreeMap<Candidate, BTreeMap<LaneId, Geometry>>> {
    plan_batched(
        selected,
        MAX_PIXELS,
        || Ok(MEASUREMENT_BATCH_SIZE),
        |batch| batch.iter().map(&mut measure).collect(),
    )
}

#[cfg(test)]
mod tests {
    use anyhow::Context;
    use super::*;
    fn candidate(cell: &str) -> Candidate {
        Candidate {
            sheet: "Data".into(),
            cell: cell.into(),
        }
    }

    #[test]
    fn smaller_export_budget_preserves_each_cell_in_both_states() -> Result<()> {
        let selected = [candidate("A1:O128")].into();
        let leaves = plan_batched(&selected, 500_000, || Ok(64), |batch| {
            batch.iter().map(|candidate| {
                let rect = Rectangle::parse(&candidate.cell)?;
                Ok([LaneId::OR, LaneId::SDR].into_iter().map(|lane| {
                    let row_height = if lane == LaneId::OR { 12.75 } else { 15.0 };
                    (lane, Geometry {
                        left: f64::from(rect.left - 1) * 46.75,
                        top: f64::from(rect.top - 1) * row_height,
                        width: f64::from(rect.right - rect.left + 1) * 46.75,
                        height: f64::from(rect.bottom - rect.top + 1) * row_height,
                    })
                }).collect())
            }).collect()
        })?;
        assert!(leaves.len() > 1);
        let mut cells = BTreeSet::new();
        for (candidate, states) in leaves {
            assert_eq!(states.len(), 2);
            assert!(states.values().all(|geometry| geometry.fits_pixel_budget(500_000)));
            let rect = Rectangle::parse(&candidate.cell)?;
            for row in rect.top..=rect.bottom {
                for column in rect.left..=rect.right {
                    assert!(cells.insert((row, column)), "Partition overlaps");
                }
            }
        }
        assert_eq!(cells, (1..=128).flat_map(|row| (1..=15).map(move |column| (row, column))).collect());
        Ok(())
    }

    #[test]
    fn full_logical_grid_is_one_image_when_all_measured_states_fit() -> Result<()> {
        let selected = [candidate("A1:XFD1048576")].into();
        let mut calls = 0;
        let measured = plan(&selected, |_| {
            calls += 1;
            Ok([LaneId::OR, LaneId::SDR].into_iter().map(|lane| (lane, Geometry {
                left: 0.0, top: 0.0, width: 630.0, height: 360.0,
            })).collect())
        })?;
        assert_eq!(calls, 1);
        assert_eq!(measured.len(), 1);
        assert_eq!(measured.keys().next().unwrap().cell, "A1:XFD1048576");
        Ok(())
    }

    #[test]
    fn oversized_full_grid_fails_before_any_partition_in_either_state() {
        let selected = [candidate("A1:XFD1048576")].into();
        for oversized_lane in [LaneId::OR, LaneId::SDR] {
            let mut calls = 0;
            let error = plan(&selected, |_| {
                calls += 1;
                Ok([LaneId::OR, LaneId::SDR].into_iter().map(|lane| (lane, Geometry {
                    left: 0.0, top: 0.0, width: 630.0,
                    height: if lane == oversized_lane { 15_000_000.0 } else { 360.0 },
                })).collect())
            }).unwrap_err();
            assert_eq!(calls, 1);
            assert!(full_grid_budget_exceeded(&error));
        }
    }

    #[test]
    fn rejects_oversized_full_grid_before_partitioning_another_sheet() {
        let selected = [
            Candidate { sheet: "A".into(), cell: "A1:XFD1048576".into() },
            Candidate { sheet: "Z".into(), cell: "Q129:XFD1048576".into() },
        ].into();
        let mut calls = 0;
        let error = plan(&selected, |candidate| {
            calls += 1;
            assert_eq!(candidate.sheet, "A");
            Ok([(LaneId::OR, Geometry {
                left: 0.0, top: 0.0, width: 1_000_000.0, height: 15_000_000.0,
            })].into())
        }).unwrap_err();
        assert_eq!(calls, 1);
        assert!(full_grid_budget_exceeded(&error));
    }

    #[test]
    fn full_grid_priority_preserves_all_fitting_selected_regions() -> Result<()> {
        let selected = [
            Candidate { sheet: "A".into(), cell: "A1:XFD1048576".into() },
            Candidate { sheet: "Z".into(), cell: "Q129:Z130".into() },
        ].into();
        let result = plan(&selected, |_| Ok([(LaneId::OR, Geometry {
            left: 0.0, top: 0.0, width: 100.0, height: 100.0,
        })].into()))?;
        assert_eq!(result.keys().cloned().collect::<BTreeSet<_>>(), selected);
        Ok(())
    }

    #[test]
    fn geometry_batches_preserve_partition_and_reduce_round_trips() -> Result<()> {
        let selected = [candidate("A1:P1048576")].into();
        let geometry = |candidate: &Candidate| -> Result<BTreeMap<LaneId, Geometry>> {
            let rect = Rectangle::parse(&candidate.cell)?;
            Ok([
                (
                    LaneId::OR,
                    Geometry {
                        top: f64::from(rect.top - 1) * 15.,
                        left: 0.,
                        width: 1000.,
                        height: f64::from(rect.bottom - rect.top + 1) * 15.,
                    },
                ),
                (
                    LaneId::SDR,
                    Geometry {
                        top: 0.,
                        left: 0.,
                        width: 1000.,
                        height: 0.,
                    },
                ),
            ]
            .into())
        };
        let mut scalar_calls = 0;
        let scalar = plan(&selected, |candidate| {
            scalar_calls += 1;
            geometry(candidate)
        })?;
        let mut batches = 0;
        let batched = plan_batched(
            &selected,
            MAX_PIXELS,
            || Ok(MEASUREMENT_BATCH_SIZE),
            |batch| {
                assert!(!batch.is_empty() && batch.len() <= MEASUREMENT_BATCH_SIZE);
                batches += 1;
                batch.iter().map(geometry).collect()
            },
        )?;
        assert_eq!(scalar, batched);
        assert!(batches * 10 < scalar_calls);
        Ok(())
    }

    #[test]
    fn geometry_batches_separate_sheets_and_reject_incomplete_coverage() -> Result<()> {
        let selected = [
            candidate("A1:A1"),
            Candidate {
                sheet: "Other".into(),
                cell: "A1:A1".into(),
            },
        ]
        .into();
        let result = plan_batched(
            &selected,
            MAX_PIXELS,
            || Ok(MEASUREMENT_BATCH_SIZE),
            |batch| {
                assert!(batch
                    .iter()
                    .all(|candidate| candidate.sheet == batch[0].sheet));
                Ok(batch
                    .iter()
                    .map(|_| {
                        [(
                            LaneId::OR,
                            Geometry {
                                top: 0.,
                                left: 0.,
                                width: 0.,
                                height: 0.,
                            },
                        )]
                        .into()
                    })
                    .collect())
            },
        )?;
        assert_eq!(result.len(), 2);
        assert!(
            plan_batched(&selected, MAX_PIXELS, || Ok(MEASUREMENT_BATCH_SIZE), |_| Ok(Vec::new())).is_err()
        );
        Ok(())
    }

    #[test]
    fn merging_preserves_holes_and_separates_sheets() -> Result<()> {
        let selected = ["A1:P128", "Q1:AF128", "A129:P256"].map(candidate).into();
        let merged = coalesce(&selected)?;
        assert_eq!(
            merged,
            [candidate("A1:AF128"), candidate("A129:P256")].into()
        );
        Ok(())
    }

    #[test]
    fn tall_uniform_plan_measures_one_parent_and_each_leaf() -> Result<()> {
        let selected = [candidate("A1:P30000")].into();
        let mut calls = 0;
        let leaves = plan(&selected, |candidate| {
            calls += 1;
            let rect = Rectangle::parse(&candidate.cell)?;
            Ok([(
                LaneId::O,
                Geometry {
                    top: 0.,
                    left: 0.,
                    width: 1000.,
                    height: f64::from(rect.bottom - rect.top + 1) * 15.,
                },
            )]
            .into())
        })?;
        assert_eq!(calls, leaves.len() + 1);
        assert!(leaves
            .values()
            .all(|states| states.values().all(|geometry| geometry.fits())));
        let rows: u32 = leaves
            .keys()
            .map(|candidate| {
                let rect = Rectangle::parse(&candidate.cell).unwrap();
                rect.bottom - rect.top + 1
            })
            .sum();
        assert_eq!(rows, 30000);
        Ok(())
    }
    #[test]
    fn million_uniform_rows_avoid_binary_tree_round_trips() -> Result<()> {
        let mut calls = 0;
        let result = plan(&[candidate("B1:B1048576")].into(), |candidate| {
            calls += 1;
            let rect = Rectangle::parse(&candidate.cell)?;
            Ok([(LaneId::OR, Geometry {
                top: f64::from(rect.top - 1) * 15., left: 50., width: 100.,
                height: f64::from(rect.bottom - rect.top + 1) * 15.,
            })].into())
        })?;
        assert!(calls < 1500);
        let mut rectangles = result.keys().map(|c| Rectangle::parse(&c.cell))
            .collect::<Result<Vec<_>>>()?;
        rectangles.sort_by_key(|r| r.top);
        let mut next = 1;
        for rect in rectangles {
            assert_eq!((rect.left, rect.right, rect.top), (2, 2, next));
            next = rect.bottom + 1;
        }
        assert_eq!(next, 1048577);
        assert!(result.values().all(|states| states.values().all(|g| g.fits())));
        Ok(())
    }

    #[test]
    fn hidden_million_row_extent_needs_one_geometry_observation() -> Result<()> {
        let selected = [candidate("A1:P1048576")].into();
        let mut calls = 0;
        let result = plan(&selected, |_| {
            calls += 1;
            Ok([(
                LaneId::O,
                Geometry {
                    top: 15.0,
                    left: 0.0,
                    width: 1000.0,
                    height: 0.0,
                },
            )]
            .into())
        })?;
        assert_eq!(calls, 1);
        assert_eq!(result.len(), 1);
        Ok(())
    }

    #[test]
    fn invalid_or_indivisible_oversized_geometry_fails_instead_of_skipping() {
        let selected = [candidate("A1:A1")].into();
        assert!(plan(&selected, |_| Ok([(
            LaneId::O,
            Geometry {
                top: 0.0,
                left: 0.0,
                width: 100000.0,
                height: 100000.0,
            }
        )]
        .into()))
        .is_err());
        assert!(plan(&selected, |_| Ok([(
            LaneId::O,
            Geometry {
                top: f64::NAN,
                left: 0.0,
                width: 10.0,
                height: 0.0,
            }
        )]
        .into()))
        .is_err());
    }

    #[test]
    fn every_state_controls_splitting_and_no_rows_are_lost() -> Result<()> {
        let selected = [candidate("A1:P1000000")].into();
        let result = plan(&selected, |candidate| {
            let r = Rectangle::parse(&candidate.cell)?;
            // Only the last 1,000 rows are visible. Rebuilt Default is taller.
            let visible = r.bottom.saturating_sub(r.top.max(999001) - 1) as f64;
            Ok([
                (
                    LaneId::O,
                    Geometry {
                        top: 0.0,
                        left: 0.0,
                        width: 100.0,
                        height: 0.0,
                    },
                ),
                (
                    LaneId::SDR,
                    Geometry {
                        top: 0.0,
                        left: 0.0,
                        width: 100.0,
                        height: visible * 30.0,
                    },
                ),
            ]
            .into())
        })?;
        let mut rectangles = result
            .keys()
            .map(|c| Rectangle::parse(&c.cell))
            .collect::<Result<Vec<_>>>()?;
        rectangles.sort_by_key(|r| r.top);
                // A sparse visible suffix can add logarithmically many zero-area leaves;
        // these retain coverage without generating image exports.
        assert!(rectangles.len() > 1 && rectangles.len() < 32);
        assert!(result.values().filter(|states| !states[&LaneId::SDR].empty()).count() <= 4);
        assert_eq!(rectangles[0].top, 1);
        assert_eq!(rectangles.last().unwrap().bottom, 1_000_000);
        for pair in rectangles.windows(2) {
            assert_eq!(pair[0].bottom + 1, pair[1].top);
        }
        assert!(result
            .values()
            .all(|states| states.values().all(|g| g.fits())));
        Ok(())
    }

    #[test]
    #[ignore = "read-only Excel experiment; requires CAPTURE_GEOMETRY_WORKBOOK and CAPTURE_GEOMETRY_OUTPUT"]
    fn native_frpp_visible_geometry_plan() -> Result<()> {
        use std::{
            io::{BufRead, BufReader, Write},
            process::{Command, Stdio},
            time::Instant,
        };
        ensure!(
            std::env::var_os("CAPTURE_GEOMETRY_WORKBOOK").is_some(),
            "Inspection workbook is required"
        );
        let output = std::path::PathBuf::from(std::env::var("CAPTURE_GEOMETRY_OUTPUT")?);
        let mut child = Command::new("powershell.exe")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(crate::regression::repo_root().join(
                "docs/visual-validation/experiments/adaptive-capture/measure-existing-workbook.ps1",
            ))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut input = child.stdin.take().context("Missing probe stdin")?;
        let mut responses = BufReader::new(child.stdout.take().context("Missing probe stdout")?);
        let mut calls = 0;
        let started = Instant::now();
        let result = plan(&[candidate("A1:DN307921")].into(), |candidate| {
            serde_json::to_writer(&mut input, &serde_json::json!({"range":candidate.cell}))?;
            input.write_all(b"\n")?;
            input.flush()?;
            let mut line = String::new();
            ensure!(
                responses.read_line(&mut line)? > 0,
                "Geometry probe exited without evidence"
            );
            calls += 1;
            Ok([(
                LaneId::O,
                serde_json::from_str::<Geometry>(&line)?.validate()?,
            )]
            .into())
        });
        let elapsed = started.elapsed().as_secs_f64();
        drop(input);
        let status = child.wait()?;
        let result = result?;
        ensure!(status.success(), "Geometry probe failed");
        let report = serde_json::json!({"geometry_calls":calls,"elapsed_seconds":elapsed,
            "regions":result.iter().map(|(candidate,geometry)| serde_json::json!({"range":candidate.cell,"geometry":geometry})).collect::<Vec<_>>()});
        if let Some(parent) = output.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(output, serde_json::to_vec_pretty(&report)?)?;
        println!(
            "Native FRPP plan: {} regions, {calls} geometry calls, {elapsed:.3} seconds",
            result.len()
        );
        assert!(result.len() < 100);
        Ok(())
    }
}

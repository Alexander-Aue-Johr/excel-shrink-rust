//! Bounded follow-up observations; original candidates, images and verdicts are never replaced.
use super::super::{
    capture_context, capture_layout::Geometry, content_bounds::Rectangle, evidence::Evidence,
    Candidate,
};
use super::Workflow;
use anyhow::{Context, Result};
use std::{collections::BTreeMap, fs, time::Instant};

const MAX_CASES: usize = 2;
const MAX_ELAPSED_SECONDS: u64 = 120;

impl Workflow<'_, '_> {
    pub(super) fn check_capture_boundaries(&mut self) -> Result<()> {
        let started = Instant::now();
        let mut examined = 0;
        let candidates: Vec<_> = self.comparison.candidates.iter().cloned().collect();
        for (_, left, right) in self.pairs() {
            for candidate in &candidates {
                if examined >= MAX_CASES || started.elapsed().as_secs() >= MAX_ELAPSED_SECONDS {
                    return Ok(());
                }
                let old = [
                    self.states[&left].captures[candidate].clone(),
                    self.states[&right].captures[candidate].clone(),
                ];
                if !capture_context::eligible(&old[0], &old[1])? {
                    continue;
                }
                examined += 1;
                let original_range = Rectangle::parse(&candidate.cell)?;
                for additional_columns in [8, 64] {
                    if started.elapsed().as_secs() >= MAX_ELAPSED_SECONDS {
                        return Ok(());
                    }
                    let mut range = original_range;
                    range.right = range.right.saturating_add(additional_columns).min(16_384);
                    if range.right == original_range.right {
                        break;
                    }
                    let expanded = Candidate {
                        sheet: candidate.sheet.clone(),
                        cell: range.address(),
                    };
                    let measured = self
                        .comparison
                        .excel
                        .as_mut()
                        .context("Excel host missing")?
                        .measure_ranges(
                            &[
                                (left, vec![expanded.clone()]),
                                (right, vec![expanded.clone()]),
                            ],
                            &self.comparison.telemetry,
                        )?;
                    if measured
                        .iter()
                        .flatten()
                        .any(|geometry| geometry.empty() || !geometry.fits())
                    {
                        break;
                    }
                    let directory = self
                        .comparison
                        .args
                        .output
                        .join(format!("capture-context-{examined}-{additional_columns}"));
                    fs::create_dir(&directory)?;
                    let jobs = [
                        (left, expanded.clone(), directory.join("left.png")),
                        (right, expanded.clone(), directory.join("right.png")),
                    ];
                    // This diagnostic deliberately extends outside the original content envelope.
                    // Do not run it through the primary region partitioner, which would clip it.
                    let core_ranges = BTreeMap::from([(expanded.clone(), candidate.cell.clone())]);
                    let geometry = self
                        .comparison
                        .excel
                        .as_mut()
                        .context("Excel host missing")?
                        .capture_ranges(&jobs, &core_ranges, 64, &self.comparison.telemetry)?;
                    let expanded_evidence = [
                        Evidence {
                            path: Some(jobs[0].2.clone()),
                            geometry: geometry[0].clone(),
                        },
                        Evidence {
                            path: Some(jobs[1].2.clone()),
                            geometry: geometry[1].clone(),
                        },
                    ];
                    // Validate both the measured protocol and the returned image budgets.
                    for evidence in &expanded_evidence {
                        evidence.validate()?;
                        let measured: Geometry = serde_json::from_value(evidence.geometry.clone())?;
                        anyhow::ensure!(
                            measured.fits(),
                            "Expanded capture exceeds measured image budget"
                        );
                    }
                    let proof = capture_context::assess(
                        [&old[0], &old[1]],
                        [&expanded_evidence[0], &expanded_evidence[1]],
                    )?;
                    let proven = proof.proven();
                    self.context_checks
                        .entry((left, right, candidate.clone()))
                        .or_default()
                        .push(capture_context::Check {
                            expanded_range: expanded.cell,
                            outcome: if proven {
                                "capture_window_difference_proven"
                            } else {
                                "not_proven"
                            },
                            left_png: jobs[0].2.clone(),
                            right_png: jobs[1].2.clone(),
                            left_geometry: geometry[0].clone(),
                            right_geometry: geometry[1].clone(),
                            proof,
                        });
                    if proven {
                        break;
                    }
                }
            }
        }
        Ok(())
    }
}

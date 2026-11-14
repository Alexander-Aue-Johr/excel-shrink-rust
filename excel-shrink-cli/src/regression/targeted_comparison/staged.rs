//! Compare rebuilt resident states while retaining earlier save/rebuild XML as attribution controls.
#[path = "staged_formulas.rs"]
mod formula_diagnostics;
use super::{
    capture_layout::{self, Geometry},
    charts,
    evidence::Evidence,
    execution_plan::StateDecision,
    heights::{self, HeightCheck, HeightRun},
    telemetry::{LaneId, Lifecycle, Phase, StepStatus},
    xml_changes::{cell_candidates, AuditTimings, Snapshot, Transition},
    Candidate, Comparison,
};
use anyhow::{ensure, Context, Result};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs,
    path::{Path, PathBuf},
    time::Instant,
};

struct WorkbookState {
    path: PathBuf,
    xml: Snapshot,
    captures: BTreeMap<Candidate, Evidence>,
    geometries: BTreeMap<Candidate, Geometry>,
    charts: charts::Captures,
    heights: BTreeMap<(String, Vec<(u32, u32)>), Vec<HeightRun>>,
}

#[derive(Serialize)]
pub(super) struct VisualFinding {
    sheet: String,
    cell: String,
    pixels_differ: bool,
    geometry_differs: bool,
    blank_margin_ignored: bool,
    capture_extent_ignored: bool,
    empty_geometry_ignored: bool,
    pixels_compared: bool,
    rendering_differs: bool,
    left_rendering: &'static str,
    right_rendering: &'static str,
    left_geometry: serde_json::Value,
    right_geometry: serde_json::Value,
    left_png: Option<PathBuf>,
    right_png: Option<PathBuf>,
}

#[derive(Serialize)]
pub(super) struct VisualComparison {
    pub label: String,
    left: LaneId,
    right: LaneId,
    findings: Vec<VisualFinding>,
    selected_region_count: usize,
    pub charts: Vec<charts::Finding>,
}

impl VisualComparison {
    /// Summary counters refer only to an actually observed pair, never omitted states.
    pub(super) fn region_differences(&self, left: LaneId, right: LaneId) -> Option<usize> {
        (self.left == left && self.right == right).then(|| {
            self.findings
                .iter()
                .filter(|finding| {
                    finding.pixels_differ || finding.geometry_differs || finding.rendering_differs
                })
                .count()
        })
    }
}

struct Workflow<'a, 'b> {
    comparison: &'a mut Comparison<'b>,
    states: BTreeMap<LaneId, WorkbookState>,
    inspected: BTreeSet<(LaneId, LaneId)>,
    requested_candidates: BTreeSet<Candidate>,
    content_bounds: super::content_bounds::ContentBounds,
    original_save_keys: BTreeSet<[u8; 32]>,
}

impl Comparison<'_> {
    /// Rebuild comparison partners in their existing processes and retain their earlier XML controls.
    pub(super) fn execute_staged_comparison(&mut self) -> Result<()> {
        Workflow {
            comparison: self,
            states: BTreeMap::new(),
            inspected: BTreeSet::new(),
            requested_candidates: BTreeSet::new(),
            content_bounds: super::content_bounds::ContentBounds::default(),
            original_save_keys: BTreeSet::new(),
        }
        .execute()
    }
}

impl Workflow<'_, '_> {
    /// Each call advances one observable domain phase; retained states make late discovery safe.
    fn execute(&mut self) -> Result<()> {
        self.open_and_save_controls()?;
        self.optimize_and_register_states()?;
        // Input and save controls explain provenance. Only the compared rebuilt
        // partners select captures, together with layout, CF and live-height guards.
        self.comparison.candidates.clear();
        self.rebuild_in_place(LaneId::O, LaneId::OR)?;
        self.rebuild_in_place(LaneId::SD, LaneId::SDR)?;
        self.rebuild_in_place(LaneId::CP, LaneId::CPR)?;
        // Opening/save controls explain drift. Only the compared rebuilt
        // states define visual coverage, including their native drawing bounds.
        self.content_bounds = super::content_bounds::ContentBounds::default();
        for state in self.states.values() {
            self.content_bounds.include(&state.xml);
        }
        let inventories = self.chart_inventories()?;
        self.inspect_available_pairs(&inventories)?;
        self.capture_chart_states(inventories)?;
        self.capture_missing_regions()?;
        self.publish_available_comparisons("Original and variants rebuilt in their existing processes")?;
        self.close_states()?;
        self.project_legacy_findings()?;
        self.record_formula_diagnostics();
        self.comparison.complete()
    }

    fn open_and_save_controls(&mut self) -> Result<()> {
        self.comparison.record_input_identity()?;
        let include_default = !self.comparison.report.input_identity.identical();
        if !include_default {
            self.skip_state(
                LaneId::SD,
                StateDecision::SkippedIdenticalInput { source: LaneId::O },
                "Default unchanged — identical input bytes",
            )?;
            self.skip_state(
                LaneId::SDR,
                StateDecision::SkippedIdenticalInput { source: LaneId::O },
                "Default rebuild omitted — identical input bytes",
            )?;
        }
        if self.comparison.args.skip_check_performance {
            self.comparison
                .report
                .state_decisions
                .insert(LaneId::CP, StateDecision::Disabled);
            self.comparison
                .report
                .state_decisions
                .insert(LaneId::CPR, StateDecision::Disabled);
        }
        self.comparison.open_workbooks(include_default)?;
        self.comparison.save_input_controls(include_default)?;
        let raw_original = self.comparison.args.original.clone();
        let raw_default = self.comparison.args.default.clone();
        let original = self.comparison.paths.original.clone();
        let default = self.comparison.paths.default.clone();
        self.audit("original opening/saving control", &raw_original, &original)?;
        if include_default {
            self.audit(
                "default input versus original input",
                &raw_original,
                &raw_default,
            )?;
            self.audit("default opening/saving control", &raw_default, &default)?;
        }
        self.comparison.telemetry.update(|state| {
            for id in [LaneId::O, LaneId::SD]
                .into_iter()
                .filter(|id| *id == LaneId::O || include_default)
            {
                state.step(id, Phase::InspectSave, StepStatus::Done);
            }
        })?;
        self.register(LaneId::O, original)?;
        if include_default {
            self.register(LaneId::SD, default)?;
        }
        Ok(())
    }

    /// A skipped state has no Excel process and no invented screenshots or rebuild results.
    fn skip_state(&mut self, id: LaneId, decision: StateDecision, note: &str) -> Result<()> {
        self.comparison.report.state_decisions.insert(id, decision);
        self.comparison.telemetry.update(|state| {
            let lane = state.lane(id);
            lane.lifecycle = Lifecycle::Skipped;
            lane.decision_note = Some(note.into());
            lane.captures_total = Some(0);
            lane.capture_selection_complete = true;
            for step in lane.steps.values_mut() {
                *step = StepStatus::Skipped;
            }
        })
    }

    fn optimize_and_register_states(&mut self) -> Result<()> {
        self.comparison.optimize_performance_copy()?;
        if !self.comparison.args.skip_check_performance {
            let output = &self.comparison.args.output;
            let original = self.comparison.paths.original.clone();
            let before = output.join("check-performance.before-optimization.xlsx");
            let after = output.join("check-performance.after-optimization.xlsx");
            if self.comparison.performance.cache_hit {
                self.audit(
                    "current Original versus cached generation control",
                    &original,
                    &self
                        .comparison
                        .args
                        .output
                        .join("check-performance.cached-original.xlsx"),
                )?;
                self.audit(
                    "cached Check Performance reopening/saving control",
                    &after,
                    &self
                        .comparison
                        .performance
                        .path
                        .clone()
                        .context("Missing CP path")?,
                )?;
            }
            self.audit(
                "Check Performance copy opening/saving control",
                &original,
                &before,
            )?;
            self.audit("Check Performance optimization", &before, &after)?;
            self.register(
                LaneId::CP,
                self.comparison
                    .performance
                    .path
                    .clone()
                    .context("Missing CP path")?,
            )?;
        }
        Ok(())
    }

    fn register(&mut self, id: LaneId, path: PathBuf) -> Result<()> {
        self.comparison
            .telemetry
            .update(|state| state.step(id, Phase::Discover, StepStatus::Running))?;
        let xml = self.read_bounded_snapshot(id, &path)?;
        self.content_bounds.include(&xml);
        self.comparison
            .telemetry
            .update(|state| state.step(id, Phase::Discover, StepStatus::Done))?;
        self.comparison.report.state_decisions.insert(
            id,
            StateDecision::Observed {
                method: if matches!(id, LaneId::OR | LaneId::SDR | LaneId::CPR) {
                    "inplace-rebuild"
                } else {
                    "open-save"
                },
            },
        );
        self.states.insert(
            id,
            WorkbookState {
                path,
                xml,
                captures: BTreeMap::new(),
                geometries: BTreeMap::new(),
                charts: charts::Captures::default(),
                heights: BTreeMap::new(),
            },
        );
        Ok(())
    }

    /// Qualify closed drawing frames against this exact saved/rebuilt native state.
    fn read_bounded_snapshot(&mut self, id: LaneId, path: &Path) -> Result<Snapshot> {
        let xml = self.comparison.snapshots.read(path)?;
        if !xml.sheets.values().any(|sheet| {
            sheet.bottom == 1_048_576 || sheet.right == 16_384
        }) {
            return Ok(xml);
        }
        let plan = crate::regression::office_plan::build_workbook_visual_plan(path)?;
        let mut qualified = BTreeSet::new();
        let mut qualified_legacy_areas = BTreeMap::new();
        let digest = crate::regression::artifact_cache::hash_file(path)?;
        for sheet in plan.sheets.into_iter()
            .filter(|sheet| {
                sheet.drawing_fallback_required
                    || xml.sheets.get(&sheet.sheet).is_some_and(|state| {
                        state.bottom == 1_048_576 || state.right == 16_384
                    })
            })
        {
            let lines = super::ole_metadata::line_frames(path, &sheet.sheet).and_then(|lines| {
                ensure!(!lines.is_empty(), "No closed line objects");
                Ok(lines)
            });
            let (lines, icons, notes) = match lines {
                Ok(lines) => (lines, Vec::new(), Vec::new()),
                Err(line_error) => match super::ole_metadata::icon_frames(path, &sheet.sheet) {
                    Ok(icons) => (Vec::new(), icons, Vec::new()),
                    Err(icon_error) => match super::ole_metadata::note_frames(path, &sheet.sheet) {
                        Ok(notes) => (Vec::new(), Vec::new(), notes),
                        Err(note_error) => {
                            self.comparison.report.native_drawing_bounds.push(serde_json::json!({
                                "lane": id.key(), "sheet": sheet.sheet, "workbook_sha256": digest,
                                "stage": "xml_object_qualification", "qualified": false,
                                "reason": format!("Lines: {line_error:#}; PDF icon: {icon_error:#}; Notes: {note_error:#}"),
                            }));
                            continue;
                        }
                    },
                }
            };
            if lines.is_empty() && icons.is_empty() && notes.is_empty() {
                continue;
            }
            let rectangle = super::content_bounds::Rectangle {
                top: 1,
                left: 1,
                // A line on the first context-row boundary still needs room
                // for its stroke and rasterization padding.
                bottom: (sheet.bottom_row.max(icons.iter().map(|icon| icon.anchor_last_row)
                    .max().unwrap_or(0)).max(notes.iter().map(|note| note.row).max().unwrap_or(0))
                    + 2).min(1_048_576),
                right: (sheet.base_right_column.max(icons.iter().map(|icon| icon.anchor_last_column)
                    .max().unwrap_or(0)).max(notes.iter().map(|note| note.column).max().unwrap_or(0))
                    + 1).min(16_384),
            };
            let area = Candidate {
                sheet: sheet.sheet.clone(),
                cell: rectangle.address(),
            };
            let host = self.comparison.excel.as_mut()
                .context("Excel host missing")?;
            let inventory = if notes.is_empty() {
                host.reference_objects(id, &sheet.sheet, &self.comparison.telemetry)?
            } else {
                host.legacy_note_objects(id, &sheet.sheet, &self.comparison.telemetry)?
            };
            let geometries = host.measure_ranges(
                &[(id, vec![area.clone()])], &self.comparison.telemetry,
            )?;
            let result = if !notes.is_empty() {
                super::reference_objects::validate_note_sheet(
                    &inventory, &sheet.sheet, &geometries[0], &notes,
                )
            } else if icons.is_empty() {
                super::reference_objects::validate_line_sheet(&inventory, &geometries[0], &lines)
            } else {
                super::reference_objects::validate_icon_sheet(&inventory, &geometries[0], &icons)
            };
            self.comparison.report.native_drawing_bounds.push(serde_json::json!({
                "lane": id.key(), "sheet": sheet.sheet, "workbook_sha256": digest,
                "area": area, "geometries": geometries[0], "inventory": inventory,
                "line_frames": lines, "icon_frames": icons, "note_frames": notes,
                "qualified": result.is_ok(),
                "reason": result.as_ref().err().map(|error| format!("{error:#}")),
            }));
            if result.is_ok() {
                // Capture the qualified object area even when cell XML is unchanged.
                self.requested_candidates.insert(area);
                if !icons.is_empty() || !notes.is_empty() {
                    qualified_legacy_areas.insert(sheet.sheet.clone(), rectangle);
                }
                qualified.insert(sheet.sheet);
            }
        }
        // Preserve each rejection reason even if later capture planning fails.
        crate::regression::artifact_cache::atomic_write(
            &self.comparison.args.output.join("native-drawing-bounds.json"),
            &serde_json::to_vec_pretty(&self.comparison.report.native_drawing_bounds)?,
        )?;
        if qualified.is_empty() {
            return Ok(xml);
        }
        // Keep qualified snapshots out of the archive-only audit cache. A later
        // state needs its own native observations even when archive bytes match.
        let legacy_sheets = qualified_legacy_areas.keys().cloned().collect();
        let mut bounded = Snapshot::read_with_qualified_drawings(
            path, &self.comparison.args.output.join("xml-scratch"), &qualified, &legacy_sheets,
        )?;
        // Keep icon frames and hidden-note indicator cells inside later clipping.
        for (name, area) in qualified_legacy_areas {
            let sheet = bounded.sheets.get_mut(&name).context("Qualified legacy-object sheet missing")?;
            sheet.visual_bounds = Some(match sheet.visual_bounds {
                Some(previous) => super::content_bounds::Rectangle {
                    top: previous.top.min(area.top), left: previous.left.min(area.left),
                    bottom: previous.bottom.max(area.bottom), right: previous.right.max(area.right),
                },
                None => area,
            });
        }
        ensure!(
            crate::regression::artifact_cache::hash_file(path)? == digest,
            "Workbook changed during native drawing qualification"
        );
        Ok(bounded)
    }

    /// Enumerate rebuilt chart identities and live placement before deciding which images are needed.
    fn chart_inventories(&mut self) -> Result<BTreeMap<LaneId, Vec<charts::Inventory>>> {
        let mut result = BTreeMap::new();
        for &id in self.states.keys() {
            let inventory = self.comparison.excel.as_mut().context("Excel host missing")?
                .charts(id, &self.comparison.telemetry)?;
            result.insert(id, inventory);
        }
        Ok(result)
    }

    /// A shared state may have several partners. Skip only charts proved unchanged for every pair.
    fn capture_chart_states(
        &mut self,
        inventories: BTreeMap<LaneId, Vec<charts::Inventory>>,
    ) -> Result<()> {
        let mut checks = self.comparison.report.chart_dependencies.iter();
        let mut skipped: BTreeSet<_> = checks.next()
            .map(|check| check.decisions.iter()
                .filter(|decision| decision.unchanged)
                .map(|decision| decision.chart.clone())
                .collect())
            .unwrap_or_default();
        for check in checks {
            skipped.retain(|chart| check.decisions.iter().any(|d| d.chart == *chart && d.unchanged));
        }
        for (id, inventory) in inventories {
            let captures = self.capture_charts(id, inventory, &skipped)?;
            self.states.get_mut(&id).unwrap().charts = captures;
        }
        Ok(())
    }

    /// Export unresolved charts; dependency-only observations never claim pixel equality.
    fn capture_charts(
        &mut self,
        id: LaneId,
        inventory: Vec<charts::Inventory>,
        skipped: &BTreeSet<charts::Chart>,
    ) -> Result<charts::Captures> {
        let phase = if matches!(id, LaneId::O | LaneId::SD | LaneId::CP) {
            Phase::CaptureBefore
        } else {
            Phase::CaptureAfter
        };
        self.comparison
            .telemetry
            .update(|state| state.step(id, phase, StepStatus::Running))?;
        let captures = charts::capture(
            self.comparison
                .excel
                .as_mut()
                .context("Excel host missing")?,
            id,
            &self
                .comparison
                .args
                .output
                .join(format!("charts-{}", id.key())),
            &self.comparison.telemetry,
            inventory,
            skipped,
        )?;
        self.comparison.report.capture_counts.insert(
            format!("{}:charts", id.key()),
            charts::image_count(&captures),
        );
        self.comparison
            .telemetry
            .update(|state| state.step(id, phase, StepStatus::Done))?;
        Ok(captures)
    }

    fn audit(&mut self, label: &str, before: &Path, after: &Path) -> Result<()> {
        let total_started = Instant::now();
        self.comparison.telemetry.update(|state| {
            for &id in self.states.keys() {
                state.lane(id).capture_selection_complete = false;
            }
        })?;
        let read_started = Instant::now();
        let a = self.comparison.snapshots.read(before)?;
        let b = self.comparison.snapshots.read(after)?;
        let read_snapshots = read_started.elapsed().as_millis() as u64;
        let differences_started = Instant::now();
        self.content_bounds.include(&a);
        self.content_bounds.include(&b);
        let (mut changes, skipped_outside_content_cell_changes) = a.content_changes(&b)?;
        let differences = differences_started.elapsed().as_millis() as u64;
        self.publish_candidate_count()?;
        let attribution_started = Instant::now();
        if label == "original opening/saving control" {
            self.original_save_keys.clear();
            for change in &mut changes {
                self.original_save_keys.insert(change_key(change)?);
                change.also_in_original_open_save = true;
            }
        } else if !self.original_save_keys.is_empty() {
            for change in &mut changes {
                change.also_in_original_open_save =
                    self.original_save_keys.contains(&change_key(change)?);
            }
        }
        let attribution = attribution_started.elapsed().as_millis() as u64;
        let write_started = Instant::now();
        let changes_file = super::change_evidence::write(
            &self.comparison.args.output,
            self.comparison.report.transitions.len(),
            &changes,
        )?;
        let write_evidence = write_started.elapsed().as_millis() as u64;
        self.comparison.report.transitions.push(Transition {
            label: label.into(),
            before_file: before.into(),
            after_file: after.into(),
            change_count: changes.len(),
            changes_file,
            skipped_outside_content_cell_changes,
            timings_ms: Some(AuditTimings {
                read_snapshots,
                differences,
                attribution,
                write_evidence,
                total: total_started.elapsed().as_millis() as u64,
            }),
        });
        self.comparison.telemetry.update(|state| {
            state.report = self.comparison.report.telemetry_summary();
        })?;
        Ok(())
    }

    fn publish_candidate_count(&mut self) -> Result<()> {
        self.comparison.report.candidate_count = self.comparison.candidates.len();
        self.comparison
            .telemetry
            .update(|state| state.candidates(self.comparison.candidates.len()))
    }

    /// Rebuild one resident workbook, retaining its saved XML as the pre-state control.
    fn rebuild_in_place(&mut self, source: LaneId, target: LaneId) -> Result<()> {
        let Some(previous) = self.states.remove(&source) else {
            return Ok(());
        };
        let path = self.comparison.args.output.join(format!("{}-rebuilt.xlsx", target.key()));
        let pid = self.comparison.excel.as_mut().context("Excel host missing")?
            .move_to_rebuild(source, target, &path, &self.comparison.telemetry)?;
        self.comparison.report.excel_pids.insert(target.key().into(), pid);
        self.comparison.telemetry.update(|state| {
            let started = state.lane(source).process_started_at;
            state.lane(source).decision_note = Some(format!(
                "Same process transferred to {}; pre-state retained as XML only", target.key()));
            let lane = state.lane(target);
            lane.pid = Some(pid);
            lane.process_started_at = started;
            lane.process_alive = Some(true);
            lane.steps.insert(Phase::Open, StepStatus::Skipped);
            lane.lifecycle = Lifecycle::Open;
            lane.decision_note = Some("Rebuilt in the existing Excel process".into());
        })?;
        self.comparison.rebuild(target)?;
        self.audit(&format!("{} in-place rebuild and save", source.key()), &previous.path, &path)?;
        self.register(target, path)?;
        Ok(())
    }
    fn inspect_available_pairs(&mut self, inventories: &BTreeMap<LaneId, Vec<charts::Inventory>>) -> Result<()> {
        let pairs = self.pairs();
        for (_, left, right) in pairs {
            if !self.inspected.insert((left, right)) {
                continue;
            }
            let a = self.states[&left].xml.clone();
            let b = self.states[&right].xml.clone();
            ensure!(
                a.sheets.keys().eq(b.sheets.keys()),
                "Sheet set changed; targeted coverage is incomplete"
            );
            let height_checks_start = self.comparison.report.height_checks.len();
            self.comparison.telemetry.update(|state| {
                state.step(left, Phase::MeasureHeights, StepStatus::Running);
                state.step(right, Phase::MeasureHeights, StepStatus::Running);
            })?;
            for sheet in a.sheets.keys() {
                let (spans, fixed) = heights::selection(&a, &b, sheet, self.content_bounds.last_relevant_row(sheet))?;
                if spans.is_empty() && fixed == 0 {
                    continue;
                }
                let check = HeightCheck {
                    left: left.key().into(),
                    right: right.key().into(),
                    sheet: sheet.clone(),
                    checked_spans: spans.clone(),
                    unchanged_fixed_rows: fixed,
                    differences: Vec::new(),
                    complete: false,
                    height_only_row_metadata_exclusions: Vec::new(),
                };
                let index = self.comparison.report.height_checks.len();
                self.comparison.report.height_checks.push(check);
                let before = self.read_heights(left, sheet, &spans)?;
                let after = self.read_heights(right, sheet, &spans)?;
                let mut selected =
                    self.comparison.report.height_checks[index].compare(&before, &after)?;
                if let Some(bounds) = self.content_bounds.envelope(sheet) {
                    if self.comparison.report.height_checks[index].changed_before(bounds.top) {
                        selected.insert(Candidate {
                            sheet: sheet.clone(),
                            cell: super::content_bounds::Rectangle { bottom: bounds.top, ..bounds }.address(),
                        });
                    }
                }
                self.requested_candidates.extend(selected);
                self.publish_candidate_count()?;
            }
            self.comparison.telemetry.update(|state| {
                state.step(left, Phase::MeasureHeights, StepStatus::Done);
                state.step(right, Phase::MeasureHeights, StepStatus::Done);
            })?;
            let mut conditional_after = b.clone();
            for check in &mut self.comparison.report.height_checks[height_checks_start..] {
                let name = check.sheet.clone();
                check.normalize_equal_height_metadata(
                    &a.sheets[&name],
                    conditional_after.sheets.get_mut(&name).expect("Partner sheet checked above"),
                );
            }
            let (changes, _) = a.content_changes(&b)?;
            self.requested_candidates.extend(cell_candidates(&changes));
            super::layout_candidates::select(
                &a, &b, &self.content_bounds, &mut self.requested_candidates,
            )?;
            let decisions = super::conditional_formatting::select(
                &a,
                &conditional_after,
                &changes,
                &mut self.requested_candidates,
            )?;
            let chart_decisions = super::chart_dependencies::select(
                &self.states[&left].path, &self.states[&right].path, &a, &b, &decisions,
                &inventories[&left], &inventories[&right], self.comparison.args.chart_capture_mode,
            );
            self.comparison.report.chart_dependencies.push(super::chart_dependencies::Check {
                left, right, mode: self.comparison.args.chart_capture_mode, decisions: chart_decisions,
            });
            self.comparison.report.conditional_formatting.push(
                super::conditional_formatting::Check {
                    left: left.key().into(),
                    right: right.key().into(),
                    decisions,
                },
            );
            self.comparison
                .telemetry
                .update(|state| state.report = self.comparison.report.telemetry_summary())?;
            self.publish_candidate_count()?;
        }
        Ok(())
    }

    fn read_heights(
        &mut self,
        id: LaneId,
        sheet: &str,
        spans: &[(u32, u32)],
    ) -> Result<Vec<HeightRun>> {
        if spans.is_empty() {
            return Ok(Vec::new());
        }
        self.comparison.telemetry.update(|state| {
            state.lane(id).current_sheet = Some(sheet.into());
            state.lane(id).current_range = Some(format!(
                "row heights {}..{} ({} spans)",
                spans[0].0,
                spans[spans.len() - 1].1,
                spans.len()
            ));
        })?;
        let key = (sheet.into(), spans.to_vec());
        if let Some(cached) = self.states[&id].heights.get(&key) {
            return Ok(cached.clone());
        }
        let response = self
            .comparison
            .excel
            .as_mut()
            .context("Excel host missing")?
            .height_runs(id, sheet, spans, &self.comparison.telemetry)?;
        let runs: Vec<HeightRun> = serde_json::from_value(response["runs"].clone())?;
        heights::validate(&runs, spans)?;
        // A validated height reply is native geometry progress. Large workbooks
        // can spend longer than the idle deadline measuring many small sheets.
        self.comparison
            .telemetry
            .progress(|state| state.capture_progress_sequence += 1)?;
        self.states
            .get_mut(&id)
            .unwrap()
            .heights
            .insert(key, runs.clone());
        Ok(runs)
    }

    /// Stable candidate-derived filenames prevent late insertions from overwriting earlier images.
    fn capture_missing_regions(&mut self) -> Result<()> {
        let started = Instant::now();
        self.prepare_capture_partition()?;
        let mut pending: BTreeMap<_, VecDeque<_>> = self
            .states
            .iter()
            .map(|(&id, workbook)| {
                (
                    id,
                    self.comparison
                        .candidates
                        .iter()
                        .filter(|candidate| !workbook.captures.contains_key(*candidate))
                        .cloned()
                        .collect(),
                )
            })
            .collect();
        for &id in self.states.keys() {
            fs::create_dir_all(
                self.comparison
                    .args
                    .output
                    .join(format!("evidence-{}", id.key())),
            )?;
            self.comparison
                .telemetry
                .update(|state| state.step(id, capture_phase(id), StepStatus::Running))?;
        }
        loop {
            let controls = self.control_path();
            let limit = crate::capture_settings::read_batch_size(
                controls.as_deref(),
                "capture_batch_ranges",
                crate::capture_settings::DEFAULT_CAPTURE_RANGES,
                crate::capture_settings::MAX_CAPTURE_RANGES,
            )?;
            let megapixels = crate::capture_settings::read_batch_size(
                controls.as_deref(), "capture_batch_megapixels",
                crate::capture_settings::DEFAULT_CAPTURE_BATCH_MEGAPIXELS,
                crate::capture_settings::MAX_CAPTURE_BATCH_MEGAPIXELS,
            )?;
            let megapixels = crate::capture_settings::capture_batch_megapixels(&serde_json::json!(megapixels))?;
            let jobs = self.next_capture_jobs(&pending, limit, megapixels as u64 * 1_000_000)?;
            if jobs.is_empty() {
                break;
            }
            let batch_size = if self.comparison.args.serial_captures {
                1
            } else {
                jobs.len()
            };
            for batch in jobs.chunks(batch_size) {
                self.comparison.telemetry.progress(|state| {
                    for &id in self.states.keys() {
                        let ranges: Vec<_> = batch.iter().filter(|(lane, _, _)| *lane == id)
                            .map(|(_, candidate, _)| candidate).collect();
                        if let Some(first) = ranges.first() {
                            state.lane(id).current_sheet = Some(first.sheet.clone());
                            state.lane(id).current_range = Some(format!("capture {} ranges · {}", ranges.len(), first.cell));
                        }
                    }
                })?;
                let mut core_ranges = BTreeMap::new();
                for (_, candidate, _) in batch {
                    if let Some(range) = self.content_bounds.core_range(candidate)? {
                        core_ranges.insert(candidate.clone(), range);
                    }
                }
                let geometry = self
                    .comparison
                    .excel
                    .as_mut()
                    .context("Excel host missing")?
                    .capture_ranges(batch, &core_ranges, megapixels, &self.comparison.telemetry)?;
                for ((id, candidate, path), geometry) in batch.iter().zip(geometry) {
                    self.states.get_mut(id).unwrap().captures.insert(
                        candidate.clone(),
                        Evidence {
                            path: if serde_json::from_value::<Geometry>(geometry.clone())?.validate()?.empty() {
                                None
                            } else {
                                let (width, height) = image::image_dimensions(path)?;
                                ensure!(width <= capture_layout::MAX_EDGE && height <= capture_layout::MAX_EDGE
                                    && u64::from(width) * u64::from(height) <= capture_layout::MAX_PIXELS,
                                    "Export exceeds the measured image budget; no equality verdict was produced");
                                Some(path.clone())
                            },
                            geometry,
                        },
                    );
                    pending.get_mut(id).unwrap().pop_front();
                    *self
                        .comparison
                        .report
                        .capture_counts
                        .entry(id.key().into())
                        .or_default() += 1;
                }
                self.comparison.telemetry.update(|state| {
                    state.capture_progress_sequence += batch.len() as u64;
                    state.capture_success_sequence += batch.iter()
                        .filter(|(id, candidate, _)| self.states[id].captures[candidate].path.is_some())
                        .count() as u64;
                    for (id, _, _) in batch {
                        state.lane(*id).captures_done += 1;
                    }
                    for (id, candidate, _) in batch {
                        let evidence = &self.states[id].captures[candidate];
                        if let Some(path) = &evidence.path {
                            state.lane(*id).record_capture(&candidate.sheet, &candidate.cell, path, &evidence.geometry);
                        }
                    }
                })?;
            }
        }
        for &id in self.states.keys() {
            self.comparison
                .telemetry
                .update(|state| state.step(id, capture_phase(id), StepStatus::Done))?;
        }
        *self
            .comparison
            .report
            .timings_ms
            .entry("capture_selection_and_transport".into())
            .or_default() += started.elapsed().as_millis() as u64;
        Ok(())
    }

    /// Resolve the owning Observatory without coupling standalone comparisons to a global run.
    fn control_path(&self) -> Option<PathBuf> {
        self.comparison
            .args
            .observatory_group_dir
            .as_deref()
            .and_then(Path::parent)
            .and_then(Path::parent)
            .map(|root| root.join("control.json"))
    }

    /// Bound each lane's package independently from the unchanged per-image allowance.
    fn next_capture_jobs(
        &self,
        pending: &BTreeMap<LaneId, VecDeque<Candidate>>,
        limit: usize,
        pixel_budget: u64,
    ) -> Result<Vec<(LaneId, Candidate, PathBuf)>> {
        let mut jobs = Vec::new();
        for (&id, queue) in pending {
            let Some(first) = queue.front() else {
                continue;
            };
            let mut pixels = 0;
            let mut count = 0;
            for candidate in queue.iter().take(limit) {
                if candidate.sheet != first.sheet {
                    break;
                }
                let geometry = self.states[&id]
                    .geometries
                    .get(candidate)
                    .context("Capture package has no measured geometry")?;
                let next_pixels = geometry.estimated_pixels();
                if count > 0 && pixels + next_pixels > pixel_budget {
                    break;
                }
                pixels += next_pixels;
                count += 1;
                let name = format!(
                    "{:x}",
                    Sha256::digest(format!("{}\0{}", candidate.sheet, candidate.cell).as_bytes())
                );
                let path = self
                    .comparison
                    .args
                    .output
                    .join(format!("evidence-{}/{name}.png", id.key()));
                jobs.push((id, candidate.clone(), path));
            }
        }
        Ok(jobs)
    }

    /// Preserve selected coverage, measure its visible partition, and record non-rendering leaves.
    fn prepare_capture_partition(&mut self) -> Result<()> {
        let inputs = self.content_bounds.selection_inputs(&self.requested_candidates);
        if let Err(error) = super::region_plan::publish_inputs(&self.comparison.args.output, &inputs) {
            tracing::warn!(%error, "Cannot publish optional capture selection inputs");
        }
        let (selected, coverage) = self.content_bounds.select(&self.requested_candidates)?;
        let parents = capture_layout::coalesce(&selected)?;
        if let Err(error) = super::region_plan::publish(&self.comparison.args.output, &parents, "before_geometry_partition") {
            tracing::warn!(%error, "Cannot publish optional capture inspection index");
        }
        let controls = self.control_path();
        let plan = capture_layout::plan_batched(
            &selected,
            || {
                crate::capture_settings::read_batch_size(
                    controls.as_deref(),
                    "geometry_batch_ranges",
                    crate::capture_settings::DEFAULT_GEOMETRY_RANGES,
                    crate::capture_settings::MAX_GEOMETRY_RANGES,
                )
            },
            |batch| self.measure_candidates(batch),
        )?;
        self.comparison.candidates = plan.keys().cloned().collect();
        if let Err(error) = super::region_plan::publish(&self.comparison.args.output, &self.comparison.candidates, "measured_capture_regions") {
            tracing::warn!(%error, "Cannot publish optional capture inspection index");
        }
        let mut coverage = coverage;
        super::content_bounds::record_partition(&mut coverage, &self.comparison.candidates);
        self.comparison.report.content_coverage = coverage;
        for (candidate, states) in &plan {
            for (&id, &geometry) in states {
                if geometry.empty() {
                    self.states.get_mut(&id).unwrap().captures.insert(
                        candidate.clone(),
                        Evidence {
                            path: None,
                            geometry: serde_json::to_value(geometry)?,
                        },
                    );
                }
            }
        }
        self.comparison.telemetry.update(|state| {
            for (&id, workbook) in &self.states {
                state.lane(id).capture_selection_complete = true;
                state.lane(id).skipped_zero_area_regions = self
                    .comparison
                    .candidates
                    .iter()
                    .filter(|candidate| {
                        workbook
                            .captures
                            .get(*candidate)
                            .is_some_and(|e| e.path.is_none())
                    })
                    .count();
                state.lane(id).captures_done = self
                    .comparison
                    .candidates
                    .iter()
                    .filter(|candidate| workbook.captures.contains_key(*candidate))
                    .count();
            }
        })?;
        self.publish_candidate_count()?;
        Ok(())
    }

    /// Cache measured geometry per immutable workbook state, batching only missing ranges.
    fn measure_candidates(
        &mut self,
        candidates: &[Candidate],
    ) -> Result<Vec<BTreeMap<LaneId, Geometry>>> {
        let mut jobs = Vec::new();
        for (&id, state) in &self.states {
            let missing: Vec<_> = candidates
                .iter()
                .filter(|candidate| !state.geometries.contains_key(*candidate))
                .cloned()
                .collect();
            if !missing.is_empty() {
                jobs.push((id, missing));
            }
        }
        if !jobs.is_empty() {
            self.comparison.telemetry.progress(|state| {
                for (id, ranges) in &jobs {
                    state.lane(*id).current_sheet = Some(ranges[0].sheet.clone());
                    state.lane(*id).current_range =
                        Some(format!("measure {} ranges", ranges.len()));
                }
            })?;
            let measured = self
                .comparison
                .excel
                .as_mut()
                .context("Excel host missing")?
                .measure_ranges(&jobs, &self.comparison.telemetry)?;
            for ((id, ranges), geometries) in jobs.into_iter().zip(measured) {
                let cache = &mut self.states.get_mut(&id).unwrap().geometries;
                for (candidate, geometry) in ranges.into_iter().zip(geometries) {
                    cache.insert(candidate, geometry);
                }
            }
        }
        candidates
            .iter()
            .map(|candidate| {
                self.states
                    .iter()
                    .map(|(&id, state)| {
                        Ok((
                            id,
                            *state
                                .geometries
                                .get(candidate)
                                .context("Missing measured capture geometry")?,
                        ))
                    })
                    .collect()
            })
            .collect()
    }

    fn pairs(&self) -> Vec<(&'static str, LaneId, LaneId)> {
        use LaneId::*;
        [
            ("direct Default", O, SD),
            ("direct Check Performance", O, CP),
            ("Default rebuilt versus Original before rebuild", O, SDR),
            (
                "Check Performance rebuilt versus Original before rebuild",
                O,
                CPR,
            ),
            ("Default own rebuild", SD, SDR),
            ("Check Performance own rebuild", CP, CPR),
            ("Original own rebuild", O, OR),
            ("both rebuilt Default", OR, SDR),
            ("both rebuilt Check Performance", OR, CPR),
        ]
        .into_iter()
        .filter(|(_, a, b)| self.states.contains_key(a) && self.states.contains_key(b))
        .collect()
    }

    fn publish_available_comparisons(&mut self, phase: &str) -> Result<()> {
        let started = Instant::now();
        let mut comparisons = Vec::new();
        for (label, left, right) in self.pairs() {
            self.comparison.telemetry.update(|state| {
                state.step(left, Phase::Compare, StepStatus::Running);
                state.step(right, Phase::Compare, StepStatus::Running);
            })?;
            let mut findings = Vec::new();
            for candidate in &self.comparison.candidates {
                let a = self.states[&left]
                    .captures
                    .get(candidate)
                    .context("Missing left evidence")?;
                let b = self.states[&right]
                    .captures
                    .get(candidate)
                    .context("Missing right evidence")?;
                let verdict =
                    a.compare_content(b, &mut self.comparison.image_comparisons)?;
                self.comparison.telemetry.progress(|state| {
                    state.capture_progress_sequence += 1;
                })?;
                findings.push(VisualFinding {
                    sheet: candidate.sheet.clone(),
                    cell: candidate.cell.clone(),
                    pixels_differ: verdict.pixels_differ,
                    blank_margin_ignored: verdict.blank_margin_ignored,
                    capture_extent_ignored: verdict.capture_extent_ignored,
                    empty_geometry_ignored: verdict.empty_geometry_ignored,
                    pixels_compared: a.path.is_some() && b.path.is_some(),
                    rendering_differs: a.path.is_some() != b.path.is_some()
                        && !verdict.empty_geometry_ignored,
                    left_rendering: a.rendering(),
                    right_rendering: b.rendering(),
                    left_geometry: a.geometry.clone(),
                    right_geometry: b.geometry.clone(),
                    geometry_differs: verdict.geometry_differs,
                    left_png: a.path.clone(),
                    right_png: b.path.clone(),
                });
            }
            comparisons.push(VisualComparison {
                label: label.into(),
                left,
                right,
                selected_region_count: findings.len(),
                findings,
                charts: charts::compare(
                    &self.states[&left].charts,
                    &self.states[&right].charts,
                    &mut self.comparison.image_comparisons,
                )?,
            });
            self.comparison.telemetry.update(|state| {
                state.step(left, Phase::Compare, StepStatus::Done);
                state.step(right, Phase::Compare, StepStatus::Done);
            })?;
        }
        *self
            .comparison
            .report
            .timings_ms
            .entry("image_comparisons".into())
            .or_default() += started.elapsed().as_millis() as u64;
        // Preserve the frozen direct SD comparison with its own region selection.
        // Post-rebuild candidates can grow or repartition after that state is gone.
        for pair in comparisons {
            self.comparison
                .report
                .comparisons
                .retain(|old| !(old.left == pair.left && old.right == pair.right));
            self.comparison.report.comparisons.push(pair);
        }
        self.comparison.report.phases.push(phase.into());
        fs::write(
            self.comparison.args.output.join("partial-report.json"),
            serde_json::to_vec(&self.comparison.report)?,
        )?;
        Ok(())
    }

    fn project_legacy_findings(&mut self) -> Result<()> {
        // Every legacy image comparison needs the pre-rebuild Original. The
        // paired workflow transfers it to OR, so its save-change coordinates
        // have no legacy images to project onto. XML transition evidence and
        // rebuilt-pair findings have already been recorded independently.
        if !self.states.contains_key(&LaneId::O) {
            return Ok(());
        }
        self.comparison.original_save_changes =
            self.project_changes(&self.comparison.original_save_changes)?;
        self.comparison.performance.save_changes =
            self.project_changes(&self.comparison.performance.save_changes)?;
        self.comparison.performance.optimization_changes =
            self.project_changes(&self.comparison.performance.optimization_changes)?;
        if [LaneId::O, LaneId::SD, LaneId::SDR, LaneId::OR]
            .iter()
            .all(|id| self.states.contains_key(id))
        {
            self.comparison.captures.original_before = self.states[&LaneId::O].captures.clone();
            self.comparison.captures.shrink_before = self.states[&LaneId::SD].captures.clone();
            self.comparison.captures.shrink_after = self.states[&LaneId::SDR].captures.clone();
            self.comparison.captures.original_after = self.states[&LaneId::OR].captures.clone();
            self.comparison.compare_captured_evidence()?;
        }
        if [LaneId::O, LaneId::CP, LaneId::CPR, LaneId::OR]
            .iter()
            .all(|id| self.states.contains_key(id))
        {
            self.comparison.captures.original_before = self.states[&LaneId::O].captures.clone();
            self.comparison.captures.original_after = self.states[&LaneId::OR].captures.clone();
            self.comparison.performance.before = self.states[&LaneId::CP].captures.clone();
            self.comparison.performance.after = self.states[&LaneId::CPR].captures.clone();
            self.comparison.compare_performance_evidence()?;
        }
        Ok(())
    }

    /// Attribution uses overlap with the final partition, not equality with old grid addresses.
    fn project_changes(&self, changes: &BTreeSet<Candidate>) -> Result<BTreeSet<Candidate>> {
        use super::content_bounds::Rectangle;
        let selected = self.content_bounds.select(changes)?.0;
        let rectangles = selected
            .iter()
            .map(|c| Ok((&c.sheet, Rectangle::parse(&c.cell)?)))
            .collect::<Result<Vec<_>>>()?;
        let mut result = BTreeSet::new();
        for candidate in &self.comparison.candidates {
            let a = Rectangle::parse(&candidate.cell)?;
            if rectangles.iter().any(|(sheet, b)| {
                **sheet == candidate.sheet
                    && a.top <= b.bottom
                    && b.top <= a.bottom
                    && a.left <= b.right
                    && b.left <= a.right
            }) {
                result.insert(candidate.clone());
            }
        }
        Ok(result)
    }

    fn close_states(&mut self) -> Result<()> {
        for id in self.states.keys().copied().rev().collect::<Vec<_>>() {
            self.comparison.retain_performance_measurements(id);
            self.comparison.close_workbook(id)?;
        }
        self.comparison.telemetry.update(|state| {
            for (source, target) in [(LaneId::O, LaneId::OR), (LaneId::SD, LaneId::SDR), (LaneId::CP, LaneId::CPR)] {
                if state.lane(target).lifecycle == Lifecycle::Closed {
                    let closed_at = state.lane(target).closed_at;
                    let lane = state.lane(source);
                    lane.lifecycle = Lifecycle::Closed;
                    lane.process_alive = Some(false);
                    lane.closed_at = closed_at;
                }
            }
        })?;
        self.comparison.excel.take();
        self.comparison.telemetry.update(|state| {
            for lane in &mut state.lanes {
                for status in lane.steps.values_mut() {
                    if *status == StepStatus::Pending {
                        *status = StepStatus::Skipped;
                    }
                }
            }
        })?;
        Ok(())
    }
}

/// Match exact transition evidence without retaining millions of duplicated strings.
fn change_key(change: &super::xml_changes::XmlChange) -> Result<[u8; 32]> {
    Ok(Sha256::digest(serde_json::to_vec(&Snapshot::change_key(change))?).into())
}

/// Rebuilt copies never count as pre-rebuild capture work.
fn capture_phase(id: LaneId) -> Phase {
    if matches!(id, LaneId::O | LaneId::SD | LaneId::CP) {
        Phase::CaptureBefore
    } else {
        Phase::CaptureAfter
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn input_identity_does_not_build_pre_rebuild_capture_candidates() -> Result<()> {
        let directory = crate::regression::artifact_cache::unique_path(
            &std::env::temp_dir(), "input-identity-only",
        )?;
        fs::create_dir(&directory)?;
        let original = directory.join("original.xlsx");
        let default = directory.join("default.xlsx");
        let mut archive = zip::ZipWriter::new(fs::File::create(&original)?);
        archive.start_file("xl/workbook.xml", zip::write::FileOptions::default())?;
        archive.write_all(br#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheets/></workbook>"#)?;
        archive.finish()?;
        fs::copy(&original, &default)?;
        let file = fs::OpenOptions::new().read(true).write(true).open(&default)?;
        let mut archive = zip::ZipWriter::new_append(file)?;
        archive.set_comment("Different container, identical XML");
        archive.finish()?;
        let args = super::super::Args {
            original,
            default,
            output: directory.join("output"),
            host_script: None,
            observatory_group_dir: None,
            workbook_label: None,
            operation_timeout_seconds: 120,
            skip_check_performance: true,
            check_performance: false,
            serial_captures: false,
            chart_capture_mode: Default::default(),
            prepare_artifacts_only: false,
        };
        let mut comparison = Comparison::prepare(&args)?;
        assert!(!comparison.report.input_identity.identical());
        comparison.record_input_identity()?;
        assert_eq!(comparison.snapshots.statistics().reads, 0);
        assert!(comparison.candidates.is_empty());
        assert!(comparison.excel.is_none());
        drop(comparison);
        fs::remove_dir_all(directory)?;
        Ok(())
    }

    #[test]
    fn absent_pre_rebuild_original_skips_legacy_projection() -> Result<()> {
        let directory = std::env::temp_dir().join(format!("legacy-projection-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&directory)?;
        let input = directory.join("input.xlsx");
        let mut archive = zip::ZipWriter::new(fs::File::create(&input)?);
        archive.start_file("xl/workbook.xml", zip::write::FileOptions::default())?;
        archive.write_all(br#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheets/></workbook>"#)?;
        archive.finish()?;
        let args = super::super::Args {
            original: input.clone(),
            default: input,
            output: directory.join("output"),
            host_script: None,
            observatory_group_dir: None,
            workbook_label: None,
            operation_timeout_seconds: 120,
            skip_check_performance: true,
            check_performance: false,
            serial_captures: false,
            chart_capture_mode: Default::default(),
            prepare_artifacts_only: false,
        };
        let mut comparison = Comparison::prepare(&args)?;
        let saved_change = Candidate { sheet: "Data".into(), cell: "A1:A1".into() };
        comparison.original_save_changes.insert(saved_change.clone());
        let mut workflow = Workflow {
            comparison: &mut comparison,
            states: BTreeMap::new(),
            inspected: BTreeSet::new(),
            requested_candidates: BTreeSet::new(),
            content_bounds: Default::default(),
            original_save_keys: BTreeSet::new(),
        };
        workflow.project_legacy_findings()?;
        // Projection against empty bounds would discard the coordinate. With
        // no pre-rebuild Original, that unused projection must not run at all.
        assert_eq!(workflow.comparison.original_save_changes, BTreeSet::from([saved_change]));
        assert!(workflow.comparison.excel.is_none());
        drop(workflow);
        drop(comparison);
        fs::remove_dir_all(directory)?;
        Ok(())
    }
}

//! Persist scientific outcomes separately from compact display telemetry.
use super::telemetry::{Lifecycle, StepStatus};
use super::{Comparison, Report};
use crate::native_process::process_alive;
use anyhow::Result;
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs};

fn failure_category(error: &anyhow::Error) -> (&'static str, bool) {
    if super::host::profile_pool_exhausted(error) {
        ("webview_profile_pool_exhausted", true)
    } else if format!("{error:#}").contains("Targeted Excel blocked [office_privacy_setup_required]") {
        ("office_privacy_setup_required", true)
    } else if format!("{error:#}").contains("Targeted Excel blocked [office_signin_setup_required]") {
        ("office_signin_setup_required", true)
    } else if super::capture_layout::full_grid_budget_exceeded(error) {
        ("unbounded_capture_plan", false)
    } else {
        ("comparison_failed", false)
    }
}

#[cfg(test)]
mod failure_category_tests {
    use super::failure_category;

    #[test]
    fn office_signin_setup_stops_the_shared_queue() {
        let error = anyhow::anyhow!(
            "Targeted Excel blocked [office_signin_setup_required] during opening; no prompt was accepted"
        )
        .context("Excel host failed");
        assert_eq!(failure_category(&error), ("office_signin_setup_required", true));
        assert_eq!(
            failure_category(&anyhow::anyhow!("Workbook text mentions Sign in to set up Office")),
            ("comparison_failed", false)
        );
    }

    #[test]
    fn office_privacy_setup_stops_the_shared_queue() {
        let error = anyhow::anyhow!(
            "Targeted Excel blocked [office_privacy_setup_required] during opening; no prompt was accepted"
        )
        .context("Excel host failed");
        assert_eq!(failure_category(&error), ("office_privacy_setup_required", true));
    }

    #[test]
    fn unrelated_workbook_errors_do_not_become_privacy_setup_failures() {
        for message in [
            "Excel command open_batch did not reply within 180 seconds",
            "Targeted Excel blocked [repair_required] during opening",
            "Workbook text mentions Microsoft respects your privacy",
        ] {
            assert_eq!(failure_category(&anyhow::anyhow!("{message}")), ("comparison_failed", false));
        }
    }
}

impl Comparison<'_> {
    /// Persist the scientific result separately from compact display telemetry.
    pub(super) fn complete(&mut self) -> Result<()> {
        if let Some(view) = &self.report.observation_view {
            view.verify_working_copy_declarations(&self.paths)?;
        }
        self.record_workbook_sizes()?;
        self.report.status = "completed_with_limitations".into();
        self.report.image_comparison_statistics = self.image_comparisons.statistics();
        self.report.xml_snapshot_statistics = self.snapshots.statistics();
        self.write_completion()
    }

    /// Retain file sizes before the archive worker removes disposable Excel states.
    fn record_workbook_sizes(&mut self) -> Result<()> {
        for (label, path) in [
            ("input_original", &self.args.original),
            ("input_default", &self.args.default),
        ] {
            self.report
                .workbook_bytes
                .insert(label.into(), fs::metadata(path)?.len());
        }
        for entry in fs::read_dir(&self.args.output)? {
            let entry = entry?;
            let path = entry.path();
            if path
                .extension()
                .is_some_and(|extension| extension == "xlsx")
                && entry.file_type()?.is_file()
            {
                self.report.workbook_bytes.insert(
                    entry.file_name().to_string_lossy().into_owned(),
                    entry.metadata()?.len(),
                );
            }
        }
        Ok(())
    }

    /// Retain explicit limitations and report only comparisons actually performed.
    fn write_completion(&self) -> Result<()> {
        fs::write(
            self.args.output.join("report.json"),
            serde_json::to_vec(&self.report)?,
        )?;
        self.telemetry.update(|state| {
            state.status = self.report.status.clone();
            state.finished_at = Some(chrono::Utc::now().timestamp_millis());
            state.report = self.report.telemetry_summary();
        })
    }

    /// Kill the owned host job on failure and preserve partial evidence honestly.
    pub(super) fn record_failure(&mut self, error: &anyhow::Error) -> Result<()> {
        if let Some(host) = &self.excel {
            fs::write(
                self.args.output.join("operations.json"),
                serde_json::to_vec_pretty(&host.operation_measurements)?,
            )?;
        }
        self.release_excel_and_wait_for_exit()?;
        self.report.status = "failed".into();
        self.report.check_performance = match self.report.check_performance {
            "pending" => "not_run",
            "running" => "failed_unconfirmed",
            outcome => outcome,
        };
        self.report.candidate_count = self.candidates.len();
        fs::write(
            self.args.output.join("partial-report.json"),
            serde_json::to_vec(&self.report)?,
        )?;
        let message = format!("{error:#}");
        let (failure_kind, stop_queue) = failure_category(error);
        fs::write(
            self.args.output.join("failure.json"),
            serde_json::to_vec_pretty(&json!({
                "status":"failed", "error":message, "stop_queue":stop_queue,
                "kind":failure_kind,
            }))?,
        )?;
        self.publish_failed_state(message)
    }

    /// Reconcile failed steps with the latest verified process observations.
    fn publish_failed_state(&self, message: String) -> Result<()> {
        self.telemetry.update(|state| {
            let mut unconfirmed = false;
            for lane in &mut state.lanes {
                if lane.xml_started_at.is_some() && lane.xml_finished_at.is_none() {
                    lane.xml_finished_at = Some(chrono::Utc::now().timestamp_millis());
                }
                for step in lane.steps.values_mut() {
                    if *step == StepStatus::Running {
                        *step = StepStatus::Failed;
                    }
                }
                if let (Some(pid), Some(started)) = (lane.pid, lane.process_started_at) {
                    lane.process_alive = process_alive(i64::from(pid), started);
                    if lane.process_alive == Some(false) {
                        lane.lifecycle = Lifecycle::Closed;
                        lane.closed_at
                            .get_or_insert(chrono::Utc::now().timestamp_millis());
                    } else {
                        unconfirmed = true;
                        lane.lifecycle = Lifecycle::Failed;
                    }
                } else if !matches!(lane.lifecycle, Lifecycle::Unavailable | Lifecycle::Skipped) {
                    lane.lifecycle = Lifecycle::NotStarted;
                }
            }
            state.status = if unconfirmed {
                "cleanup_unconfirmed"
            } else {
                "failed"
            }
            .into();
            state.finished_at = (!unconfirmed).then(|| chrono::Utc::now().timestamp_millis());
            state.error = Some(message);
            state.report = self.report.telemetry_summary();
        })
    }
}

impl Report {
    /// Project the saved findings into the existing Observatory summary schema.
    pub(super) fn telemetry_summary(&self) -> Value {
        use super::telemetry::LaneId;
        let count = |left, right| {
            self.comparisons
                .iter()
                .find_map(|pair| pair.region_differences(left, right))
        };
        json!({
            "status": self.status,
            "input_identity":self.input_identity,
            "state_decisions":self.state_decisions,
            "chart_capture_mode":self.chart_capture_mode,
            "check_performance": self.check_performance,
            "check_performance_cache": self.check_performance_cache,
            "check_performance_differences": count(LaneId::OR, LaneId::CPR),
            "limitations": self.limitations,
            "cf_excluded_decisions": self.conditional_formatting.iter().flat_map(|check| &check.decisions).filter(|decision| decision.outcome == "excluded").count(),
            "cf_partial_decisions": self.conditional_formatting.iter().flat_map(|check| &check.decisions).filter(|decision| decision.outcome == "partial").count(),
            "cf_capture_decisions": self.conditional_formatting.iter().flat_map(|check| &check.decisions).filter(|decision| decision.outcome == "capture").count(),
            "chart_comparisons": self.comparisons.iter().flat_map(|pair| &pair.charts).filter(|chart| chart.pixels_compared).count(),
            "chart_dependency_exclusions": self.comparisons.iter().flat_map(|pair| &pair.charts).filter(|chart| chart.dependencies_unchanged).count(),
            "chart_differences": self.comparisons.iter().flat_map(|pair| &pair.charts)
                .filter(|chart| chart.presence_differs || chart.pixels_differ || chart.geometry_differs).count(),
            "before_differences": count(LaneId::O, LaneId::SD).or_else(|| self.input_identity.identical().then_some(0)),
            "after_differences": count(LaneId::OR, LaneId::SDR),
            "original_recalc_drift": count(LaneId::O, LaneId::OR),
            "xml_audits": self.transitions.iter().filter_map(|transition| {
                transition.timings_ms.as_ref().map(|timings| json!({
                    "label":transition.label,
                    "change_count":transition.change_count,
                    "timings_ms":timings,
                }))
            }).collect::<Vec<_>>(),
        })
    }
}

#[cfg(test)]
mod audit_timing_tests {
    use super::*;
    use crate::regression::targeted_comparison::xml_changes::{AuditTimings, Transition};

    #[test]
    fn audit_summary_exposes_measured_durations_without_paths_or_invented_history() {
        let mut report = new_report();
        report.transitions.push(Transition {
            label: "saved original".into(),
            before_file: "private-before.xlsx".into(),
            after_file: "private-after.xlsx".into(),
            changes_file: "private-audit.jsonl.gz".into(),
            change_count: 12,
            skipped_outside_content_cell_changes: BTreeMap::new(),
            timings_ms: None,
        });
        assert_eq!(report.telemetry_summary()["xml_audits"], json!([]));
        report.transitions[0].timings_ms = Some(AuditTimings {
            read_snapshots: 10,
            differences: Some(20),
            attribution: Some(30),
            write_evidence: Some(40),
            stream_changes: None,
            total: 110,
        });
        let summary = report.telemetry_summary();
        assert_eq!(summary["xml_audits"][0]["change_count"], 12);
        assert_eq!(summary["xml_audits"][0]["timings_ms"]["write_evidence"], 40);
        assert_eq!(summary["xml_audits"][0]["timings_ms"]["total"], 110);
        assert!(!summary.to_string().contains("private-"));
    }
}

/// Scientific coverage limits apply independently of the display or process health.
pub(super) fn new_report() -> Report {
    Report {
        workbook_inventory: Value::Null,
        native_worksheet_inventories: BTreeMap::new(),
        capture_preparation: BTreeMap::new(),
        full_grid_geometry_checks: Vec::new(),
        capture_partition_recoveries: Vec::new(),
        workbook_bytes: BTreeMap::new(),
        capture_policy: super::CAPTURE_POLICY,
        execution_strategy: super::EXECUTION_STRATEGY,
        capture_partition: "visible-geometry-v2",
        chart_capture_mode: Default::default(),
        input_identity: Default::default(),
        observation_view: None,
        observation_scope_exclusions: Default::default(),
        state_decisions: BTreeMap::new(),
        rebuild_checks: BTreeMap::new(),
        timings_ms: BTreeMap::new(),
        image_comparison_statistics: Default::default(),
        xml_snapshot_statistics: Default::default(),
        status: "running".into(),
        check_performance: "not_requested",
        check_performance_cache: Value::Null,
        control_artifacts_cache: Value::Null,
        check_performance_evidence: None,
        transitions: Vec::new(),
        height_checks: Vec::new(),
        column_override_checks: Vec::new(),
        shared_string_append_checks: Vec::new(),
        conditional_formatting: Vec::new(),
        chart_dependencies: Vec::new(),
        native_drawing_bounds: Vec::new(),
        native_blank_tail_bounds: Vec::new(),
        comparisons: Vec::new(),
        formula_diagnostics: Value::Null,
        background_extent_diagnostics: Value::Null,
        candidate_count: 0,
        content_coverage: Vec::new(),
        findings: Vec::new(),
        phases: Vec::new(),
        excel_pids: BTreeMap::new(),
        capture_counts: BTreeMap::new(),
        limitations: vec![
            "Closed mixed static-frame capture bounds each supported JPEG picture or clipped rectangle/up-arrow by the padded union of its stored XML transform and native Excel geometry. Anchor-driven movement or resizing does not imply equality: both extents must fit the measured capture area. A collapsed clipped shape retains its padded source/native envelope; empty native pictures remain rejected. Complete object identity, kind, rotation, finite coordinates, positive XML extents and the closed no-overflow/effect metadata family remain mandatory. This is a capture-coverage rule, not a visual-equivalence verdict; unknown objects and insufficient bounds retain fallback.".into(),
            concat!(
                "Closed passive cell hyperlinks may coexist with the legacy-note object family only ",
                "when HTTP(S) relationship IDs resolve to unique, finite populated cell references. ",
                "Known display, tooltip, local-location and revision-UID metadata remain in the workbook. ",
                "This qualifies object inventory only: ordinary cell, formatting, layout and metadata ",
                "checks, native note identity/visibility and padded capture containment remain required. ",
                "Unknown relationships, attributes, schemes and unpopulated references retain fallback. ",
                "Hyperlink activation and tooltip interaction are outside worksheet grid captures; ",
                "qualification is not image equality or a causal verdict."
            ).into(),
            "Policy v83 bounds a closed, non-loading embedded Document content preview only after exact worksheet/VML/DrawingML correspondence, a recognized effect-free VML picture template, complete native object identity and geometry, and padded capture-area containment. Opaque payload changes remain dependencies and still require capture. The absent autoPict attribute retains automatic sizing rather than false; each saved state still requires exact native geometry and padded containment. Explicit automatic-preview flags, loading flags, additional non-printer relationships, mixed objects and unknown metadata retain conservative fallback. Multiple internal printerSettings relationships are retained; this grid-only classification makes no printing-equivalence claim and still requires the native object census and measured padded frame. Closed column-break records inside unapplied stored print views remain in the metadata digest and do not expand the active-grid background envelope. Active-view breaks, unknown markup and invalid scoped records retain their existing handling. This bounds worksheet-screen rendering; embedded activation and printing remain outside the claim.".into(),
            "Policy v70 can bound the display footprint of an unchanged, supported color-scale-only block to the union of serialized values/formulas plus a one-cell margin. Aggregate input checks still use the full application range. Merged cells, array/data-table formulas, rich cell metadata, external-data packages, unfamiliar attributes, changed rule catalogues and unsupported contexts retain conservative captures. Other formatting and layout obligations are independent. color_scale_display_extent records capture planning, not pixel equality or a causal verdict.".into(),
            "Policy v65 qualifies a closed customProperties/customPr worksheet metadata subtree only for finite background-band bounds. It requires the standard worksheet and relationship namespaces, empty customPr leaves with unique nonempty names and relationship IDs, and no unknown attributes, children or text. The original XML, layout fingerprints, package dependencies and rebuild blockers remain significant; no property is removed from capture copies. custom_properties_background_qualified is a planning qualification, not pixel equality or a causal verdict. Unfamiliar shapes retain the conservative background extent.".into(),
            "Policy v52 keeps only the first saved workbook window visible in private capture copies. Secondary window records and their worksheet views are retained but hidden to prevent competing taskpanes for one resident client. This normalizes capture UI, not source workbook data; window arrangement and opening alternate windows are outside the pixel-comparison claim. Unknown or differing worksheet content, formatting and layout obligations are not excluded by this rule.".into(),
            "Policy v51 omits defaultColWidth from a supported singleton worksheet-default fingerprint only when resolved, nonoverlapping column records give every one of Excel's 16,384 columns an explicit finite nonnegative width. Recognized bestFit flags retain their serialized widths; actual column-width, cell-input, row-height and other metadata changes remain independent obligations. Gaps, missing widths and unknown width flags retain the default dependency. default_column_width_shadowed is a planning proof, not an image-equality or researcher-review verdict.".into(),
            "Policy v45 permits a full logical worksheet only when every compared state's measured visible rectangle fits a single bounded image. Oversized full-grid requests fail before partitioning. full_grid_geometry_checks retains the measurement and decision, including rejected plans. This is a conservative full-grid fallback, not an exemption from comparison; actual exported dimensions remain checked.".into(),
            "Policy v72 extends the closed stored-view printOptions catalogue with the boolean gridLines attribute. This qualifies only unapplied customSheetView metadata for existing background-band planning; active sheet views and print options remain independent, metadata bytes stay in their digest, and unknown attributes, values or nesting retain conservative bounds. Qualification is not a pixel-equality or causal verdict.".into(),
            "Policy v46 can exclude empty width-only column tails after the last solid-fill transition, only with a known unpainted default and no inherited row or column borders. Explicit cells, finite content/CF areas and painted transitions remain covered. width_only_column_tail_excluded records this planning rule; it is not a pixel-comparison result for the omitted tail.".into(),
            "Policy v44 extends the closed horizontal-frame family to the native-tested zero-height rectangular textbox template with explicit vertical clipping and no active outline. Its native kind, identity, EMU-equivalent width and left position, zero height and complete object census must match. A two-point padded frame remains captured; unknown effects, overflow, positive height or unrecognized templates retain the conservative fallback.".into(),
            "Policy v47 preserves full-image and geometry differences when an unequal captured extent contains ink not covered by the exact white-edge proof. Equal shared pixels alone no longer remove exterior evidence. Legacy capture_extent_ignored observations require separate extent review; no causal or human review status is inferred.".into(),
            "Policy v43 unlinks the internal legacy revisionHeaders relationship only in disposable capture copies, allowing Office.js to access formerly shared workbooks. Source inputs and all cell/revision payloads are preserved during staging. capture_preparation records the observed per-lane action. The comparison observes the subsequently saved and rebuilt exclusive copies, not legacy shared-mode operation.".into(),
            "Policy v74 removes ca=1 hints only from ordinary cached #NAME? cells containing the closed COD/CODPREM XLL call family in disposable manual-calculation copies. Formula text, cached values and calcChain remain present; explicit full rebuild and its completion checks remain mandatory. Inspection is bounded to 1 MiB per worksheet and 16 MiB per workbook; skipped parts retain their original hints. capture_preparation records actual cleared, inspected and budget-skipped counts per lane. This preparation is not a cache-equality or causal verdict.".into(),
            "Policy v75 extends the closed unapplied customSheetView catalogue with boolean hiddenColumns and hiddenRows flags. Their bytes remain in the stored metadata digest; active column/row visibility and sheet views remain independent layout obligations. Invalid values, wrong nesting, unknown attributes and unsupported namespaces retain the fallback. This qualification concerns capture planning, not image equality or researcher review.".into(),
            "Policy v76 may rename unused plain Print_Area/Print_Titles aliases only in disposable manual-calculation copies. Builtin names and every expression remain intact. Qualification requires closed local-reference/constant defined names, numeric constant cell formulas, no executable or opaque name bindings, bounded XML inspection, and recognized static media/printer parts. Document part-title inventories remain metadata; dynamic expressions and actual alias references reject the preparation. capture_preparation records status, reason, hashes, inspection counts and each rename. This is neither a producer modification nor an automatic visual waiver; native save/full rebuild and comparison remain required.".into(),
            "Policy v77 can capture an embedded chart through its complete parent group when Office.js cannot resolve the chart directly. The owned native chart must have a bounded, visible, unrotated ancestry ending in a root group; the live Office.js root name, type and measured geometry must match. The image covers the whole group, not just the individual chart. Each chart retains its ancestry, process ownership and measured image frame in group_capture evidence. Only process IDs and process birth times are excluded from geometry equality; ancestry and measured geometry remain significant. Unknown ancestry, mismatched live geometry and failed images remain failures. This is a capture method, not a rendering-difference waiver or a causal classification.".into(),
            "Policy v78 exports native chart sheets directly through the owned workbook's chart reference without activating the sheet or changing/restoring its window, zoom, page chart size or visibility. Reported geometry describes the native ChartArea and the retained image keeps its native pixel dimensions; this method does not impose the older fixed-window viewport. Chart-area geometry, visibility, page-size metadata and exact pixel differences remain comparison evidence. Unsupported or incomplete exports remain failures. Embedded and grouped chart capture rules are independent. This is a capture method, not a rendering-difference waiver.".into(),
            concat!(
                "Closed chart-only two-cell frames may qualify a finite background envelope only with ",
                "explicit solid bg1 chart-area paint, no outer stroke and empty outer effects. ",
                "Every admitted frame must match a complete native chart census and at most one ",
                "same-name, unrotated shape alias at common finite f32 coordinate precision. ",
                "Both raw measured surfaces must fit within a two-point padded capture area. ",
                "A zero-area surface adds no raster envelope; its geometry and non-rendering ",
                "observation remain significant in ordinary chart comparisons. ",
                "Chart exports, cell/style/layout checks and native height obligations remain ",
                "independent. Unknown attachments, effects, transforms or other objects retain fallback; ",
                "this is capture planning, not a pixel-equality or causal verdict."
            ).into(),
            "Policy v79 may clear the sole typed _MarkAsFinal property only in disposable manual-calculation copies of qualified plain workbooks. Package parts, content types, relationships, builtin literal print/filter names and all worksheet formula constructs must satisfy a closed dependency model; shared followers require a qualified master and a containing finite range. Passive HTTP(S) hyperlinks are distinct from external calculation links. Inspection is bounded to 2 GiB of worksheet XML and 64 MiB of metadata, with 8 MiB per metadata part. Unknown constructs leave the copy unchanged. capture_preparation records per-lane status, reason, inspection/formula counts, source/prepared hashes and the sole changed part, docProps/custom.xml. No password, signature or worksheet protection is removed. Native save/full rebuild and visual comparison remain mandatory; this preparation grants no cache-equality or visual waiver.".into(),
            "Policy v27 records a captured surface versus measured zero area as empty_geometry_ignored only when every retained pixel is opaque white or fully transparent. Raw image paths, measured geometries and rendering states remain retained. Missing images for positive-area surfaces remain errors; any visible pixel preserves the difference verdict.".into(),
            "Policy v24 extends the closed PDF-icon template to absolute inch lengths (72 points per inch) and inherited or explicitly disabled frame fills. Relative lengths, unknown fill values and unsupported effects retain conservative coverage. Native identity, geometry and padded containment checks remain mandatory.".into(),
            "Policy v23 may bound one embedded PDF icon through a closed VML picture template, matched local payload/preview/anchor identities, a hidden DrawingML compatibility representation and an exact complete native object inventory. Every saved/rebuilt state requires its own native geometry check and a two-point padded capture area retained through content clipping. native_drawing_bounds records qualification and rejection evidence. Other background and dependency checks remain applicable.".into(),
            "Gridlines are disabled consistently. Policy v10 compares only common pixels when measured capture/content origins match and content cores are contained. capture_extent_ignored records omitted right/bottom extent and retains both raw images and geometries. Changed overlapping pixels remain differences. Shifted origins, missing measurements and charts retain conservative verdicts. blank_margin_ignored records the stronger exact white-margin proof.".into(),
            "Row-height checks cover rows above and within the unpadded union of content envelopes, including potentially visible fill/border/conditional-formatting extents. Policy v12 excludes context rows below the union content boundary from both height dependencies and cell capture rectangles; upper and side context remain. Charts retain independent full-chart observations.".into(),
            "Strategy paired-inplace-rebuild-v1 compares rebuilt Original against rebuilt Default and optional rebuilt Check Performance. Each reuses its existing Excel process. Pre-rebuild captures are omitted for throughput; XML save/optimization/rebuild controls are retained. Volatility and exclusive causal attribution require follow-up.".into(),
            "Cell capture regions are intersected with the union of content-bearing cells and potentially visible fill/border/conditional-formatting extents in the compared rebuilt states, plus one row above and one column on either side. Opening/save XML controls retain separate provenance. Exterior regions outside that envelope are intentionally skipped, not visually confirmed identical; content_coverage records selection counts and bounds. Chart exports are independent of this policy.".into(),
            "Capture partition visible-geometry-v2 merges adjacent internal grid tiles without changing their union. It measures every live state and splits only for image budgets (30,000 pixels per edge, 32 million pixels total), estimating conservatively at two pixels per point plus a rounding margin. Actual exports are checked too. Zero-area ranges retain geometry and explicit non-rendering observations without images or pixel equality claims. Later states can repartition and backfill earlier retained workbooks.".into(),
            "CF decisions concern rule contributions within the recorded union of comparison extents. Literal cellIs exclusions require identical cell-XML fingerprints and visual context. Formula inputs remain captures; unknown or changed rules retain region captures. This is not a proof of whole-workbook visual equality.".into(),
            "Chart mode deterministic excludes only embedded charts with complete unchanged package, XML/cache, source-cell/style/layout/CF and live-geometry dependencies. Exclusions are not pixel comparisons. Unknown references, external or unsupported parts, ambiguous names and chart sheets retain full-chart exports. Mode conservative exports every chart. Other drawings and all worksheet geometry effects are not exhaustively discovered.".into(),
            "Charts with measured zero width or height retain geometry and an explicit zero-area-chart observation without a pixel verdict. A transition between visible and zero-area states is a rendering/geometry difference.".into(),
            "Disposable targeted copies are staged with calcMode=manual, fullCalcOnLoad=0, forceFullCalc=0 and calcOnSave=0 before Excel opens them. Cached formula values are retained until each resident workbook is explicitly rebuilt. Excel may still autonomously refresh content; observed save/rebuild transitions remain audited. Original inputs and prepared bundles are unchanged. This suppresses unintended open/save recalculation and changes the opening baseline relative to capture policy v4.".into(),
            "Opening/saving and the in-place SD rebuild are retained as separate XML controls. Exact content/context matches identify overlaps conservatively; absence of a match does not establish exclusive causality.".into(),
            "Worksheet cells are streamed into temporary fixed-size fingerprints without worksheet-byte or cell-count limits. Exterior empty-cell changes are counted before candidate allocation. Layout metadata and retained change evidence still require memory.".into(),
            "When unpainted_blank_row_tail_excluded is recorded, a fixed-height row may join the unpainted tail only with positive closed geometry, hidden gridlines in every recorded view, known unpainted row/default styles and exclusively self-closing r/s-only cells whose styles and inherited column backgrounds are unpainted. With no row-format override, independently supported solid column bands can continue through the tail; a blank cell clearing a painted column remains an explicit obligation. Data, formulas, rich/foreign cell metadata, painted borders/fills and unfamiliar row structure remain visible obligations. Native object coverage is required when drawings can depend on tail geometry. Heights inside the finite data/paint/object envelope still participate in captures and native checks. This is a grid-background planning rule, not row-header, scrollbar, printing or pixel-equality verification.".into(),
            "When content coverage marks background_tail_sampling, supported solid-fill and inherited border bands with known sheet-wide gridline settings are represented through their finite transitions and tail samples. Explicit cells and finite paint/geometry transitions remain within the envelope. When solid_empty_row_tail_excluded is true, wholly cell-free rows beyond the finite content/dependency extent may be represented by the finite background envelope. On default-visible worksheets, the font/auto-height case requires a non-font format matching the known full-width solid column background. Under zeroHeight, stored non-hidden row headers normally extend the relevant frontier. Wholly cell-free tail exceptions may be excluded only with hidden gridlines, complete matching solid paint and a known positive explicit or default height. Fixed-height empty tails qualify only when every recorded sheet view hides gridlines and their solid paint matches all columns or is inherited without a row-format override. When drawings exist, this geometry-dependent exclusion additionally requires a separately qualified complete native object census and measured padded bounds; XML anchors alone are insufficient. Heights must be finite and positive; hidden/outline state, unfamiliar attributes and every stored child remain ineligible. Only known 0.2/0.25 descent hints may differ in these flat, cell-free rows. This concerns worksheet-grid exports, not row headers, scrollbars or print layout. Unsupported worksheet or object features retain the existing fallback. Known row-format attributes use the schema default style index zero when s is omitted. Pixels beyond that envelope are not captured; this is not exhaustive whole-grid pixel coverage.".into(),
            "Bounded background sampling may include recognized list-validation extensions with direct in-workbook A1 sources and application areas outside every recorded active cell. Capture preserves those selections. Validation metadata remains in XML layout comparisons and full rebuilds.".into(),
            "Standard list validations with a literal #REF! source (optionally preceded by =) may also qualify for bounded background sampling, only when every recorded active cell lies outside their application areas. This does not qualify named, external or expression sources, active dropdowns, input prompts or unknown metadata. Capture application areas and XML/rebuild obligations remain independently recorded; this is a planning proof, not pixel equality.".into(),
            concat!(
                "When content coverage records finite_list_validation_capture_areas, strict prompt-free list metadata ",
                "has finite application rectangles but is not certified inactive. All recorded rectangles are unioned ",
                "across input states and requested as images even without another XML-change candidate. Recorded active ",
                "selections are preserved. Unknown rules, prompts, ambiguous selections and unbounded application areas ",
                "retain fallback; cell, layout, rebuild and object obligations remain independent. This is a capture ",
                "planning rule, not pixel equality or a researcher-review verdict."
            ).into(),
            "When content coverage marks inactive_stored_views, recognized customSheetViews metadata describes stored alternate views. It is excluded from active-view layout selection. Raw XML audit and rebuild blockers are retained. Active sheetView changes and unknown stored-view markup remain capture reasons. The current render does not validate applying alternate views.".into(),
            concat!(
                "When content coverage marks bounded_active_filter, a finite literal-list AutoFilter contributes its ",
                "complete application area to the capture envelope. A closed default value-sort subtree with ref-only ",
                "semantic attributes also contributes the union of its sort rectangle and every sort-key rectangle. ",
                "Unused prefixed namespace declarations are retained in the metadata identity; unknown semantic ",
                "attributes, custom/color/icon sorts and unbounded ranges retain fallback. Criteria and metadata ",
                "changes remain layout capture reasons. Hidden-row changes and downstream positions remain subject ",
                "to native height checks. This bounds capture scope and does not establish visual equivalence."
            ).into(),
        ],
    }
}

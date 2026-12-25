//! Bounded command transport. The host owns a kill-on-close job for Excel.
use super::telemetry::{LaneId, Lifecycle, Telemetry};
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};

#[path = "alias_inspection_limits.rs"]
mod alias_inspection_limits;
use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader, BufWriter, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

// Successful retained rebuild-and-save samples stayed below four seconds.
// Use this shorter budget only for continuously responsive Pending with external links.
const LINKED_PENDING_TIMEOUT_MS: u64 = 15_000;

// Rebuild's calculation budget starts inside the add-in, after dispatch and sync.
// Allow its terminal response to reach the host without racing that same budget.
const REBUILD_RESPONSE_GRACE: Duration = Duration::from_secs(15);

#[derive(Debug)]
pub(super) struct InvalidCapturePng(pub String);

impl std::fmt::Display for InvalidCapturePng {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "Invalid worksheet capture PNG: {}", self.0)
    }
}

impl std::error::Error for InvalidCapturePng {}

#[cfg(all(test, windows))]
#[path = "host_close_tests.rs"]
mod close_deadline_tests;

#[path = "profile_pool.rs"]
mod profile_pool;
use profile_pool::ProfileLease;

#[path = "marked_final_preparation.rs"]
mod marked_final_preparation;

#[path = "duplicate_sheet_id_preparation.rs"]
mod duplicate_sheet_id_preparation;

#[path = "invalid_pivot_selection_preparation.rs"]
mod invalid_pivot_selection_preparation;

#[path = "row_break_span_preparation.rs"]
mod row_break_span_preparation;

#[path = "startup_worksheet_selection.rs"]
mod startup_worksheet_selection;

pub(super) fn profile_pool_exhausted(error: &anyhow::Error) -> bool {
    error.is::<profile_pool::Exhausted>()
}

pub(super) struct ExcelHost {
    child: Child,
    input: BufWriter<ChildStdin>,
    responses: mpsc::Receiver<Result<Value>>,
    timeout: Duration,
    residents: BTreeMap<String, PathBuf>,
    profiles: BTreeMap<String, ProfileLease>,
    pub(super) operation_measurements: Vec<Value>,
}

pub(super) struct OpenedWorkbook {
    pub pid: u32,
    pub preparation: Value,
}

fn opened_workbook_result(response: &Value) -> Result<OpenedWorkbook> {
    let mut preparation = serde_json::Map::new();
    if let Some(value) =
        response["measurements"]["legacy_shared_revision_headers_unlinked"].as_bool()
    {
        preparation.insert(
            "legacy_shared_revision_headers_unlinked".into(),
            json!(value),
        );
    }
    let hints = &response["measurements"]["xll_error_hint_preparation"];
    if !hints.is_null() {
        ensure!(
            hints["version"] == 1
                && hints["policy"] == "known-xll-error-ca-v1"
                && [
                    "cleared_hints",
                    "inspected_worksheets",
                    "budget_skipped_worksheets",
                ]
                .iter()
                .all(|key| hints[*key].as_u64().is_some()),
            "Invalid XLL hint preparation evidence"
        );
        preparation.insert("xll_error_hint_preparation".into(), hints.clone());
    }
    let aliases = &response["measurements"]["unused_print_alias_preparation"];
    if !aliases.is_null() {
        validate_unused_print_alias_preparation(aliases)?;
        preparation.insert("unused_print_alias_preparation".into(), aliases.clone());
    }
    let sheet_ids = &response["measurements"]["duplicate_sheet_id_preparation"];
    if !sheet_ids.is_null() {
        duplicate_sheet_id_preparation::validate(sheet_ids)?;
        preparation.insert("duplicate_sheet_id_preparation".into(), sheet_ids.clone());
    }
    let pivot_selection = &response["measurements"]["invalid_pivot_selection_preparation"];
    if !pivot_selection.is_null() {
        invalid_pivot_selection_preparation::validate(pivot_selection)?;
        preparation.insert(
            "invalid_pivot_selection_preparation".into(),
            pivot_selection.clone(),
        );
    }
    let final_flag = &response["measurements"]["marked_final_preparation"];
    if !final_flag.is_null() {
        marked_final_preparation::validate(final_flag)?;
        preparation.insert("marked_final_preparation".into(), final_flag.clone());
    }
    let row_breaks = &response["measurements"]["row_break_span_preparation"];
    if !row_breaks.is_null() {
        row_break_span_preparation::validate(row_breaks)?;
        preparation.insert("row_break_span_preparation".into(), row_breaks.clone());
    }
    let startup_sheet = &response["measurements"]["startup_worksheet_selection"];
    if !startup_sheet.is_null() {
        startup_worksheet_selection::validate(startup_sheet)?;
        preparation.insert("startup_worksheet_selection".into(), startup_sheet.clone());
    }
    Ok(OpenedWorkbook {
        pid: confirmed_pid(response)?,
        preparation: Value::Object(preparation),
    })
}

fn validate_unused_print_alias_preparation(evidence: &Value) -> Result<()> {
    let package_budget = alias_inspection_limits::package_budget(evidence)?;
    let local_count_keys = ["independent_local_formulas", "independent_chart_references"];
    let policy_version = evidence["version"].as_u64();
    if !matches!(
        policy_version,
        Some(5) | Some(6) | Some(7) | Some(8) | Some(9) | Some(10)
    ) {
        ensure!(
            evidence.get("independent_external_cache_parts").is_none(),
            "Older alias policy claims external cache inspection"
        );
    }
    if !matches!(policy_version, Some(4) | Some(8) | Some(9)) {
        ensure!(
            evidence.get("independent_shared_formulas").is_none(),
            "Older alias policy claims shared dependency inspection"
        );
    }
    if !matches!(policy_version, Some(3) | Some(4) | Some(8) | Some(9)) {
        ensure!(
            local_count_keys
                .iter()
                .all(|key| evidence.get(*key).is_none()),
            "Older alias policy claims local dependency inspection"
        );
    }
    if policy_version != Some(9) {
        ensure!(
            [
                "independent_empty_query_parts",
                "empty_query_parts_sha256",
                "empty_query_domain"
            ]
            .iter()
            .all(|key| evidence.get(*key).is_none()),
            "Older alias policy claims empty-query inspection"
        );
    }
    if policy_version != Some(10) {
        ensure!(
            super::owned_sheet_cache_alias_policy::DOMAIN_FIELDS
                .iter()
                .all(|key| evidence.get(*key).is_none()),
            "Older alias policy claims explicit sheet/cache inspection"
        );
    }
    let rename_reason = match (policy_version, evidence["policy"].as_str()) {
        (Some(10), Some("closed-owned-sheet-cache-name-dependencies-v10")) => {
            super::owned_sheet_cache_alias_policy::validate(evidence)?;
            "closed-owned-sheet-cache-name-dependencies-v10"
        }
        (Some(1), Some("unused-reserved-print-names-v1")) => {
            ensure!(
                evidence.get("independent_conditional_formulas").is_none(),
                "Legacy alias policy claims extended formula inspection"
            );
            "closed_constant_formula_package"
        }
        (Some(2), Some("closed-contains-errors-local-a1-v2")) => {
            ensure!(
                evidence["independent_conditional_formulas"]
                    .as_u64()
                    .is_some_and(|count| count > 0
                        && evidence["inspected_xml_bytes"]
                            .as_u64()
                            .is_some_and(|bytes| count <= bytes)),
                "Extended alias policy has no bounded local error predicates"
            );
            "closed_local_error_predicate_package"
        }
        (Some(3), Some("closed-local-name-dependencies-v3")) => {
            let bytes = evidence["inspected_xml_bytes"]
                .as_u64()
                .context("Missing local dependency inspection budget")?;
            let counts = [
                "independent_conditional_formulas",
                "independent_local_formulas",
                "independent_chart_references",
            ];
            ensure!(
                counts
                    .iter()
                    .all(|key| evidence[*key].as_u64().is_some_and(|count| count <= bytes)),
                "Invalid local dependency counts"
            );
            ensure!(
                local_count_keys
                    .iter()
                    .any(|key| evidence[*key].as_u64().is_some_and(|count| count > 0)),
                "Local dependency policy has no extended expressions"
            );
            "closed_local_name_independent_package"
        }
        (Some(4), Some("closed-shared-local-name-dependencies-v4")) => {
            let bytes = evidence["inspected_xml_bytes"]
                .as_u64()
                .context("Missing shared dependency inspection budget")?;
            let counts = [
                "independent_conditional_formulas",
                "independent_local_formulas",
                "independent_chart_references",
                "independent_shared_formulas",
            ];
            ensure!(
                counts
                    .iter()
                    .all(|key| evidence[*key].as_u64().is_some_and(|count| count <= bytes)),
                "Invalid shared dependency counts"
            );
            ensure!(
                evidence["independent_shared_formulas"]
                    .as_u64()
                    .is_some_and(|count| count > 0),
                "Shared dependency policy has no shared expressions"
            );
            "closed_shared_local_name_independent_package"
        }
        (Some(9), Some("closed-empty-query-mashup-name-dependencies-v9")) => {
            super::empty_query_alias_policy::validate(evidence)?;
            "closed-empty-query-mashup-name-dependencies-v9"
        }
        (Some(8), Some("closed-cache-local-name-dependencies-v8")) => {
            let bytes = evidence["inspected_xml_bytes"]
                .as_u64()
                .context("Missing composed dependency inspection budget")?;
            ensure!(
                evidence["independent_external_cache_parts"]
                    .as_u64()
                    .is_some_and(|count| count > 0 && count <= 4096),
                "Composed dependency policy has no owned cache catalogue"
            );
            let counts = [
                "constant_formulas",
                "independent_conditional_formulas",
                "independent_local_formulas",
                "independent_chart_references",
                "independent_shared_formulas",
            ];
            let mut total = 0;
            for key in counts {
                let count = evidence[key]
                    .as_u64()
                    .context("Missing composed dependency formula count")?;
                ensure!(
                    count <= bytes,
                    "Unbounded composed dependency formula count"
                );
                total += count;
            }
            ensure!(
                total > 0 && total <= bytes,
                "Composed dependency policy has no bounded formula inventory"
            );
            "closed-cache-local-name-dependencies-v8"
        }
        (Some(5), Some("closed-inactive-external-cache-name-dependencies-v5"))
        | (Some(6), Some("closed-global-error-aliases-v6"))
        | (Some(7), Some("closed-filter-database-aliases-v7")) => {
            ensure!(
                evidence["independent_external_cache_parts"]
                    .as_u64()
                    .is_some_and(|count| count > 0 && count <= 4096),
                "External cache policy has no bounded owned cache catalogue"
            );
            ensure!(
                evidence["constant_formulas"].as_u64() == Some(0)
                    && evidence.get("independent_conditional_formulas").is_none(),
                "External cache policy claims formulas outside its closed domain"
            );
            if policy_version == Some(7) {
                "closed-filter-database-aliases-v7"
            } else if policy_version == Some(6) {
                "closed-global-error-aliases-v6"
            } else {
                "closed-inactive-external-cache-name-dependencies-v5"
            }
        }
        _ => anyhow::bail!("Unknown unused print alias inspection policy"),
    };
    let renames = evidence["renames"]
        .as_array()
        .context("Missing alias rename records")?;
    ensure!(
        [
            "inspected_xml_parts",
            "inspected_xml_bytes",
            "constant_formulas"
        ]
        .iter()
        .all(|key| evidence[*key].as_u64().is_some())
            && evidence["inspected_xml_parts"]
                .as_u64()
                .is_some_and(|n| n <= 4098)
            && evidence["inspected_xml_bytes"]
                .as_u64()
                .is_some_and(|n| n <= package_budget)
            && evidence["renamed_names"].as_u64() == Some(renames.len() as u64),
        "Invalid unused print alias preparation evidence"
    );
    let hex = |value: &Value, length: usize| {
        value.as_str().is_some_and(|text| {
            text.len() == length
                && text
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        })
    };
    match evidence["status"].as_str() {
        Some("renamed_unused_aliases") => ensure!(
            !renames.is_empty()
                && evidence["reason"] == rename_reason
                && evidence["inspected_xml_parts"]
                    .as_u64()
                    .is_some_and(|n| n > 0)
                && hex(&evidence["source_sha256"], 64)
                && hex(&evidence["prepared_sha256"], 64)
                && evidence["source_sha256"] != evidence["prepared_sha256"],
            "Alias rename has no qualified package transition"
        ),
        Some("not_applicable") | Some("rejected") => {
            ensure!(
                renames.is_empty()
                    && evidence["source_sha256"].is_null()
                    && evidence["prepared_sha256"].is_null(),
                "No-op claims alias edits"
            );
            let reason = evidence["reason"]
                .as_str()
                .context("Missing alias preparation reason")?;
            if evidence["status"] == "not_applicable" {
                ensure!(
                    policy_version == Some(1),
                    "Extended alias policy claims an impossible no-op"
                );
                ensure!(
                    reason == "no_plain_reserved_alias",
                    "Unknown alias no-op reason"
                );
            } else {
                ensure!(
                    [
                        "workbook_missing",
                        "unsupported_workbook_namespace",
                        "ambiguous_sheet_names",
                        "ambiguous_package_path",
                        "opaque_or_external_binding",
                        "unsupported_binary_part",
                        "unresolved_defined_name_expression",
                        "name_reference_or_encoded_token",
                        "nonconstant_formula",
                        "unsupported_external_relationship",
                        "unsupported_alias_scope_or_expression",
                        "unsupported_alias_attributes",
                        "replacement_name_collision",
                        "content_types_missing",
                        "unsupported_content_types",
                        "duplicate_content_type",
                        "inspection_budget_exceeded",
                        "unresolved_external_cache_catalogue",
                        "unresolved_empty_query_mashup",
                        "other_datastore_consumer",
                        "unresolved_owned_sheet_cache_dependencies",
                    ]
                    .contains(&reason),
                    "Unknown alias rejection reason"
                );
            }
        }
        _ => anyhow::bail!("Unknown alias preparation status"),
    }
    let mut global_errors = 0;
    let mut filter_aliases = 0;
    let mut scoped_names = std::collections::BTreeSet::new();
    let mut replacements = std::collections::BTreeSet::new();
    for rename in renames {
        let name = rename["original_name"]
            .as_str()
            .context("Missing original alias name")?;
        let scope = rename["local_sheet_index"].as_u64();
        let global = matches!(
            policy_version,
            Some(6) | Some(7) | Some(8) | Some(9) | Some(10)
        ) && rename["scope"] == "workbook";
        if global {
            ensure!(
                rename.get("local_sheet_index") == Some(&Value::Null)
                    && rename["expression_sha256"]
                        == "dc3fa98ab8a856d5bd059139ad57346e77ac447f36308f877bbd4eaf5c066670",
                "Global alias is not an explicit reference error"
            );
            global_errors += 1;
        } else {
            ensure!(scope.is_some(), "Missing alias worksheet scope");
            if matches!(
                policy_version,
                Some(6) | Some(7) | Some(8) | Some(9) | Some(10)
            ) {
                ensure!(rename["scope"] == "worksheet", "Invalid alias scope kind");
            } else {
                ensure!(
                    rename.get("scope").is_none(),
                    "Legacy alias claims a scope kind"
                );
            }
        }
        if matches!(policy_version, Some(7) | Some(8) | Some(9) | Some(10)) {
            let fields = [
                "original_name",
                "local_sheet_index",
                "replacement",
                "expression_sha256",
                "scope",
                "original_hidden",
            ];
            ensure!(
                rename
                    .as_object()
                    .is_some_and(|object| object.len() == fields.len()
                        && fields.iter().all(|field| object.contains_key(*field))),
                "Incomplete filter alias metadata"
            );
            ensure!(
                rename["original_hidden"].is_null()
                    || (name == "_FilterDatabase" && !global && rename["original_hidden"] == "1"),
                "Invalid filter alias hidden attribute"
            );
            if name == "_FilterDatabase" {
                filter_aliases += 1;
            }
        } else {
            ensure!(
                rename.get("original_hidden").is_none(),
                "Legacy alias claims hidden metadata"
            );
        }
        let replacement = rename["replacement"]
            .as_str()
            .context("Missing replacement alias")?;
        let prefix = if global {
            format!("_DSV_unused_{name}_G_")
        } else {
            format!(
                "_DSV_unused_{name}_S{}_",
                scope.context("Missing worksheet index")?
            )
        };
        ensure!(
            (["Print_Area", "Print_Titles"].contains(&name)
                || (matches!(policy_version, Some(7) | Some(8) | Some(9) | Some(10))
                    && name == "_FilterDatabase"))
                && hex(&rename["expression_sha256"], 64)
                && replacement
                    .strip_prefix(prefix.as_str())
                    .is_some_and(|suffix| {
                        suffix.len() == 12
                            && suffix
                                .bytes()
                                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
                    })
                && scoped_names.insert((name, scope))
                && replacements.insert(replacement.to_ascii_lowercase()),
            "Invalid or duplicate unused alias rename"
        );
    }
    ensure!(
        policy_version != Some(7) || filter_aliases > 0,
        "Filter alias policy contains no filter aliases"
    );
    ensure!(
        policy_version != Some(6) || global_errors > 0,
        "Global alias policy contains no global error aliases"
    );
    Ok(())
}

fn validate_worksheet_inventory(inventory: &Value) -> Result<()> {
    ensure!(
        inventory["version"] == 1
            && inventory["complete"] == true
            && inventory["collection"] == "Excel.Workbook.worksheets",
        "Missing complete native worksheet inventory"
    );
    ensure!(
        inventory["workbook_name"]
            .as_str()
            .is_some_and(|name| !name.is_empty()),
        "Native worksheet inventory has no workbook identity"
    );
    let items = inventory["items"]
        .as_array()
        .context("Native worksheet inventory has no items")?;
    ensure!(
        inventory["count"].as_u64() == Some(items.len() as u64),
        "Native worksheet count differs"
    );
    let mut names = std::collections::BTreeSet::new();
    let mut positions = std::collections::BTreeSet::new();
    for item in items {
        let name = item["name"]
            .as_str()
            .context("Native worksheet name missing")?;
        let position = item["position"]
            .as_u64()
            .context("Native worksheet position missing")?;
        ensure!(
            !name.is_empty() && names.insert(name) && positions.insert(position),
            "Native worksheet names or positions are invalid or duplicated"
        );
        let visibility = item["visibility"]
            .as_str()
            .context("Native worksheet visibility missing")?;
        ensure!(
            matches!(visibility, "Visible" | "Hidden" | "VeryHidden"),
            "Unknown native worksheet visibility"
        );
        let used = &item["used_range"];
        if visibility != "VeryHidden" {
            ensure!(
                used.is_null() && item["drawing_objects"].is_null(),
                "Unexpected very-hidden observation scope"
            );
            continue;
        }
        ensure!(
            used["includes_formatting"] == true,
            "Native emptiness observation must include formatting"
        );
        for kind in ["shapes", "charts"] {
            ensure!(
                item["drawing_objects"][kind].as_u64().is_some(),
                "Native drawing-object count missing"
            );
        }
        let empty = used["is_null"]
            .as_bool()
            .context("Native emptiness response missing")?;
        ensure!(
            if empty {
                used["address"].is_null()
            } else {
                used["address"]
                    .as_str()
                    .is_some_and(|address| !address.is_empty())
            },
            "Native used-range address contradicts its emptiness response"
        );
    }
    Ok(())
}

impl ExcelHost {
    /// Record native worksheet visibility and very-hidden emptiness in this session.
    pub(super) fn worksheet_inventory(
        &mut self,
        lane: LaneId,
        telemetry: &Telemetry,
    ) -> Result<Value> {
        let result = self.call(
            json!({"kind":"worksheet_inventory", "lane":lane.key()}),
            telemetry,
        )?;
        validate_worksheet_inventory(&result)?;
        Ok(result)
    }

    /// Inspect the installation and recipe without another Excel instance.
    pub(super) fn cache_environment(&mut self, telemetry: &Telemetry) -> Result<Value> {
        self.call(json!({"kind":"cache_environment"}), telemetry)
    }

    /// Read existing launcher observations with their original measurement scope.
    pub(super) fn measurements(&mut self, lane: LaneId, telemetry: &Telemetry) -> Result<Value> {
        self.call(json!({"kind":"measurements", "lane":lane.key()}), telemetry)
    }

    /// Open one workbook and return the PID confirmed by the command response.
    pub(super) fn open_workbook(
        &mut self,
        lane: LaneId,
        path: &Path,
        telemetry: &Telemetry,
    ) -> Result<OpenedWorkbook> {
        let command = self.open_command(lane, path)?;
        self.publish_resident_sessions(telemetry)?;
        let result = self.call(command, telemetry)?;
        telemetry.update(|state| state.lane(lane).measurements = result["measurements"].clone())?;
        opened_workbook_result(&result)
    }

    /// Launch independent inputs before awaiting either add-in's readiness.
    pub(super) fn open_workbooks(
        &mut self,
        jobs: &[(LaneId, std::path::PathBuf)],
        telemetry: &Telemetry,
    ) -> Result<Vec<OpenedWorkbook>> {
        let commands = jobs
            .iter()
            .map(|(lane, path)| self.open_command(*lane, path))
            .collect::<Result<Vec<_>>>()?;
        self.publish_resident_sessions(telemetry)?;
        let response = self.call(json!({"kind":"open_batch", "jobs":commands}), telemetry)?;
        let results = response["results"]
            .as_array()
            .context("Missing opening results")?;
        ensure!(results.len() == jobs.len(), "Incomplete opening batch");
        telemetry.update(|state| {
            for ((lane, _), result) in jobs.iter().zip(results) {
                state.lane(*lane).measurements = result["measurements"].clone();
            }
        })?;
        results.iter().map(opened_workbook_result).collect()
    }

    /// Keep single and parallel starts on the same workbook planning path.
    fn open_command(&mut self, lane: LaneId, path: &Path) -> Result<Value> {
        ensure!(
            !self.residents.contains_key(lane.key()),
            "Lane already owns a resident session"
        );
        let plan = crate::regression::office_plan::build_workbook_visual_plan(path)?;
        let sheets: Vec<_> = plan.sheets.iter().map(|sheet| json!({
            "index":sheet.sheet_index, "name":sheet.sheet, "bottom_row":sheet.bottom_row,
            "base_right_column":sheet.base_right_column, "right_column":sheet.base_right_column,
            "horizontal_overflow_required":false, "drawing_fallback_required":false,
        })).collect();
        let pool = std::env::var_os("EXCEL_SHRINK_WEBVIEW_PROFILE_POOL")
            .filter(|root| !root.is_empty())
            // A warm workbook pool owns its browser profiles and their lifetime.
            .filter(|_| {
                std::env::var_os("EXCEL_SHRINK_WORKBOOK_POOL_CONNECTION")
                    .is_none_or(|connection| connection.is_empty())
            });
        let profile_root = if let Some(root) = pool {
            ensure!(
                !self.profiles.contains_key(lane.key()),
                "Lane already owns a profile"
            );
            let lease = ProfileLease::acquire(Path::new(&root))?;
            let directory = lease.directory.clone();
            self.profiles.insert(lane.key().to_owned(), lease);
            Some(directory)
        } else {
            None
        };
        // Allocate the actual session path here, before sending any start command.
        // PowerShell must use this exact path even after a lane changes its name.
        let resident_root = path
            .parent()
            .context("Workbook has no working directory")?
            .join(format!("resident-{}-{}", lane.key(), uuid::Uuid::new_v4()));
        self.residents
            .insert(lane.key().to_owned(), resident_root.join("session"));
        if let Some(profile) = self.profiles.get(lane.key()) {
            profile.bind_session(&resident_root.join("session"))?;
        }
        Ok(
            json!({"kind":"open", "lane":lane.key(), "path":path, "sheets":sheets,
                "host_executable":std::env::current_exe()?, "timeout_seconds":self.timeout.as_secs(),
                "manual_calculation":true, "profile_root":profile_root, "resident_root":resident_root,
                "external_link_parts":external_workbook_link_parts(path)?}),
        )
    }

    /// Save the open working copy without adding a recalculation command.
    pub(super) fn save_workbook(&mut self, lane: LaneId, telemetry: &Telemetry) -> Result<()> {
        self.call(json!({"kind":"save", "lane":lane.key()}), telemetry)?;
        Ok(())
    }

    pub(super) fn save_as_workbook(
        &mut self,
        lane: LaneId,
        output: &Path,
        telemetry: &Telemetry,
    ) -> Result<()> {
        self.call(
            json!({"kind":"save_as", "lane":lane.key(), "output":output}),
            telemetry,
        )?;
        Ok(())
    }

    /// Require a positive native completion response, not merely an opened pane.
    pub(super) fn optimize_workbook(&mut self, telemetry: &Telemetry) -> Result<Value> {
        let result = self.call(
            json!({"kind":"optimize", "lane":"CP", "timeout_seconds":self.timeout.as_secs()}),
            telemetry,
        )?;
        ensure!(
            matches!(
                result["status"].as_str(),
                Some("optimization_confirmed" | "no_optimization_needed")
            ),
            "Check Performance returned no confirmed outcome: {result}"
        );
        Ok(result)
    }

    /// Transfer an existing session to its rebuilt reporting state without reopening Excel.
    pub(super) fn move_to_rebuild(
        &mut self,
        source: LaneId,
        target: LaneId,
        output: &Path,
        telemetry: &Telemetry,
    ) -> Result<u32> {
        let result = self.call(
            json!({
                "kind": "move_lane", "lane": source.key(), "target_lane": target.key(), "output": output
            }),
            telemetry,
        )?;
        ensure!(
            result["reopened"] == false,
            "In-place transition reopened the workbook"
        );
        if let Some(profile) = self.profiles.remove(source.key()) {
            self.profiles.insert(target.key().to_owned(), profile);
        }
        if let Some(session) = self.residents.remove(source.key()) {
            self.residents.insert(target.key().to_owned(), session);
        }
        self.publish_resident_sessions(telemetry)?;
        confirmed_pid(&result)
    }
    /// Request the same full rebuild used by the existing comparison protocol.
    pub(super) fn recalculate_workbook(
        &mut self,
        lane: LaneId,
        telemetry: &Telemetry,
    ) -> Result<()> {
        self.call(json!({"kind":"recalculate", "lane":lane.key(), "timeout_seconds":self.timeout.as_secs(),
            "linked_pending_timeout_ms":LINKED_PENDING_TIMEOUT_MS}), telemetry)?;
        Ok(())
    }

    /// Require confirmed Excel exit before a normal close can complete.
    pub(super) fn close_workbook(&mut self, lane: LaneId, telemetry: &Telemetry) -> Result<()> {
        let result = self.call(json!({"kind":"close", "lane":lane.key()}), telemetry)?;
        ensure!(
            result["closed"] == true,
            "Excel exit was not confirmed: {}",
            lane.key()
        );
        if self.profiles.contains_key(lane.key()) {
            ensure!(
                result["profile_reusable"] == true,
                "Whole-job exit unconfirmed; profile quarantined"
            );
            if let Some(profile) = self.profiles.remove(lane.key()) {
                profile.release_after_job_exit()?;
            }
        }
        self.residents.remove(lane.key());
        Ok(())
    }

    /// Measure verified height runs in the same Office.js workbook used for captures.
    pub(super) fn height_runs(
        &mut self,
        lane: LaneId,
        sheet: &str,
        spans: &[(u32, u32)],
        telemetry: &Telemetry,
    ) -> Result<Value> {
        let spans: Vec<_> = spans
            .iter()
            .map(|&(start, end)| json!({"start":start,"end":end}))
            .collect();
        let result = self.call(
            json!({"kind":"heights", "lane":lane.key(), "sheet":sheet,
            "spans":spans, "budget_ms":self.timeout.as_millis()}),
            telemetry,
        )?;
        ensure!(result["complete"] == true, "Height coverage is incomplete");
        Ok(result)
    }

    /// Capture after the Office.js visible-area preflight; return the observed geometry.
    pub(super) fn capture_range(
        &mut self,
        lane: LaneId,
        sheet: &str,
        range: &str,
        output: &Path,
        telemetry: &Telemetry,
    ) -> Result<Value> {
        let response = self.call(
            json!({"kind":"capture", "lane":lane.key(), "sheet":sheet, "range":range, "output":output}),
            telemetry,
        )?;
        measured_geometry(&response["geometry"])
    }

    /// Activate the private capture view before a reference geometry is frozen.
    pub(super) fn prepare_capture_view(
        &mut self,
        lane: LaneId,
        sheet: &str,
        telemetry: &Telemetry,
    ) -> Result<()> {
        let response = self.call(
            json!({"kind":"prepare_capture_view", "lane":lane.key(), "sheet":sheet}),
            telemetry,
        )?;
        ensure!(
            response["capture_view_prepared"] == true,
            "Capture view was not prepared"
        );
        Ok(())
    }

    /// Measure bounded same-sheet ranges with one Office.js synchronization per lane.
    pub(super) fn measure_ranges(
        &mut self,
        jobs: &[(LaneId, Vec<super::Candidate>)],
        telemetry: &Telemetry,
    ) -> Result<Vec<Vec<super::capture_layout::Geometry>>> {
        let mut commands = Vec::new();
        for (lane, candidates) in jobs {
            let first = candidates.first().context("Empty geometry batch")?;
            ensure!(
                candidates.len() <= crate::capture_settings::MAX_GEOMETRY_RANGES,
                "Geometry batch exceeds range limit"
            );
            ensure!(
                candidates
                    .iter()
                    .all(|candidate| candidate.sheet == first.sheet),
                "Geometry batch spans multiple sheets"
            );
            commands.push(json!({"kind":"measure_batch", "lane":lane.key(),
                "sheet":first.sheet, "ranges":candidates.iter().map(|c| &c.cell).collect::<Vec<_>>()}));
        }
        let response = self.call(json!({"kind":"capture_batch", "jobs":commands}), telemetry)?;
        let results = response["images"]
            .as_array()
            .context("Missing geometry responses")?;
        ensure!(
            results.len() == jobs.len(),
            "Incomplete geometry lane coverage"
        );
        let geometries = jobs
            .iter()
            .zip(results)
            .map(|((_, candidates), result)| decode_geometry_batch(candidates, result))
            .collect::<Result<Vec<_>>>()?;
        telemetry.progress(|state| {
            state.capture_progress_sequence +=
                geometries.iter().map(Vec::len).sum::<usize>() as u64;
        })?;
        Ok(geometries)
    }

    /// Capture bounded same-sheet packages concurrently across live Excel lanes.
    pub(super) fn capture_ranges(
        &mut self,
        jobs: &[(LaneId, super::Candidate, std::path::PathBuf)],
        core_ranges: &std::collections::BTreeMap<super::Candidate, String>,
        megapixels: usize,
        telemetry: &Telemetry,
    ) -> Result<Vec<Value>> {
        let mut lanes = std::collections::BTreeMap::<LaneId, Vec<usize>>::new();
        for (index, (lane, _, _)) in jobs.iter().enumerate() {
            lanes.entry(*lane).or_default().push(index);
        }
        let mut commands = Vec::new();
        for (lane, indices) in &lanes {
            ensure!(
                indices.len() <= crate::capture_settings::MAX_CAPTURE_RANGES,
                "Capture package exceeds its range limit"
            );
            let sheet = &jobs[indices[0]].1.sheet;
            ensure!(
                indices.iter().all(|&index| jobs[index].1.sheet == *sheet),
                "Capture package spans multiple sheets"
            );
            let ranges: Vec<_> = indices
                .iter()
                .map(|&index| {
                    let (_, candidate, output) = &jobs[index];
                    json!({"range":candidate.cell, "output":output,
                    "comparison_core_range":core_ranges.get(candidate)})
                })
                .collect();
            commands.push(
                json!({"kind":"capture_many", "lane":lane.key(), "sheet":sheet, "ranges":ranges,
                    "batch_megapixels":megapixels}),
            );
        }
        let response = self.call(json!({"kind":"capture_batch", "jobs":commands}), telemetry)?;
        let results = response["images"]
            .as_array()
            .context("Missing capture lane responses")?;
        ensure!(
            results.len() == lanes.len(),
            "Incomplete capture lane coverage"
        );
        let mut geometries = vec![Value::Null; jobs.len()];
        for ((_, indices), result) in lanes.iter().zip(results) {
            let images = result["images"]
                .as_array()
                .context("Missing capture images")?;
            ensure!(
                images.len() == indices.len(),
                "Incomplete capture range coverage"
            );
            for (&index, image) in indices.iter().zip(images) {
                ensure!(
                    image["range"].as_str() == Some(jobs[index].1.cell.as_str()),
                    "Capture range identity changed"
                );
                geometries[index] = measured_geometry(&image["geometry"])?;
            }
        }
        Ok(geometries)
    }

    /// Enumerate embedded charts and same-resident chart sheets independently of XML changes.
    pub(super) fn charts(
        &mut self,
        lane: LaneId,
        telemetry: &Telemetry,
    ) -> Result<Vec<super::charts::Inventory>> {
        let response = self.call(json!({"kind":"charts", "lane":lane.key()}), telemetry)?;
        serde_json::from_value(response["charts"].clone()).context("Invalid chart inventory")
    }

    /// Inventory native object rectangles independently of XML candidate selection.
    pub(super) fn reference_objects(
        &mut self,
        lane: LaneId,
        sheet: &str,
        telemetry: &Telemetry,
    ) -> Result<Value> {
        self.call(
            json!({"kind":"reference_objects", "lane":lane.key(), "sheet":sheet}),
            telemetry,
        )
    }

    /// Private-copy diagnostic exports; these never establish capture coverage.
    pub(super) fn diagnostic_shape_images(
        &mut self,
        lane: LaneId,
        sheet: &str,
        padded_group: Option<&str>,
        telemetry: &Telemetry,
    ) -> Result<Value> {
        self.call(
            json!({
                "kind":"reference_objects", "lane":lane.key(), "sheet":sheet,
                "diagnostic_images":true,
                "diagnostic_padded_group":padded_group,
            }),
            telemetry,
        )
    }

    /// Include COM note visibility because Office.js shapes can omit visible notes.
    pub(super) fn legacy_note_objects(
        &mut self,
        lane: LaneId,
        sheet: &str,
        telemetry: &Telemetry,
    ) -> Result<Value> {
        self.call(
            json!({
                "kind":"reference_objects", "lane":lane.key(), "sheet":sheet,
                "legacy_notes":true,
            }),
            telemetry,
        )
    }

    /// Include owned COM controls and group children omitted by Office.js shapes.
    pub(super) fn legacy_control_objects(
        &mut self,
        lane: LaneId,
        sheet: &str,
        telemetry: &Telemetry,
    ) -> Result<Value> {
        self.call(
            json!({
                "kind":"reference_objects", "lane":lane.key(), "sheet":sheet,
                "legacy_controls":true,
            }),
            telemetry,
        )
    }

    /// One owned-session response retains both complete COM censuses.
    pub(super) fn mixed_button_note_objects(
        &mut self,
        lane: LaneId,
        sheet: &str,
        telemetry: &Telemetry,
    ) -> Result<Value> {
        self.call(
            json!({
                "kind":"reference_objects", "lane":lane.key(), "sheet":sheet,
                "legacy_notes":true, "legacy_controls":true,
            }),
            telemetry,
        )
    }

    /// Export the whole chart and its placement, without a worksheet-sized capture.
    pub(super) fn capture_chart(
        &mut self,
        lane: LaneId,
        chart: &super::charts::Chart,
        output: &Path,
        telemetry: &Telemetry,
    ) -> Result<Value> {
        let response = self.call(
            json!({"kind":"capture_chart", "lane":lane.key(),
            "sheet":chart.sheet, "chart":chart.name, "chart_index":chart.index, "chart_kind":chart.kind, "output":output}),
            telemetry,
        )?;
        ensure!(response["geometry"].is_object(), "Missing chart geometry");
        Ok(response)
    }

    /// Start one host and read its event/response stream independently of Excel.
    pub fn start(host_script: Option<&Path>, timeout: Duration) -> Result<Self> {
        let script = match host_script {
            Some(path) => path.to_owned(),
            None => crate::validation::capture::capture_directory()?
                .join("targeted-comparison-host.ps1"),
        };
        let mut child = Command::new("powershell.exe")
            .args(["-STA", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(crate::regression::excel_automation::power_shell_path(
                &script,
            )?)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .context("Start persistent Excel command host")?;
        let input = BufWriter::new(child.stdin.take().context("Excel host stdin")?);
        let output = child.stdout.take().context("Excel host stdout")?;
        let (send, responses) = mpsc::sync_channel(16);
        thread::spawn(move || {
            for line in BufReader::new(output).lines() {
                let message = line.context("Read Excel host response").and_then(|line| {
                    serde_json::from_str(&line).context("Invalid Excel host JSON")
                });
                if send.send(message).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            child,
            input,
            responses,
            timeout,
            operation_measurements: Vec::new(),
            residents: BTreeMap::new(),
            profiles: BTreeMap::new(),
        })
    }

    fn publish_resident_sessions(&self, telemetry: &Telemetry) -> Result<()> {
        telemetry.update(|snapshot| {
            for lane in &mut snapshot.lanes {
                lane.resident_session = self.residents.get(lane.id.key()).cloned();
            }
        })
    }

    /// Deliver startup events immediately; apply one overall deadline per command.
    fn call(&mut self, mut command: Value, telemetry: &Telemetry) -> Result<Value> {
        normalize_windows_paths(&mut command)?;
        // Close includes owned-job termination, process exit confirmation and
        // bounded archive cleanup. A separate 15-second cap could expire before
        // these steps finish; retain the configured command deadline throughout.
        let timeout = if command["kind"] == "recalculate" {
            self.timeout
                .checked_add(REBUILD_RESPONSE_GRACE)
                .context("Rebuild response deadline exceeds the duration limit")?
        } else {
            self.timeout
        };
        let started = chrono::Utc::now().timestamp_millis();
        let operation = json!({
            "id": uuid::Uuid::new_v4().to_string(),
            "kind": command["kind"], "lane": command["lane"],
            "sheet": command["sheet"], "range": command["range"],
            "job_count": command["jobs"].as_array().map(Vec::len),
            "jobs": command["jobs"].as_array().map(|jobs| jobs.iter().map(|job| json!({
                "lane":job["lane"], "kind":job["kind"], "sheet":job["sheet"],
            })).collect::<Vec<_>>()),
            "started_at": started, "deadline_at": started + timeout.as_millis() as i64,
            "state": "awaiting_host_reply"
        });
        telemetry.update(|state| state.current_operation = operation.clone())?;
        serde_json::to_writer(&mut self.input, &command)?;
        self.input.write_all(b"\n")?;
        self.input.flush()?;
        let deadline = Instant::now() + timeout;
        loop {
            ensure!(
                Instant::now() < deadline,
                "Excel command {} exceeded its {} second deadline",
                command["kind"],
                timeout.as_secs()
            );
            let remaining = deadline.saturating_duration_since(Instant::now());
            let response = match self.responses.recv_timeout(remaining) {
                Ok(response) => response?,
                Err(mpsc::RecvTimeoutError::Timeout) => anyhow::bail!(
                    "Excel command {} did not reply within {} seconds",
                    command["kind"],
                    timeout.as_secs()
                ),
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    anyhow::bail!("Excel host exited before replying to {}", command["kind"])
                }
            };
            if response["event"] == "process_started" {
                observe_started_process(&response, telemetry)?;
                continue;
            }
            if !response["operation_measurements"].is_null() {
                self.operation_measurements
                    .push(response["operation_measurements"].clone());
            }
            telemetry.update(|state| {
                state.record_operation(
                    &command,
                    &response,
                    chrono::Utc::now()
                        .timestamp_millis()
                        .saturating_sub(started)
                        .max(0) as u64,
                );
                if response["ok"] == true {
                    state.last_successful_operation = operation.clone();
                    state.last_successful_operation["state"] = json!("completed");
                    state.last_successful_operation["finished_at"] =
                        json!(chrono::Utc::now().timestamp_millis());
                    state.current_operation = Value::Null;
                }
            })?;
            if response["ok"] != true && response["error_code"] == "invalid_capture_png" {
                return Err(InvalidCapturePng(response["error"].to_string()).into());
            }
            ensure!(response["ok"] == true, "Excel host: {}", response["error"]);
            return Ok(response["result"].clone());
        }
    }
}

/// PowerShell's filesystem provider cannot resolve Rust's canonical verbatim drive paths.
fn normalize_windows_paths(command: &mut Value) -> Result<()> {
    if let Some(jobs) = command.get_mut("jobs").and_then(Value::as_array_mut) {
        for job in jobs {
            normalize_windows_paths(job)?;
        }
    }
    for field in [
        "path",
        "output",
        "host_executable",
        "profile_root",
        "resident_root",
    ] {
        if let Some(path) = command[field].as_str() {
            command[field] = json!(crate::regression::excel_automation::power_shell_path(
                Path::new(path)
            )?);
        }
    }
    Ok(())
}

impl Drop for ExcelHost {
    fn drop(&mut self) {
        // Give resident launchers a bounded opportunity to restore add-in registrations.
        // Forced host termination otherwise kills their jobs before their finally blocks run.
        for session in self.residents.values() {
            if session.is_dir() {
                if let Err(error) = std::fs::write(session.join("finish.json"), b"{}") {
                    tracing::warn!(path=%session.display(), %error, "Cannot request resident shutdown");
                }
            }
        }
        let deadline = Instant::now() + Duration::from_secs(30);
        while self
            .residents
            .values()
            .any(|session| session.is_dir() && !session.join("launcher-result.json").is_file())
            && Instant::now() < deadline
        {
            thread::sleep(Duration::from_millis(50));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        for (lane, profile) in std::mem::take(&mut self.profiles) {
            let confirmed = self
                .residents
                .get(&lane)
                .is_some_and(|session| session_profile_exit_confirmed(session, &profile.directory));
            if confirmed {
                if let Err(error) = profile.release_after_job_exit() {
                    tracing::warn!(%lane, %error, "Cannot release terminated resident profile");
                }
            } else {
                tracing::warn!(%lane, "Resident job exit unconfirmed; WebView profile quarantined");
            }
        }
        #[cfg(windows)]
        if let Err(error) = excel_automation::diagnostics::remove_closed_logs(&std::env::temp_dir())
        {
            tracing::warn!(%error, "Targeted comparison diagnostic cleanup failed");
        }
    }
}

/// Final metrics are published before the terminal receipt in a unique session directory.
fn session_profile_exit_confirmed(session: &Path, profile_directory: &Path) -> bool {
    if !session.join("launcher-result.json").is_file() {
        return false;
    }
    let Ok(expected) =
        crate::regression::excel_automation::power_shell_path(&profile_directory.join("private"))
    else {
        return false;
    };
    std::fs::read(session.join("metrics.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .is_some_and(|metrics| {
            metrics["profile_job_exit_confirmed"] == true
                && metrics["clients"]["one"]["webview2_user_data_folder"].as_str()
                    == Some(expected.as_str())
        })
}

/// Bind liveness sampling to the PID and birth time reported before opening.
fn observe_started_process(event: &Value, telemetry: &Telemetry) -> Result<()> {
    let id = match event["lane"].as_str() {
        Some("O") => LaneId::O,
        Some("SD") => LaneId::SD,
        Some("CP") => LaneId::CP,
        Some("OR") => LaneId::OR,
        Some("SDR") => LaneId::SDR,
        Some("CPR") => LaneId::CPR,
        _ => anyhow::bail!("Unknown Excel process lane"),
    };
    let pid = event["pid"]
        .as_u64()
        .and_then(|pid| u32::try_from(pid).ok())
        .filter(|pid| *pid > 0)
        .context("Missing Excel PID")?;
    let started = event["started_at"]
        .as_i64()
        .context("Missing Excel process creation time")?;
    telemetry.update(|state| {
        let lane = state.lane(id);
        lane.pid = Some(pid);
        lane.process_started_at = Some(started);
        lane.lifecycle = Lifecycle::Opening;
    })
}

/// Transport timings and resource samples are not workbook geometry.
/// Require ordered range identities and complete, finite geometry before caching any batch.
fn decode_geometry_batch(
    candidates: &[super::Candidate],
    response: &Value,
) -> Result<Vec<super::capture_layout::Geometry>> {
    let ranges = response["ranges"]
        .as_array()
        .context("Missing geometry ranges")?;
    ensure!(
        ranges.len() == candidates.len(),
        "Incomplete geometry range coverage"
    );
    candidates
        .iter()
        .zip(ranges)
        .map(|(candidate, result)| {
            ensure!(
                result["range"].as_str() == Some(candidate.cell.as_str()),
                "Geometry range identity changed"
            );
            let geometry: super::capture_layout::Geometry = serde_json::from_value(result.clone())?;
            geometry.validate()
        })
        .collect()
}

fn measured_geometry(response: &Value) -> Result<Value> {
    let mut geometry = serde_json::Map::new();
    for key in ["top", "left", "width", "height"] {
        let value = response[key]
            .as_f64()
            .filter(|value| value.is_finite())
            .with_context(|| format!("Missing or invalid measured {key}"))?;
        geometry.insert(key.into(), json!(value));
    }
    if response["comparison_core"].is_object() {
        geometry.insert(
            "comparison_core".into(),
            measured_geometry(&response["comparison_core"])?,
        );
    }
    Ok(Value::Object(geometry))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geometry_batch_receipts_require_every_requested_range_in_order() -> Result<()> {
        let candidates = ["A1:P128", "A129:P256"].map(|cell| super::super::Candidate {
            sheet: "Data".into(),
            cell: cell.into(),
        });
        let first = json!({"range":"A1:P128","top":0.,"left":0.,"width":300.,"height":0.});
        let second = json!({"range":"A129:P256","top":0.,"left":0.,"width":300.,"height":15.});
        let decoded = decode_geometry_batch(&candidates, &json!({"ranges":[first, second]}))?;
        assert_eq!(decoded.len(), 2);
        assert!(decoded[0].empty());
        assert!(decode_geometry_batch(&candidates, &json!({"ranges":[first]})).is_err());
        assert!(decode_geometry_batch(&candidates, &json!({"ranges":[second, first]})).is_err());
        let mut invalid = second;
        invalid["height"] = json!(-1);
        assert!(decode_geometry_batch(&candidates, &json!({"ranges":[first, invalid]})).is_err());
        Ok(())
    }

    #[test]
    fn external_link_inventory_reads_package_entries_without_parsing_xml() -> Result<()> {
        let path = crate::regression::artifact_cache::unique_path(
            &std::env::temp_dir(),
            "linked-package",
        )?;
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path)?);
        for name in [
            "xl/externalLinks/externalLink1.xml",
            "xl/externalLinks/externalLink2.xml",
            "xl/externalLinks/_rels/externalLink1.xml.rels",
            "xl/worksheets/sheet1.xml",
        ] {
            zip.start_file(name, zip::write::FileOptions::default())?;
            zip.write_all(b"deliberately not XML")?;
        }
        zip.finish()?;
        assert_eq!(external_workbook_link_parts(&path)?, 2);
        std::fs::remove_file(path)?;
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn canonical_paths_cross_the_powershell_boundary_without_verbatim_prefixes() -> Result<()> {
        let mut command = json!({"kind":"capture","path":r"\\?\V:\study\original.xlsx",
            "output":r"\\?\UNC\server\share\tile.png", "range":"A1:B2"});
        normalize_windows_paths(&mut command)?;
        assert_eq!(command["path"], r"V:\study\original.xlsx");
        assert_eq!(command["output"], r"\\server\share\tile.png");
        assert_eq!(command["range"], "A1:B2");
        Ok(())
    }
    #[cfg(windows)]
    #[test]
    fn height_measurement_uses_the_configured_command_budget() -> Result<()> {
        use clap::Parser;
        let root = std::env::temp_dir().join(format!("height-budget-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root)?;
        let script = root.join("host.ps1");
        std::fs::write(
            &script,
            r#"
$command = [Console]::ReadLine() | ConvertFrom-Json
$resolved = Join-Path $PSScriptRoot 'verified'
@{ok=$true;result=@{complete=$true;received_budget_ms=$command.budget_ms;script_root=$resolved}} | ConvertTo-Json -Compress
"#,
        )?;
        let args = super::super::Args::try_parse_from([
            "test",
            "--original",
            "unused.xlsx",
            "--default",
            "unused-default.xlsx",
            "--output",
            root.to_str().context("test path encoding")?,
        ])?;
        let telemetry = Telemetry::start(&args)?;
        let canonical_script = std::fs::canonicalize(&script)?;
        let mut host = ExcelHost::start(Some(&canonical_script), Duration::from_secs(90))?;
        let result = host.height_runs(LaneId::O, "Data", &[(1, 100)], &telemetry)?;
        assert_eq!(result["received_budget_ms"], 90_000);
        assert!(result["script_root"]
            .as_str()
            .context("script root")?
            .ends_with("verified"));
        drop(host);
        drop(telemetry);
        std::fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn protocol_telemetry_is_not_a_geometry_difference() {
        let a = json!({"top":0,"left":0,"width":90,"height":15,"elapsed_ms":1});
        let b = json!({"top":0,"left":0,"width":90,"height":15,"elapsed_ms":100});
        assert_eq!(
            measured_geometry(&a).unwrap(),
            measured_geometry(&b).unwrap()
        );
        assert!(measured_geometry(&json!({"top":0})).is_err());
    }

    #[test]
    fn profile_exit_requires_final_receipt_and_positive_job_confirmation() -> Result<()> {
        let root = std::env::temp_dir().join(format!("profile-exit-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root)?;
        let profile = root.join("profile");
        let folder =
            crate::regression::excel_automation::power_shell_path(&profile.join("private"))?;
        std::fs::write(
            root.join("metrics.json"),
            serde_json::to_vec(&json!({
                "profile_job_exit_confirmed":true, "clients":{"one":{"webview2_user_data_folder":folder}}
            }))?,
        )?;
        assert!(!session_profile_exit_confirmed(&root, &profile));
        std::fs::write(root.join("launcher-result.json"), b"{}")?;
        assert!(session_profile_exit_confirmed(&root, &profile));
        assert!(!session_profile_exit_confirmed(
            &root,
            &root.join("another-profile")
        ));
        for metrics in [
            b"{}".as_slice(),
            br#"{"profile_job_exit_confirmed":false}"#,
            b"partial",
        ] {
            std::fs::write(root.join("metrics.json"), metrics)?;
            assert!(!session_profile_exit_confirmed(&root, &profile));
        }
        std::fs::remove_dir_all(root)?;
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn failed_host_releases_only_profiles_with_confirmed_resident_job_exit() -> Result<()> {
        for confirmed in [false, true] {
            let root = std::env::temp_dir().join(format!("host-profile-{}", uuid::Uuid::new_v4()));
            let session = root.join("resident-O-original-name").join("session");
            std::fs::create_dir_all(&session)?;
            let script = root.join("host.ps1");
            std::fs::write(&script, b"$null = [Console]::ReadLine()")?;
            let pool = root.join("profiles");
            let lease = ProfileLease::acquire(&pool)?;
            let leased_directory = lease.directory.clone();
            let mut host = ExcelHost::start(Some(&script), Duration::from_secs(5))?;
            // The reporting lane changed, while the resident retained its original directory.
            host.residents.insert("OR".to_owned(), session.clone());
            host.profiles.insert("OR".to_owned(), lease);
            std::fs::write(
                session.join("metrics.json"),
                serde_json::to_vec(&json!({
                    "profile_job_exit_confirmed": confirmed,
                    "clients":{"one":{"webview2_user_data_folder": crate::regression::excel_automation::power_shell_path(
                        &leased_directory.join("private")
                    )?}}
                }))?,
            )?;
            std::fs::write(session.join("launcher-result.json"), b"{}")?;
            drop(host);
            assert!(session.join("finish.json").is_file());
            let next = ProfileLease::acquire(&pool)?;
            assert_eq!(next.directory == leased_directory, confirmed);
            next.release_after_job_exit()?;
            std::fs::remove_dir_all(root)?;
        }
        Ok(())
    }
}

/// Require a real process identity for every successful opening response.
/// Count standard external-link parts from ZIP metadata without reading worksheet XML.
/// Presence is a diagnostic clue, not proof that a particular link caused a failure.
fn external_workbook_link_parts(path: &Path) -> Result<usize> {
    let archive = zip::ZipArchive::new(std::fs::File::open(path)?)?;
    Ok(archive
        .file_names()
        .filter(|name| {
            name.strip_prefix("xl/externalLinks/")
                .is_some_and(|leaf| !leaf.contains('/') && leaf.ends_with(".xml"))
        })
        .count())
}

fn confirmed_pid(result: &Value) -> Result<u32> {
    result["pid"]
        .as_u64()
        .and_then(|pid| u32::try_from(pid).ok())
        .filter(|pid| *pid > 0)
        .context("Excel host returned no PID")
}

#[cfg(test)]
mod opening_preparation_tests {
    use super::*;

    #[test]
    fn native_worksheet_inventory_requires_explicit_property_and_emptiness_responses() -> Result<()>
    {
        let inventory = json!({
            "version":1, "complete":true, "collection":"Excel.Workbook.worksheets",
            "workbook_name":"one.xlsx", "count":2, "items":[
                {"name":"Data", "position":0, "visibility":"Visible", "used_range":null},
                {"name":"Private", "position":2, "visibility":"VeryHidden", "used_range":{
                    "includes_formatting":true, "is_null":true, "address":null,
                }, "drawing_objects":{"shapes":0,"charts":0}},
            ],
        });
        // Gaps in worksheet positions can belong to non-worksheet sheet objects.
        validate_worksheet_inventory(&inventory)?;
        let mut occupied = inventory.clone();
        occupied["items"][1]["used_range"]["is_null"] = json!(false);
        occupied["items"][1]["used_range"]["address"] = json!("Private!A1");
        validate_worksheet_inventory(&occupied)?;
        for (pointer, value) in [
            ("/complete", json!(false)),
            ("/count", json!(1)),
            ("/collection", json!("XML declarations")),
            ("/workbook_name", json!("")),
            ("/items/1/name", json!("Data")),
            ("/items/1/position", json!(0)),
            ("/items/1/visibility", json!("Unknown")),
            ("/items/1/used_range/includes_formatting", json!(false)),
            ("/items/1/used_range/is_null", Value::Null),
            ("/items/1/used_range/address", json!("Private!A1")),
            ("/items/1/drawing_objects/shapes", Value::Null),
        ] {
            let mut invalid = inventory.clone();
            *invalid.pointer_mut(pointer).unwrap() = value;
            assert!(validate_worksheet_inventory(&invalid).is_err(), "{pointer}");
        }
        Ok(())
    }

    #[test]
    fn retain_invalid_pivot_selection_preparation_and_reject_bad_evidence() -> Result<()> {
        let evidence = json!({
            "version": 1,
            "policy": "closed-invalid-pivot-selection-v1",
            "status": "removed_invalid_private_pivot_selection",
            "reason": "view_item_index_outside_owned_pivot_field",
            "inspected_xml_bytes": 1000,
            "package_parts": 32,
            "source_sha256": "a".repeat(64),
            "prepared_sha256": "b".repeat(64),
            "changed_parts": ["xl/worksheets/sheet3.xml"],
            "decisions": [{
                "worksheet_part": "xl/worksheets/sheet3.xml",
                "pivot_part": "xl/pivotTables/pivotTable1.xml",
                "field_index": 4,
                "item_count": 9,
                "invalid_indices": [53],
                "removed_xml_sha256": "c".repeat(64)
            }]
        });
        let mut response = json!({"pid": 42, "measurements": {
            "invalid_pivot_selection_preparation": evidence
        }});
        assert_eq!(
            opened_workbook_result(&response)?.preparation["invalid_pivot_selection_preparation"],
            evidence
        );
        response["measurements"]["invalid_pivot_selection_preparation"]["decisions"][0]
            ["invalid_indices"] = json!([8]);
        assert!(opened_workbook_result(&response).is_err());
        Ok(())
    }

    #[test]
    fn retain_row_break_span_evidence_and_reject_invalid_bounds() -> Result<()> {
        let evidence = json!({
            "version": 1,
            "policy": "missing-manual-row-break-maximum-v1",
            "scope": "private-grid-capture-copy; print-layout equivalence not established",
            "source_sha256": "a".repeat(64),
            "prepared_sha256": "b".repeat(64),
            "changes": [{"worksheet_part": "xl/worksheets/sheet1.xml", "break_id": 37, "minimum": 73, "maximum": 16383}]
        });
        let mut response =
            json!({"pid": 42, "measurements": {"row_break_span_preparation": evidence}});
        assert_eq!(
            opened_workbook_result(&response)?.preparation["row_break_span_preparation"],
            evidence
        );
        response["measurements"]["row_break_span_preparation"]["changes"][0]["maximum"] = json!(0);
        assert!(opened_workbook_result(&response).is_err());
        Ok(())
    }

    #[test]
    fn retain_marked_final_preparation_in_opened_workbook() -> Result<()> {
        let evidence = json!({
            "version": 1,
            "policy": "closed-local-final-flag-v1",
            "status": "not_applicable",
            "reason": "no_true_final_flag",
            "package_parts": 0,
            "inspected_metadata_parts": 0,
            "inspected_metadata_bytes": 0,
            "inspected_worksheet_parts": 0,
            "inspected_worksheet_bytes": 0,
            "cell_formulas": 0,
            "auxiliary_formulas": 0,
            "shared_masters": 0,
            "shared_followers": 0,
            "array_masters": 0,
            "source_sha256": null,
            "prepared_sha256": null,
            "changed_parts": []
        });
        let response = json!({"pid": 42, "measurements": {"marked_final_preparation": evidence}});
        assert_eq!(
            opened_workbook_result(&response)?.preparation["marked_final_preparation"],
            evidence
        );
        Ok(())
    }

    #[test]
    fn retain_unused_print_alias_evidence_and_reject_invalid_transitions() -> Result<()> {
        let evidence = json!({
            "version": 1,
            "policy": "unused-reserved-print-names-v1",
            "status": "renamed_unused_aliases",
            "reason": "closed_constant_formula_package",
            "inspected_xml_parts": 8,
            "inspected_xml_bytes": 4096,
            "constant_formulas": 1,
            "renamed_names": 1,
            "renames": [{"original_name":"Print_Area", "local_sheet_index":0,
                "replacement":"_DSV_unused_Print_Area_S0_123456789abc",
                "expression_sha256":"a".repeat(64)}],
            "source_sha256":"b".repeat(64),
            "prepared_sha256":"c".repeat(64)
        });
        let response =
            json!({"pid":42, "measurements":{"unused_print_alias_preparation":evidence}});
        assert_eq!(
            opened_workbook_result(&response)?.preparation["unused_print_alias_preparation"],
            evidence
        );
        for (pointer, value) in [
            ("/version", json!(true)),
            ("/policy", json!("unknown")),
            ("/status", json!("assumed_safe")),
            ("/reason", json!("unknown")),
            ("/inspected_xml_parts", json!(0)),
            ("/inspected_xml_bytes", json!(17 * 1024 * 1024)),
            ("/constant_formulas", json!(-1)),
            ("/renamed_names", json!(0)),
            ("/source_sha256", Value::Null),
            ("/prepared_sha256", json!("b".repeat(64))),
            ("/renames/0/original_name", json!("SomeName")),
            ("/renames/0/local_sheet_index", json!(-1)),
            (
                "/renames/0/replacement",
                json!("_DSV_unused_Print_Area_S1_123456789abc"),
            ),
            ("/renames/0/expression_sha256", json!("unknown")),
        ] {
            let mut invalid = evidence.clone();
            *invalid.pointer_mut(pointer).unwrap() = value;
            assert!(
                validate_unused_print_alias_preparation(&invalid).is_err(),
                "{pointer}"
            );
        }
        let mut duplicate = evidence.clone();
        duplicate["renames"]
            .as_array_mut()
            .unwrap()
            .push(evidence["renames"][0].clone());
        duplicate["renamed_names"] = json!(2);
        assert!(validate_unused_print_alias_preparation(&duplicate).is_err());
        for (status, reason) in [
            ("not_applicable", "no_plain_reserved_alias"),
            ("rejected", "opaque_or_external_binding"),
        ] {
            let mut skipped = evidence.clone();
            skipped["status"] = json!(status);
            skipped["reason"] = json!(reason);
            skipped["renames"] = json!([]);
            skipped["renamed_names"] = json!(0);
            skipped["source_sha256"] = Value::Null;
            skipped["prepared_sha256"] = Value::Null;
            validate_unused_print_alias_preparation(&skipped)?;
            skipped["reason"] = json!("unknown");
            assert!(validate_unused_print_alias_preparation(&skipped).is_err());
        }
        Ok(())
    }

    #[test]
    fn retain_versioned_local_error_predicate_evidence() -> Result<()> {
        let evidence = json!({
            "version": 2,
            "policy": "closed-contains-errors-local-a1-v2",
            "status": "renamed_unused_aliases",
            "reason": "closed_local_error_predicate_package",
            "inspected_xml_parts": 8,
            "inspected_xml_bytes": 4096,
            "constant_formulas": 0,
            "independent_conditional_formulas": 223,
            "renamed_names": 1,
            "renames": [{"original_name":"Print_Area", "local_sheet_index":0,
                "replacement":"_DSV_unused_Print_Area_S0_123456789abc",
                "expression_sha256":"a".repeat(64)}],
            "source_sha256":"b".repeat(64),
            "prepared_sha256":"c".repeat(64)
        });
        validate_unused_print_alias_preparation(&evidence)?;
        let response =
            json!({"pid":42, "measurements":{"unused_print_alias_preparation":evidence}});
        assert_eq!(
            opened_workbook_result(&response)?.preparation["unused_print_alias_preparation"],
            evidence
        );
        for (pointer, value) in [
            ("/version", json!(1)),
            ("/version", json!(true)),
            ("/policy", json!("unused-reserved-print-names-v1")),
            ("/policy", json!("unknown")),
            ("/reason", json!("closed_constant_formula_package")),
            ("/independent_conditional_formulas", json!(0)),
            ("/independent_conditional_formulas", json!(true)),
            ("/independent_conditional_formulas", json!(-1)),
            ("/independent_conditional_formulas", json!(4097)),
            ("/independent_conditional_formulas", Value::Null),
        ] {
            let mut invalid = evidence.clone();
            *invalid.pointer_mut(pointer).unwrap() = value;
            assert!(
                validate_unused_print_alias_preparation(&invalid).is_err(),
                "{pointer}"
            );
        }
        let mut rejected = evidence.clone();
        rejected["status"] = json!("rejected");
        rejected["reason"] = json!("opaque_or_external_binding");
        rejected["renames"] = json!([]);
        rejected["renamed_names"] = json!(0);
        rejected["source_sha256"] = Value::Null;
        rejected["prepared_sha256"] = Value::Null;
        validate_unused_print_alias_preparation(&rejected)?;
        rejected["status"] = json!("not_applicable");
        rejected["reason"] = json!("no_plain_reserved_alias");
        assert!(validate_unused_print_alias_preparation(&rejected).is_err());
        Ok(())
    }

    #[test]
    fn retain_closed_local_dependency_evidence_without_policy_downgrade() -> Result<()> {
        let evidence = json!({
            "version": 3,
            "policy": "closed-local-name-dependencies-v3",
            "status": "renamed_unused_aliases",
            "reason": "closed_local_name_independent_package",
            "inspected_xml_parts": 8,
            "inspected_xml_bytes": 4096,
            "constant_formulas": 1,
            "independent_conditional_formulas": 0,
            "independent_local_formulas": 52,
            "independent_chart_references": 0,
            "renamed_names": 1,
            "renames": [{"original_name":"Print_Area", "local_sheet_index":0,
                "replacement":"_DSV_unused_Print_Area_S0_123456789abc",
                "expression_sha256":"a".repeat(64)}],
            "source_sha256":"b".repeat(64),
            "prepared_sha256":"c".repeat(64)
        });
        validate_unused_print_alias_preparation(&evidence)?;
        let response =
            json!({"pid":42, "measurements":{"unused_print_alias_preparation":evidence}});
        assert_eq!(
            opened_workbook_result(&response)?.preparation["unused_print_alias_preparation"],
            evidence
        );
        let keys = [
            "independent_conditional_formulas",
            "independent_local_formulas",
            "independent_chart_references",
        ];
        for key in keys {
            for value in [Value::Null, json!(true), json!(-1), json!(4097)] {
                let mut invalid = evidence.clone();
                invalid[key] = value;
                assert!(
                    validate_unused_print_alias_preparation(&invalid).is_err(),
                    "{key}"
                );
            }
            let mut missing = evidence.clone();
            missing.as_object_mut().unwrap().remove(key);
            assert!(validate_unused_print_alias_preparation(&missing).is_err());
        }
        for (local, charts) in [(0, 10), (1, 0), (52, 4)] {
            let mut valid = evidence.clone();
            valid["independent_local_formulas"] = json!(local);
            valid["independent_chart_references"] = json!(charts);
            validate_unused_print_alias_preparation(&valid)?;
        }
        let mut empty = evidence.clone();
        empty["independent_local_formulas"] = json!(0);
        assert!(validate_unused_print_alias_preparation(&empty).is_err());
        for (version, policy, reason) in [
            (
                1,
                "unused-reserved-print-names-v1",
                "closed_constant_formula_package",
            ),
            (
                2,
                "closed-contains-errors-local-a1-v2",
                "closed_local_error_predicate_package",
            ),
        ] {
            let mut downgraded = evidence.clone();
            downgraded["version"] = json!(version);
            downgraded["policy"] = json!(policy);
            downgraded["reason"] = json!(reason);
            downgraded["independent_conditional_formulas"] = json!(1);
            assert!(validate_unused_print_alias_preparation(&downgraded).is_err());
        }
        for (status, reason) in [
            ("not_applicable", "no_plain_reserved_alias"),
            ("renamed_unused_aliases", "closed_constant_formula_package"),
        ] {
            let mut invalid = evidence.clone();
            invalid["status"] = json!(status);
            invalid["reason"] = json!(reason);
            assert!(validate_unused_print_alias_preparation(&invalid).is_err());
        }
        Ok(())
    }

    #[test]
    fn retain_closed_shared_dependency_evidence_without_policy_downgrade() -> Result<()> {
        let evidence = json!({
            "version": 4, "policy": "closed-shared-local-name-dependencies-v4",
            "status": "renamed_unused_aliases", "reason": "closed_shared_local_name_independent_package",
            "inspected_xml_parts": 8, "inspected_xml_bytes": 4096, "constant_formulas": 0,
            "independent_conditional_formulas": 0, "independent_local_formulas": 0,
            "independent_chart_references": 20, "independent_shared_formulas": 18,
            "renamed_names": 1,
            "renames": [{"original_name":"Print_Area", "local_sheet_index":0,
                "replacement":"_DSV_unused_Print_Area_S0_123456789abc",
                "expression_sha256":"a".repeat(64)}],
            "source_sha256":"b".repeat(64), "prepared_sha256":"c".repeat(64)
        });
        validate_unused_print_alias_preparation(&evidence)?;
        let response =
            json!({"pid":42, "measurements":{"unused_print_alias_preparation":evidence}});
        assert_eq!(
            opened_workbook_result(&response)?.preparation["unused_print_alias_preparation"],
            evidence
        );
        for bad in [Value::Null, json!(true), json!(-1), json!(0), json!(4097)] {
            let mut invalid = evidence.clone();
            invalid["independent_shared_formulas"] = bad;
            assert!(validate_unused_print_alias_preparation(&invalid).is_err());
        }
        let mut missing = evidence.clone();
        missing
            .as_object_mut()
            .unwrap()
            .remove("independent_shared_formulas");
        assert!(validate_unused_print_alias_preparation(&missing).is_err());
        let mut downgraded = evidence.clone();
        downgraded["version"] = json!(3);
        downgraded["policy"] = json!("closed-local-name-dependencies-v3");
        downgraded["reason"] = json!("closed_local_name_independent_package");
        assert!(validate_unused_print_alias_preparation(&downgraded).is_err());
        let mut wrong_reason = evidence.clone();
        wrong_reason["reason"] = json!("closed_local_name_independent_package");
        assert!(validate_unused_print_alias_preparation(&wrong_reason).is_err());
        Ok(())
    }

    #[test]
    fn retain_valid_xll_hint_preparation_and_reject_malformed_evidence() -> Result<()> {
        let evidence = json!({
            "version": 1,
            "policy": "known-xll-error-ca-v1",
            "cleared_hints": 1965,
            "inspected_worksheets": 3,
            "budget_skipped_worksheets": 0
        });
        let response = json!({"pid": 42, "measurements": {
            "xll_error_hint_preparation": evidence
        }});
        assert_eq!(
            opened_workbook_result(&response)?.preparation["xll_error_hint_preparation"],
            evidence
        );
        for (key, value) in [
            ("version", json!(2)),
            ("policy", json!("unknown")),
            ("cleared_hints", json!(-1)),
            ("inspected_worksheets", Value::Null),
            ("budget_skipped_worksheets", json!("0")),
        ] {
            let mut invalid = response.clone();
            invalid["measurements"]["xll_error_hint_preparation"][key] = value;
            assert!(opened_workbook_result(&invalid).is_err(), "{key}");
        }
        Ok(())
    }

    #[test]
    fn retain_only_reported_preparation_with_a_confirmed_pid() -> Result<()> {
        for flag in [true, false] {
            let opened = opened_workbook_result(&json!({
                "pid": 42,
                "measurements": {"legacy_shared_revision_headers_unlinked": flag}
            }))?;
            assert_eq!(opened.pid, 42);
            assert_eq!(
                opened.preparation["legacy_shared_revision_headers_unlinked"],
                flag
            );
        }
        for measurements in [
            Value::Null,
            json!({}),
            json!({
                "legacy_shared_revision_headers_unlinked": "unknown"
            }),
        ] {
            let opened = opened_workbook_result(&json!({"pid": 42, "measurements": measurements}))?;
            assert_eq!(opened.preparation, json!({}));
        }
        assert!(opened_workbook_result(&json!({
            "measurements": {"legacy_shared_revision_headers_unlinked": true}
        }))
        .is_err());
        Ok(())
    }
    fn owned_sheet_cache_evidence() -> Value {
        let mut evidence = empty_query_evidence();
        for key in [
            "independent_conditional_formulas",
            "independent_local_formulas",
            "independent_chart_references",
            "independent_shared_formulas",
            "independent_empty_query_parts",
            "empty_query_domain",
            "empty_query_parts_sha256",
        ] {
            evidence.as_object_mut().unwrap().remove(key);
        }
        evidence["version"] = json!(10);
        evidence["policy"] = json!("closed-owned-sheet-cache-name-dependencies-v10");
        evidence["reason"] = evidence["policy"].clone();
        evidence["independent_external_cache_parts"] = json!(1);
        evidence["name_dependency_domain"] = json!("explicit-sheet-cache-consumers-v1");
        evidence["owned_scalar_expressions"] = json!(4);
        evidence["owned_shared_nodes"] = json!(6);
        evidence["owned_extended_error_comparisons"] = json!(1);
        evidence["overlapping_shared_rectangles"] = json!(2);
        evidence["shared_node_budget_per_worksheet"] = json!(16_384);
        evidence["shared_rectangle_cell_budget"] = json!(4096);
        evidence
    }

    #[test]
    fn retain_explicit_sheet_cache_alias_domain() -> Result<()> {
        let evidence = owned_sheet_cache_evidence();
        validate_unused_print_alias_preparation(&evidence)?;
        let response = json!({"pid":42,"measurements":{"unused_print_alias_preparation":evidence}});
        assert_eq!(
            opened_workbook_result(&response)?.preparation["unused_print_alias_preparation"],
            evidence
        );
        Ok(())
    }

    #[test]
    fn reject_changed_explicit_sheet_cache_domain() {
        let evidence = owned_sheet_cache_evidence();
        for key in super::super::owned_sheet_cache_alias_policy::DOMAIN_FIELDS {
            let mut absent = evidence.clone();
            absent.as_object_mut().unwrap().remove(key);
            assert!(
                validate_unused_print_alias_preparation(&absent).is_err(),
                "{key}"
            );
            for value in [Value::Null, json!(true), json!(-1), json!("1")] {
                let mut changed = evidence.clone();
                changed[key] = value;
                assert!(
                    validate_unused_print_alias_preparation(&changed).is_err(),
                    "{key}"
                );
            }
        }
        for (key, value) in [
            ("owned_scalar_expressions", json!(4097)),
            ("owned_shared_nodes", json!(4097)),
            ("owned_extended_error_comparisons", json!(0)),
            ("overlapping_shared_rectangles", json!(37)),
            ("shared_node_budget_per_worksheet", json!(16_385)),
            ("shared_rectangle_cell_budget", json!(4097)),
            ("constant_formulas", json!(1)),
            ("independent_external_cache_parts", json!(0)),
            ("independent_external_cache_parts", json!(4097)),
        ] {
            let mut changed = evidence.clone();
            changed[key] = value;
            assert!(
                validate_unused_print_alias_preparation(&changed).is_err(),
                "{key}"
            );
        }
        for key in [
            "independent_local_formulas",
            "independent_shared_formulas",
            "independent_empty_query_parts",
        ] {
            let mut mixed = evidence.clone();
            mixed[key] = json!(0);
            assert!(
                validate_unused_print_alias_preparation(&mixed).is_err(),
                "{key}"
            );
        }
        let mut downgraded = evidence;
        downgraded["version"] = json!(8);
        downgraded["policy"] = json!("closed-cache-local-name-dependencies-v8");
        assert!(validate_unused_print_alias_preparation(&downgraded).is_err());
    }

    fn empty_query_evidence() -> Value {
        serde_json::from_str(r#"{
    "version": 9,
    "policy": "closed-empty-query-mashup-name-dependencies-v9",
    "status": "renamed_unused_aliases",
    "reason": "closed-empty-query-mashup-name-dependencies-v9",
    "inspected_xml_parts": 10,
    "inspected_xml_bytes": 4096,
    "constant_formulas": 0,
    "independent_conditional_formulas": 0,
    "independent_local_formulas": 0,
    "independent_chart_references": 2,
    "independent_shared_formulas": 0,
    "independent_external_cache_parts": 0,
    "independent_empty_query_parts": 3,
    "empty_query_domain": "observed-empty-query-mashup-v1",
    "empty_query_parts_sha256": {
        "customXml/_rels/item1.xml.rels": "80482f86e196171d66001e0e74d1900408a3aaf2463e54005d251b5f2db9a0b0",
        "customXml/item1.xml": "40cfaa41c6bd941d4b518d27690e65f9ec074d0a87cbc39c7f99f9687b1a4afb",
        "customXml/itemProps1.xml": "bd10dc32afce1fdd3893476a67f9b030a2121c2ff40daf67ff22b1ea7c2234f9"
    },
    "renamed_names": 1,
    "renames": [
        {
            "original_name": "Print_Area",
            "local_sheet_index": 0,
            "replacement": "_DSV_unused_Print_Area_S0_123456789abc",
            "expression_sha256": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
            "scope": "worksheet",
            "original_hidden": null
        }
    ],
    "source_sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    "prepared_sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
}"#).unwrap()
    }

    #[test]
    fn retain_empty_query_alias_policy_with_source_identities() -> Result<()> {
        let evidence = empty_query_evidence();
        validate_unused_print_alias_preparation(&evidence)?;
        let response =
            json!({"pid": 42, "measurements": {"unused_print_alias_preparation": evidence}});
        assert_eq!(
            opened_workbook_result(&response)?.preparation["unused_print_alias_preparation"],
            evidence
        );
        let mut with_cache = evidence.clone();
        with_cache["independent_external_cache_parts"] = json!(7);
        validate_unused_print_alias_preparation(&with_cache)?;
        Ok(())
    }

    #[test]
    fn reject_changed_empty_query_domain_or_unbounded_counts() {
        let evidence = empty_query_evidence();
        for (key, values) in [
            (
                "independent_empty_query_parts",
                vec![json!(0), json!(2), json!(4), json!(true), Value::Null],
            ),
            ("empty_query_domain", vec![json!("unknown"), Value::Null]),
            (
                "independent_external_cache_parts",
                vec![json!(4097), json!(-1), json!(true), Value::Null],
            ),
            (
                "independent_shared_formulas",
                vec![json!(4097), json!(-1), Value::Null],
            ),
        ] {
            for value in values {
                let mut changed = evidence.clone();
                changed[key] = value;
                assert!(
                    validate_unused_print_alias_preparation(&changed).is_err(),
                    "{key}"
                );
            }
        }
        for key in [
            "independent_empty_query_parts",
            "empty_query_parts_sha256",
            "empty_query_domain",
        ] {
            let mut missing = evidence.clone();
            missing.as_object_mut().unwrap().remove(key);
            assert!(
                validate_unused_print_alias_preparation(&missing).is_err(),
                "{key}"
            );
        }
        for key in evidence["empty_query_parts_sha256"]
            .as_object()
            .unwrap()
            .keys()
        {
            let mut changed = evidence.clone();
            changed["empty_query_parts_sha256"][key] = json!("0".repeat(64));
            assert!(
                validate_unused_print_alias_preparation(&changed).is_err(),
                "{key}"
            );
        }
        let mut extra = evidence.clone();
        extra["empty_query_parts_sha256"]["extra"] = json!("0".repeat(64));
        assert!(validate_unused_print_alias_preparation(&extra).is_err());
    }

    #[test]
    fn reject_empty_query_policy_downgrade_and_changed_transition() {
        let evidence = empty_query_evidence();
        let mut old_policy = evidence.clone();
        old_policy["version"] = json!(8);
        old_policy["policy"] = json!("closed-cache-local-name-dependencies-v8");
        old_policy["reason"] = json!("closed-cache-local-name-dependencies-v8");
        old_policy["independent_external_cache_parts"] = json!(7);
        assert!(validate_unused_print_alias_preparation(&old_policy).is_err());
        for (key, value) in [
            ("reason", json!("closed-cache-local-name-dependencies-v8")),
            ("status", json!("not_applicable")),
            ("prepared_sha256", evidence["source_sha256"].clone()),
        ] {
            let mut changed = evidence.clone();
            changed[key] = value;
            assert!(
                validate_unused_print_alias_preparation(&changed).is_err(),
                "{key}"
            );
        }
    }
}

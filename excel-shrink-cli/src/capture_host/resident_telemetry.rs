use std::collections::{HashSet, VecDeque};

use serde_json::{json, Value};

use super::now_iso;

const HISTORY_LIMIT: usize = 24;

/// Protocol observations, not guesses about Excel's internal activity. Heartbeat
/// samples and idle polls never count as work or extend the event history.
pub(super) struct WorkerTelemetry {
    state: String,
    wait_reason: Option<String>,
    state_since: String,
    last_progress: Option<String>,
    last_event: Value,
    last_success: Value,
    active_job: Value,
    events: VecDeque<Value>,
    sequence: u64,
    uploaded_images: u64,
    completed_commands: u64,
    pane_resources: Value,
}

impl WorkerTelemetry {
    pub fn new() -> Self {
        Self {
            state: "starting".into(),
            wait_reason: None,
            state_since: now_iso(),
            last_progress: None,
            last_event: Value::Null,
            last_success: Value::Null,
            active_job: Value::Null,
            events: VecDeque::new(),
            sequence: 0,
            uploaded_images: 0,
            completed_commands: 0,
            pane_resources: Value::Null,
        }
    }

    pub fn sample_pane(&mut self, source: &Value) {
        let mut sample = json!({"sampled_at": now_iso()});
        for key in [
            "retained_capture_plans",
            "retained_tiles",
            "retained_image_tiles",
            "retained_image_bytes",
            "geometry_cache_entries",
            "geometry_rows",
            "pending_png_characters",
            "pending_encoded_bytes",
            "peak_pending_encoded_bytes",
            "pipeline_overlap_count",
            "active_batch_pixels",
            "active_batch_tiles",
            "js_heap_used_bytes",
            "js_heap_limit_bytes",
            "script_evaluations",
        ] {
            if source[key]
                .as_f64()
                .is_some_and(|value| value.is_finite() && value >= 0.0)
            {
                sample[key] = source[key].clone();
            }
        }
        if let Some(timing) = command_timing(&source["last_command_timing"]) {
            sample["last_command_timing"] = timing;
        }
        if let Some(progress) = capture_progress(&source["capture_progress"]) {
            let previous = &self.pane_resources["capture_progress"];
            if progress["completed"].as_u64().unwrap_or(0)
                > previous["completed"].as_u64().unwrap_or(0)
                || progress["sheet_index"] != previous["sheet_index"]
                || progress["command_id"] != previous["command_id"]
            {
                self.last_progress = Some(now_iso());
            }
            sample["capture_progress"] = progress;
        }
        if let Some(progress) = sweep_progress(&source["sweep_progress"]) {
            let previous = &self.pane_resources["sweep_progress"];
            if progress["completed"] != previous["completed"]
                || progress["sheet_index"] != previous["sheet_index"]
            {
                self.last_progress = Some(now_iso());
            }
            sample["sweep_progress"] = progress;
        }
        if let Some(progress) = targeted_progress(&source["targeted_progress"]) {
            sample["targeted_progress"] = progress;
        }
        self.pane_resources = sample;
    }

    pub fn transition(&mut self, next: &str, waiting_for: Option<&str>, message: &str) {
        if self.state == next && self.wait_reason.as_deref() == waiting_for {
            return;
        }
        self.state = next.to_owned();
        self.wait_reason = waiting_for.map(str::to_owned);
        self.state_since = now_iso();
        self.record("state_changed", message, Value::Null);
    }

    pub fn configured(&mut self) {
        self.transition(
            "verifying_workbook",
            Some("excel"),
            "Add-in configured; verifying the workbook through Office.js.",
        );
        self.progress(
            "addin_configured",
            "Add-in configuration completed.",
            Value::Null,
        );
    }

    pub fn ready(&mut self) {
        self.transition(
            "waiting_for_startup_sample",
            Some("launcher"),
            "Workbook verified; waiting for the launcher's memory sample.",
        );
        self.progress(
            "addin_ready",
            "Office.js synchronized and verified the staged workbook identity.",
            Value::Null,
        );
    }

    pub fn configuration_attempt(
        &mut self,
        document: &str,
        run: &str,
        request: &str,
        outcome: &str,
    ) {
        self.record("configuration_request", &format!("Taskpane configuration request: {outcome}."),
            json!({"document_id": document, "run_id": run, "request_id": request, "outcome": outcome}));
    }

    pub fn started(&mut self, command: &Value) {
        self.active_job = describe(command);
        let kind = command["kind"].as_str().unwrap_or_default();
        let state = match kind {
            "plan" => "planning_sheet",
            "images" | "upload_retained" => "providing_images",
            "discard_retained" => "releasing_images",
            "release" => "releasing",
            _ => "capturing",
        };
        self.transition(state, None, &format!("Office.js received {kind} command."));
        self.record(
            "job_dispatched",
            "Command delivered to the add-in.",
            self.active_job.clone(),
        );
    }

    pub fn image_received(&mut self, tile: &Value) {
        self.uploaded_images += 1;
        let mut details = pick(tile, &["sheet_index", "sheet_name", "tile_index", "range"]);
        details["command_id"] = self.active_job["id"].clone();
        self.progress(
            "image_received",
            "Capture image received and validated.",
            details,
        );
    }

    pub fn finished(&mut self, ok: bool, error: &Value) {
        if ok {
            self.completed_commands += 1;
            self.progress(
                "job_completed",
                "Office.js command completed successfully.",
                self.active_job.clone(),
            );
            self.transition(
                "waiting_for_job",
                Some("coordinator"),
                "Waiting for the next coordinator command.",
            );
        } else {
            let state = if error["code"] == "InvalidOperationInCellEditMode" {
                "blocked_edit_mode"
            } else {
                "client_error"
            };
            self.transition(
                state,
                None,
                error["message"]
                    .as_str()
                    .unwrap_or("Office.js reported a failed command."),
            );
            self.record(
                "job_failed",
                error["message"].as_str().unwrap_or("Command failed."),
                self.active_job.clone(),
            );
        }
        self.active_job = Value::Null;
    }

    pub fn restarted(&mut self) {
        self.transition("client_error", None, "A different taskpane document appeared after a command was dispatched; this is not proof of a WebView crash.");
    }

    fn progress(&mut self, kind: &str, message: &str, details: Value) {
        self.last_progress = Some(now_iso());
        self.last_success = self.record(kind, message, details);
    }

    fn record(&mut self, kind: &str, message: &str, details: Value) -> Value {
        self.sequence += 1;
        let mut entry =
            json!({"sequence": self.sequence, "at": now_iso(), "kind": kind, "message": message});
        if kind == "state_changed" {
            entry["state"] = json!(self.state);
            entry["wait_reason"] = json!(self.wait_reason);
        }
        if !details.is_null() {
            entry["details"] = details;
        }
        self.events.push_back(entry.clone());
        while self.events.len() > HISTORY_LIMIT {
            self.events.pop_front();
        }
        self.last_event = entry.clone();
        entry
    }

    pub fn snapshot(&self) -> Value {
        json!({
            "state": self.state,
            "state_since": self.state_since,
            "wait_reason": self.wait_reason,
            "last_progress_at": self.last_progress,
            "last_event": self.last_event,
            "last_success": self.last_success,
            "active_job": self.active_job,
            "events": self.events,
            "uploaded_images": self.uploaded_images,
            "completed_commands": self.completed_commands,
            "pane_resources": self.pane_resources,
        })
    }
}

/// Retain bounded operation stages without treating a repeated heartbeat as progress.
fn targeted_progress(source: &Value) -> Option<Value> {
    let command = source["command_id"].as_str()?;
    let stage = source["stage"].as_str()?;
    let updated = source["updated_unix_ms"].as_u64()?;
    if command.is_empty()
        || command.len() > 128
        || !matches!(
            stage,
            "rebuild_dispatch"
                | "rebuild_waiting_for_calculation"
                | "saving_workbook"
                | "workbook_saved"
        )
    {
        return None;
    }
    let mut progress = json!({"command_id":command,"stage":stage,"updated_unix_ms":updated});
    if stage == "rebuild_waiting_for_calculation" {
        if let Some(calculation) = calculation_progress(&source["calculation"]) {
            progress["calculation"] = calculation;
        }
    }
    Some(progress)
}

fn calculation_progress(source: &Value) -> Option<Value> {
    let state = source["calculation_state"].as_str()?;
    if state.is_empty() || state.len() > 32 {
        return None;
    }
    let observations = source["observation_count"].as_u64()?;
    let elapsed = source["calculation_elapsed_ms"].as_u64()?;
    let last_sync = source["last_sync_ms"].as_u64()?;
    let max_sync = source["max_sync_ms"].as_u64()?;
    if observations == 0 || last_sync > max_sync {
        return None;
    }
    Some(json!({
        "calculation_state":state,
        "observation_count":observations,
        "calculation_elapsed_ms":elapsed,
        "last_sync_ms":last_sync,
        "max_sync_ms":max_sync
    }))
}

fn capture_progress(source: &Value) -> Option<Value> {
    let command = source["command_id"].as_str()?;
    let kind = source["kind"].as_str()?;
    let sheet = source["sheet_name"].as_str()?;
    let index = source["sheet_index"].as_u64()?;
    let completed = source["completed"].as_u64()?;
    let total = source["total"].as_u64();
    if command.is_empty()
        || command.len() > 128
        || sheet.is_empty()
        || sheet.len() > 256
        || !matches!(
            kind,
            "capture" | "images" | "capture_images" | "capture_hashes"
        )
        || index == 0
        || total.is_some_and(|total| total > 131072 || completed > total)
        || completed > 131072
    {
        return None;
    }
    Some(json!({"command_id":command,"kind":kind,"sheet_index":index,
        "sheet_name":sheet,"completed":completed,"total":total,
        "updated_unix_ms":source["updated_unix_ms"]}))
}

/// Validate workbook-wide sheet counts independently of per-command tile counts.
fn sweep_progress(source: &Value) -> Option<Value> {
    let command = source["command_id"].as_str()?;
    let sheet = source["sheet_name"].as_str()?;
    let index = source["sheet_index"].as_u64()?;
    let completed = source["completed"].as_u64()?;
    let total = source["total"].as_u64()?;
    let pass = source["pass"].as_u64()?;
    let passes = source["passes"].as_u64()?;
    if command.is_empty()
        || command.len() > 128
        || sheet.is_empty()
        || sheet.len() > 256
        || index == 0
        || total == 0
        || total > u32::MAX as u64
        || completed > total
        || !matches!(passes, 1 | 2)
        || pass == 0
        || pass > passes
        || total % passes != 0
    {
        return None;
    }
    let sheets = total / passes;
    if completed < (pass - 1) * sheets || completed > pass * sheets {
        return None;
    }
    Some(
        json!({"command_id":command,"sheet_index":index,"sheet_name":sheet,
        "completed":completed,"total":total,"pass":pass,"passes":passes,
        "updated_unix_ms":source["updated_unix_ms"]}),
    )
}

fn command_timing(source: &Value) -> Option<Value> {
    let command = source["command_id"].as_str()?;
    let kind = source["kind"].as_str()?;
    if command.is_empty()
        || command.len() > 128
        || !matches!(
            kind,
            "capture"
                | "plan"
                | "capture_images"
                | "capture_hashes"
                | "images"
                | "upload_retained"
                | "discard_retained"
                | "release"
        )
    {
        return None;
    }
    let mut timing = json!({"command_id": command, "kind": kind});
    for key in [
        "execution_ms",
        "capture_ms",
        "finish_image_ms",
        "hash_ms",
        "upload_ms",
        "job_wait_ms",
        "result_ack_ms",
    ] {
        if source[key]
            .as_f64()
            .is_some_and(|value| value.is_finite() && value >= 0.0)
        {
            timing[key] = source[key].clone();
        }
    }
    for key in [
        "result_attempts",
        "peak_pending_encoded_bytes",
        "pipeline_overlap_count",
        "capture_syncs",
        "max_capture_batch_tiles",
    ] {
        if let Some(value) = source[key].as_u64() {
            timing[key] = json!(value);
        }
    }
    Some(timing)
}

fn describe(command: &Value) -> Value {
    if command["kind"] == "diagnosis"
        && command["operation"] == "targeted"
        && command["request"].is_object()
    {
        return describe_targeted(command);
    }
    let mut result = pick(command, &["id", "kind", "sheet_index", "sheet_name"]);
    let tiles: Vec<_> = command["tiles"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|value| value.is_object())
        .collect();
    let sheets: Vec<_> = command["sheets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|value| value.is_object())
        .collect();
    result["tile_count"] = json!(tiles.len());
    result["sheet_count"] = json!(if tiles.is_empty() {
        sheets.len()
    } else {
        tiles
            .iter()
            .map(|tile| tile["sheet_index"].to_string())
            .collect::<HashSet<_>>()
            .len()
    });
    let locations = if tiles.is_empty() { sheets } else { tiles };
    result["locations"] = json!(locations
        .into_iter()
        .take(8)
        .map(|item| {
            pick(
                item,
                &[
                    "sheet_index",
                    "sheet_name",
                    "tile_index",
                    "range",
                    "name",
                    "index",
                ],
            )
        })
        .collect::<Vec<_>>());
    result
}

fn describe_targeted(command: &Value) -> Value {
    let request = &command["request"];
    let mut result = pick(command, &["id", "kind"]);
    result["operation_kind"] = request["kind"].clone();
    let ranges: Vec<_> = request["ranges"]
        .as_array()
        .map(|ranges| ranges.iter().collect())
        .unwrap_or_else(|| vec![request]);
    let locations: Vec<_> = ranges
        .iter()
        .filter_map(|item| {
            let range = item.as_str().or_else(|| item["range"].as_str())?;
            let mut location = json!({"range":range});
            location["sheet_name"] = item
                .get("sheet")
                .or_else(|| request.get("sheet"))
                .cloned()
                .unwrap_or(Value::Null);
            Some(location)
        })
        .collect();
    result["range_count"] = json!(locations.len());
    result["sheet_count"] = json!(locations
        .iter()
        .filter_map(|location| location["sheet_name"].as_str())
        .collect::<HashSet<_>>()
        .len());
    result["tile_count"] = json!(if matches!(
        request["kind"].as_str(),
        Some("capture" | "capture_many")
    ) {
        locations.len()
    } else {
        0
    });
    result["locations"] = json!(locations.into_iter().take(8).collect::<Vec<_>>());
    result
}

fn pick(source: &Value, names: &[&str]) -> Value {
    let mut result = json!({});
    for name in names {
        if let Some(value) = source.get(*name).filter(|value| !value.is_null()) {
            result[*name] = value.clone();
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targeted_capture_description_retains_transport_and_bounded_locations() {
        let command = json!({"id":"targeted-1","kind":"diagnosis","operation":"targeted",
            "request":{"kind":"capture_many","sheet":"Data",
                "ranges":(1..=12).map(|row| json!({"range":format!("A{row}:D{row}")})).collect::<Vec<_>>()}});
        let description = describe(&command);
        assert_eq!(description["kind"], "diagnosis");
        assert_eq!(description["operation_kind"], "capture_many");
        assert_eq!(description["tile_count"], 12);
        assert_eq!(description["sheet_count"], 1);
        assert_eq!(description["locations"].as_array().unwrap().len(), 8);
        assert_eq!(
            description["locations"][0],
            json!({"sheet_name":"Data","range":"A1:D1"})
        );
    }

    #[test]
    fn targeted_geometry_description_counts_ranges_without_claiming_captures() {
        let description = describe(
            &json!({"id":"targeted-2","kind":"diagnosis","operation":"targeted",
            "request":{"kind":"measure_batch","sheet":"A","ranges":["A1","B2"]}}),
        );
        assert_eq!(description["operation_kind"], "measure_batch");
        assert_eq!(description["range_count"], 2);
        assert_eq!(description["sheet_count"], 1);
        assert_eq!(description["tile_count"], 0);
    }

    #[test]
    fn capture_counts_cover_large_sheet_plans_and_reject_impossible_counts() {
        let mut value = json!({"command_id":"capture-1","kind":"capture",
            "sheet_name":"Large","sheet_index":1,"completed":5000,"total":131072});
        assert_eq!(capture_progress(&value).unwrap()["completed"], 5000);
        value["completed"] = json!(131073);
        assert!(capture_progress(&value).is_none());
    }

    #[test]
    fn sweep_sheet_counts_survive_between_commands_and_reject_impossible_totals() {
        let mut telemetry = WorkerTelemetry::new();
        let mut progress = json!({"command_id":"capture-1","sheet_name":"First",
            "sheet_index":1,"completed":1,"total":6,"pass":1,"passes":2});
        telemetry.sample_pane(&json!({"sweep_progress":progress}));
        assert_eq!(
            telemetry.snapshot()["pane_resources"]["sweep_progress"]["completed"],
            1
        );
        telemetry.transition("waiting_for_job", None, "recalculating");
        assert_eq!(
            telemetry.snapshot()["pane_resources"]["sweep_progress"]["completed"],
            1
        );
        progress["command_id"] = json!("capture-2");
        progress["pass"] = json!(2);
        progress["completed"] = json!(4);
        progress["sheet_name"] = json!("Second");
        telemetry.sample_pane(&json!({"sweep_progress":progress}));
        assert_eq!(
            telemetry.snapshot()["pane_resources"]["sweep_progress"]["completed"],
            4
        );
        assert_eq!(
            telemetry.snapshot()["pane_resources"]["sweep_progress"]["total"],
            6
        );
        progress["completed"] = json!(7);
        assert!(sweep_progress(&progress).is_none());
        progress["completed"] = json!(2);
        assert!(sweep_progress(&progress).is_none());
        progress["passes"] = json!(0);
        assert!(sweep_progress(&progress).is_none());
    }

    #[test]
    fn capture_sheet_progress_advances_only_after_a_capture() {
        let mut telemetry = WorkerTelemetry::new();
        let sample = |completed| {
            json!({"capture_progress": {"command_id":"000002",
            "kind":"capture","sheet_index":6,"sheet_name":"46331-01",
            "completed":completed,"total":4,"updated_unix_ms":123}})
        };
        telemetry.sample_pane(&sample(0));
        let started = telemetry.snapshot();
        assert_eq!(
            started["pane_resources"]["capture_progress"]["sheet_name"],
            "46331-01"
        );
        telemetry.last_progress = Some("unchanged".to_owned());
        telemetry.sample_pane(&sample(0));
        assert_eq!(telemetry.snapshot()["last_progress_at"], "unchanged");
        telemetry.sample_pane(&sample(1));
        assert_eq!(
            telemetry.snapshot()["pane_resources"]["capture_progress"]["completed"],
            1
        );
        assert!(
            capture_progress(&json!({"command_id":"000002","kind":"capture",
            "sheet_index":6,"sheet_name":"46331-01","completed":5,"total":4}))
            .is_none()
        );
    }

    #[test]
    fn pane_timings_are_bounded_measurements_without_invented_progress() {
        let mut telemetry = WorkerTelemetry::new();
        let before = telemetry.snapshot();
        telemetry.sample_pane(&json!({
            "pending_encoded_bytes": 1024,
            "last_command_timing": {
                "command_id": "000003", "kind": "capture_images",
                "execution_ms": 1500.25, "capture_ms": 0,
                "finish_image_ms": -1, "upload_ms": "500",
                "result_attempts": 2, "peak_pending_encoded_bytes": 4096,
                "pipeline_overlap_count": 1, "unknown": {"unbounded": [1, 2, 3]}
            }
        }));
        let after = telemetry.snapshot();
        let timing = &after["pane_resources"]["last_command_timing"];
        assert_eq!(timing["execution_ms"], 1500.25);
        assert_eq!(timing["capture_ms"], 0);
        assert_eq!(timing["result_attempts"], 2);
        assert_eq!(timing["peak_pending_encoded_bytes"], 4096);
        assert_eq!(timing["pipeline_overlap_count"], 1);
        assert_eq!(after["pane_resources"]["pending_encoded_bytes"], 1024);
        assert!(timing.get("finish_image_ms").is_none());
        assert!(timing.get("upload_ms").is_none());
        assert!(timing.get("result_ack_ms").is_none());
        assert!(timing.get("unknown").is_none());
        assert_eq!(after["last_progress_at"], before["last_progress_at"]);
        assert_eq!(after["events"], before["events"]);
    }

    #[test]
    fn discarding_png_buffers_does_not_report_workbook_release() {
        let mut telemetry = WorkerTelemetry::new();
        telemetry.started(&json!({"id":"discard", "kind":"discard_retained"}));
        assert_eq!(telemetry.snapshot()["state"], "releasing_images");
        telemetry.finished(true, &Value::Null);
        assert_eq!(telemetry.snapshot()["state"], "waiting_for_job");
        telemetry.started(&json!({"id":"release", "kind":"release"}));
        assert_eq!(telemetry.snapshot()["state"], "releasing");
    }

    #[test]
    fn pane_timings_require_a_bounded_command_identity() {
        assert!(command_timing(&json!({"execution_ms": 10})).is_none());
        assert!(command_timing(&json!({
            "command_id": "x".repeat(129), "kind": "plan"
        }))
        .is_none());
        assert!(command_timing(&json!({
            "command_id": "000001", "kind": "unexpected"
        }))
        .is_none());
    }
    #[test]
    fn rebuild_stages_survive_heartbeat_filtering_without_inventing_progress() {
        let mut telemetry = WorkerTelemetry::new();
        let before = telemetry.snapshot()["last_progress_at"].clone();
        let progress =
            json!({"command_id":"targeted-2", "stage":"saving_workbook", "updated_unix_ms":123});
        telemetry.sample_pane(&json!({"targeted_progress":progress}));
        assert_eq!(
            telemetry.snapshot()["pane_resources"]["targeted_progress"],
            progress
        );
        assert_eq!(telemetry.snapshot()["last_progress_at"], before);
        assert!(targeted_progress(
            &json!({"command_id":"x", "stage":"unknown", "updated_unix_ms":123})
        )
        .is_none());
    }
}


#[cfg(test)]
mod calculation_progress_tests {
    use super::*;

    #[test]
    fn retains_only_bounded_calculation_facts_for_waiting_stage() {
        let facts = json!({"calculation_state":"Pending", "observation_count":42,
            "calculation_elapsed_ms":12000, "last_sync_ms":50, "max_sync_ms":9000});
        let source = json!({"command_id":"targeted-3", "stage":"rebuild_waiting_for_calculation",
            "updated_unix_ms":123, "calculation":facts});
        assert_eq!(targeted_progress(&source).unwrap()["calculation"], facts);
        let mut unexpected = source.clone();
        unexpected["calculation"]["extra"] = json!("discard");
        assert_eq!(targeted_progress(&unexpected).unwrap()["calculation"], facts);
        let mut saving = source.clone();
        saving["stage"] = json!("saving_workbook");
        assert!(targeted_progress(&saving).unwrap().get("calculation").is_none());
        for (field, invalid) in [
            ("calculation_state", json!("x".repeat(33))),
            ("observation_count", json!(0)),
            ("calculation_elapsed_ms", json!(-1)),
            ("last_sync_ms", json!(10000)),
            ("max_sync_ms", json!("9000")),
        ] {
            let mut altered = source.clone();
            altered["calculation"][field] = invalid;
            let retained = targeted_progress(&altered).unwrap();
            assert!(retained.get("calculation").is_none(), "{field}");
            assert_eq!(retained["stage"], source["stage"]);
        }
    }
}

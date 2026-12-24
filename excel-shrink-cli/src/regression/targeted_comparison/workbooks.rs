//! Working copies and explicit lifecycle operations for the Excel sessions.
use super::host::ExcelHost;
use super::telemetry::{LaneId, Lifecycle, Phase, StepStatus};
use super::{Args, Comparison, WorkingPaths};
use crate::native_process::process_alive;
use anyhow::{ensure, Context, Result};
use std::{fs, time::Duration};

impl WorkingPaths {
    /// Validate inputs and create isolated copies before any Excel process starts.
    pub(super) fn prepare(args: &Args) -> Result<Self> {
        ensure!(
            !args.output.exists(),
            "Output directory already exists: {}",
            args.output.display()
        );
        ensure!(
            args.original.is_file() && args.default.is_file(),
            "Both XLSX inputs must exist"
        );
        fs::create_dir_all(&args.output)?;
        let paths = WorkingPaths {
            original: args.output.join("original.xlsx"),
            default: args.output.join("default.xlsx"),
        };
        fs::copy(&args.original, &paths.original).context("Copy original")?;
        fs::copy(&args.default, &paths.default).context("Copy shrink result")?;
        Ok(paths)
    }

    /// Preserve each workbook's state immediately before Excel saves its copy.
    pub(super) fn preserve_before_save(&self) -> Result<Self> {
        let original = self.original.with_extension("before-save.xlsx");
        let default = self.default.with_extension("before-save.xlsx");
        fs::copy(&self.original, &original)?;
        fs::copy(&self.default, &default)?;
        Ok(Self { original, default })
    }
}

impl Comparison<'_> {
    /// Start the command host once for all workbook lifecycles.
    pub(super) fn start_excel_host(&mut self) -> Result<()> {
        self.excel = Some(ExcelHost::start(
            self.args.host_script.as_deref(),
            Duration::from_secs(self.args.operation_timeout_seconds),
        )?);
        Ok(())
    }

    /// Submit both independent inputs before waiting for either readiness response.
    pub(super) fn open_input_workbooks(&mut self, include_default: bool) -> Result<()> {
        let mut jobs = vec![(LaneId::O, self.paths.original.clone())];
        if include_default {
            jobs.push((LaneId::SD, self.paths.default.clone()));
        }
        self.telemetry.update(|state| {
            for (id, _) in &jobs {
                state.step(*id, Phase::Open, StepStatus::Running);
                state.lane(*id).lifecycle = Lifecycle::Opening;
            }
        })?;
        let opened = self
            .excel
            .as_mut()
            .context("Excel host not started")?
            .open_workbooks(&jobs, &self.telemetry)?;
        for ((id, _), result) in jobs.iter().zip(opened) {
            self.report.excel_pids.insert(id.key().into(), result.pid);
            self.report.capture_preparation.insert(id.key().into(), result.preparation);
            self.telemetry.update(|state| {
                state.lane(*id).lifecycle = Lifecycle::Open;
                state.step(*id, Phase::Open, StepStatus::Done);
            })?;
        }
        for (id, _) in &jobs {
            self.record_native_worksheet_inventory(*id)?;
        }
        Ok(())
    }

    /// Publish opening, record the confirmed PID, and publish readiness in order.
    pub(super) fn open_workbook(&mut self, id: LaneId) -> Result<()> {
        let path = match id {
            LaneId::O => &self.paths.original,
            LaneId::SD => &self.paths.default,
            LaneId::OR | LaneId::SDR | LaneId::CPR => {
                anyhow::bail!("Rebuilt copies use staged workflow opening")
            }
            LaneId::CP => self
                .performance
                .path
                .as_ref()
                .context("Check Performance copy missing")?,
        };
        self.telemetry.update(|state| {
            state.step(id, Phase::Open, StepStatus::Running);
            state.lane(id).lifecycle = Lifecycle::Opening;
        })?;
        let opened = self
            .excel
            .as_mut()
            .context("Excel host not started")?
            .open_workbook(id, path, &self.telemetry)?;
        self.report.excel_pids.insert(id.key().into(), opened.pid);
        self.report.capture_preparation.insert(id.key().into(), opened.preparation);
        self.telemetry.update(|state| {
            state.lane(id).lifecycle = Lifecycle::Open;
            state.step(id, Phase::Open, StepStatus::Done);
        })?;
        self.record_native_worksheet_inventory(id)?;
        Ok(())
    }

    /// Keep a native observation separate from XML declarations and pixel coverage.
    fn record_native_worksheet_inventory(&mut self, lane: LaneId) -> Result<()> {
        let inventory = self
            .excel
            .as_mut()
            .context("Excel host not started")?
            .worksheet_inventory(lane, &self.telemetry)?;
        if let Some(view) = &self.report.observation_view {
            view.verify_native_inventory(&inventory)?;
        }
        let pid = self
            .report
            .excel_pids
            .get(lane.key())
            .context("Opened Excel PID missing")?;
        self.report.native_worksheet_inventories.insert(
            lane.key().into(),
            serde_json::json!({
                "excel_pid":pid, "stage":"after_open_before_save", "inventory":inventory,
            }),
        );
        Ok(())
    }

    /// Save Original before Default, preserving the existing event ordering.
    pub(super) fn save_workbooks(&mut self, include_default: bool) -> Result<()> {
        for id in [LaneId::O, LaneId::SD]
            .into_iter()
            .filter(|id| *id == LaneId::O || include_default)
        {
            self.telemetry
                .update(|state| state.step(id, Phase::Save, StepStatus::Running))?;
            self.excel
                .as_mut()
                .context("Excel host not started")?
                .save_workbook(id, &self.telemetry)?;
            self.telemetry
                .update(|state| state.step(id, Phase::Save, StepStatus::Done))?;
        }
        Ok(())
    }

    /// Publish one rebuild's actual start and successful completion.
    pub(super) fn rebuild(&mut self, id: LaneId) -> Result<()> {
        self.telemetry
            .update(|state| state.step(id, Phase::Recalculate, StepStatus::Running))?;
        self.excel
            .as_mut()
            .context("Excel host not started")?
            .recalculate_workbook(id, &self.telemetry)?;
        self.telemetry
            .update(|state| state.step(id, Phase::Recalculate, StepStatus::Done))
    }

    /// Mark a workbook closed only after the host confirms its process exit.
    pub(super) fn close_workbook(&mut self, id: LaneId) -> Result<()> {
        self.telemetry.update(|state| {
            state.lane(id).lifecycle = Lifecycle::Closing;
            state.step(id, Phase::Close, StepStatus::Running);
        })?;
        self.excel
            .as_mut()
            .context("Excel host not started")?
            .close_workbook(id, &self.telemetry)?;
        self.telemetry.update(|state| {
            let lane = state.lane(id);
            lane.lifecycle = Lifecycle::Closed;
            lane.process_alive = Some(false);
            lane.closed_at = Some(chrono::Utc::now().timestamp_millis());
            state.step(id, Phase::Close, StepStatus::Done);
        })?;
        Ok(())
    }

    /// Release the owned host job and retain the existing bounded exit wait.
    pub(super) fn release_excel_and_wait_for_exit(&mut self) -> Result<()> {
        self.excel.take();
        let identities = self.telemetry.owned_processes()?;
        let deadline = std::time::Instant::now() + Duration::from_secs(3);
        while identities
            .iter()
            .any(|(pid, started)| process_alive(i64::from(*pid), *started) != Some(false))
            && std::time::Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_millis(50));
        }
        Ok(())
    }
}

#[cfg(test)]
mod scratch_storage_tests {
    use super::*;
    use clap::Parser;
    use std::{ffi::OsString, io::Write, path::{Path, PathBuf}};

    fn workbook(path: &Path, value: u8) -> Result<()> {
        let mut archive = zip::ZipWriter::new(fs::File::create(path)?);
        for (name, contents) in [
            ("xl/workbook.xml", r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Data" sheetId="1" r:id="rId1"/></sheets></workbook>"#.to_owned()),
            ("xl/_rels/workbook.xml.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#.to_owned()),
            ("xl/worksheets/sheet1.xml", format!(r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1"><v>{value}</v></c></row></sheetData></worksheet>"#)),
        ] {
            archive.start_file(name, zip::write::FileOptions::default())?;
            archive.write_all(contents.as_bytes())?;
        }
        archive.finish()?;
        Ok(())
    }

    fn arguments(input: &Path, output: &Path, scratch: Option<&Path>) -> Result<Args> {
        let mut values = vec![
            OsString::from("targeted-compare"), OsString::from("--original"), input.as_os_str().to_os_string(),
            OsString::from("--default"), input.as_os_str().to_os_string(), OsString::from("--output"), output.as_os_str().to_os_string(),
            OsString::from("--skip-check-performance"),
        ];
        if let Some(scratch) = scratch {
            values.extend([OsString::from("--xml-scratch-root"), scratch.as_os_str().to_os_string()]);
        }
        Ok(Args::try_parse_from(values)?)
    }

    fn records(directory: &Path) -> Result<Vec<PathBuf>> {
        Ok(fs::read_dir(directory)?
            .map(|entry| entry.map(|entry| entry.path()))
            .collect::<std::io::Result<Vec<_>>>()?
            .into_iter()
            .filter(|path| path.file_name().is_some_and(|name| name != "keep.bin"))
            .collect())
    }

    #[test]
    fn external_scratch_isolated_between_comparisons_and_default_unchanged() -> Result<()> {
        let root = std::env::temp_dir().join(format!("external-cell-scratch-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root)?;
        let input = root.join("before.xlsx");
        let changed = root.join("after.xlsx");
        workbook(&input, 7)?;
        workbook(&changed, 8)?;
        let scratch = root.join("external cell records");
        fs::create_dir(&scratch)?;
        fs::write(scratch.join("keep.bin"), b"unrelated caller data")?;

        let default_args = arguments(&input, &root.join("default-output"), None)?;
        let mut default_comparison = Comparison::prepare(&default_args)?;
        let default_snapshot = default_comparison.snapshots.read(&input)?;
        assert_eq!(records(&default_args.output.join("xml-scratch"))?.len(), 1);
        assert!(records(&scratch)?.is_empty());

        let first_args = arguments(&input, &root.join("first-output"), Some(&scratch))?;
        let second_args = arguments(&input, &root.join("second-output"), Some(&scratch))?;
        let mut first = Comparison::prepare(&first_args)?;
        let mut second = Comparison::prepare(&second_args)?;
        let first_snapshot = first.snapshots.read(&input)?;
        let second_snapshot = second.snapshots.read(&input)?;
        assert_eq!(records(&scratch)?.len(), 2);
        assert!(!first_args.output.join("xml-scratch").exists());
        assert!(!second_args.output.join("xml-scratch").exists());

        drop((first_snapshot, first));
        assert_eq!(records(&scratch)?.len(), 1);
        let after = second.snapshots.read(&changed)?;
        let (changes, _) = second_snapshot.content_changes(&after)?;
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].location, "cell:A1");
        assert_ne!(changes[0].before, changes[0].after);
        drop((second_snapshot, after, second, default_snapshot, default_comparison));
        assert!(records(&scratch)?.is_empty());
        assert_eq!(fs::read(scratch.join("keep.bin"))?, b"unrelated caller data");
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn invalid_external_scratch_preserves_the_file_and_does_not_fall_back() -> Result<()> {
        let root = std::env::temp_dir().join(format!("invalid-cell-scratch-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root)?;
        let input = root.join("input.xlsx");
        workbook(&input, 7)?;
        let scratch = root.join("caller-file.bin");
        fs::write(&scratch, b"caller data must survive")?;
        let args = arguments(&input, &root.join("output"), Some(&scratch))?;
        let mut comparison = Comparison::prepare(&args)?;
        assert!(comparison.snapshots.read(&input).is_err());
        assert_eq!(fs::read(&scratch)?, b"caller data must survive");
        assert!(!args.output.join("xml-scratch").exists());
        drop(comparison);
        fs::remove_dir_all(root)?;
        Ok(())
    }
}

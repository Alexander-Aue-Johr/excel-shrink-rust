//! Select one complete closed drawing family, preserving conservative fallbacks.
use super::super::{content_bounds::Rectangle, ole_metadata, reference_objects};
use anyhow::{bail, ensure, Result};
use serde_json::Value;
use std::path::Path;

#[derive(Default)]
pub(super) struct Frames {
    pub lines: Vec<ole_metadata::LineFrame>,
    pub icons: Vec<ole_metadata::PreviewFrame>,
    pub embedded_content: Vec<ole_metadata::PreviewFrame>,
    pub notes: Vec<ole_metadata::NoteFrame>,
    pub pictures: Vec<ole_metadata::PictureFrame>,
    pub mixed_static: Vec<ole_metadata::MixedStaticFrame>,
    pub charts: Vec<ole_metadata::ChartFrame>,
    pub form_buttons: Vec<ole_metadata::FormButtonFrame>,
    pub selection_controls: Option<ole_metadata::SelectionControlPackage>,
    pub mixed_button_notes: Option<ole_metadata::ExternalButtonNotePackage>,
}

impl Frames {
    pub fn read(path: &Path, sheet: &str) -> Result<Self> {
        let mut reasons = Vec::new();
        match ole_metadata::chart_frames(path, sheet) {
            Ok(charts) => return Ok(Self { charts, ..Self::default() }),
            Err(error) => reasons.push(format!("Chart frames: {error:#}")),
        }
        match ole_metadata::form_button_frames(path, sheet) {
            Ok(form_buttons) => return Ok(Self { form_buttons, ..Self::default() }),
            Err(error) => reasons.push(format!("Form buttons: {error:#}")),
        }
        match ole_metadata::read_external_button_note_package(path, sheet) {
            Ok(package) => return Ok(Self { mixed_button_notes: Some(package), ..Self::default() }),
            Err(error) => reasons.push(format!("Mixed buttons and notes: {error:#}")),
        }
        match ole_metadata::selection_control_package(path, sheet) {
            Ok(selection_controls) => return Ok(Self { selection_controls: Some(selection_controls), ..Self::default() }),
            Err(error) => reasons.push(format!("Selection controls: {error:#}")),
        }
        match ole_metadata::line_frames(path, sheet).and_then(|frames| {
            ensure!(!frames.is_empty(), "No closed line objects");
            Ok(frames)
        }) {
            Ok(lines) => {
                return Ok(Self {
                    lines,
                    ..Self::default()
                })
            }
            Err(error) => reasons.push(format!("Lines: {error:#}")),
        }
        match ole_metadata::icon_frames(path, sheet) {
            Ok(icons) => {
                return Ok(Self {
                    icons,
                    ..Self::default()
                })
            }
            Err(error) => reasons.push(format!("PDF icon: {error:#}")),
        }
        match ole_metadata::embedded_content_frames(path, sheet) {
            Ok(embedded_content) => {
                return Ok(Self {
                    embedded_content,
                    ..Self::default()
                })
            }
            Err(error) => reasons.push(format!("Embedded content preview: {error:#}")),
        }
        match ole_metadata::note_frames(path, sheet) {
            Ok(notes) => {
                return Ok(Self {
                    notes,
                    ..Self::default()
                })
            }
            Err(error) => reasons.push(format!("Notes: {error:#}")),
        }
        let pictures = ole_metadata::require_picture_sheet(path, sheet)
            .and_then(|()| ole_metadata::picture_frames(path, sheet))
            .and_then(|pictures| {
                ensure!(!pictures.is_empty(), "No closed picture objects");
                Ok(pictures)
            });
        match pictures {
            Ok(pictures) => return Ok(Self { pictures, ..Self::default() }),
            Err(error) => reasons.push(format!("Pictures: {error:#}")),
        }
        let pictures_and_notes = ole_metadata::mixed_picture_note_frames(path, sheet)
            .and_then(|notes| Ok((notes, ole_metadata::picture_frames(path, sheet)?)));
        match pictures_and_notes {
            Ok((notes, pictures)) => {
                return Ok(Self {
                    notes,
                    pictures,
                    ..Self::default()
                })
            }
            Err(error) => reasons.push(format!("Pictures and notes: {error:#}")),
        }
        match ole_metadata::mixed_static_frames(path, sheet) {
            Ok(mixed_static) => {
                return Ok(Self {
                    mixed_static,
                    ..Self::default()
                })
            }
            Err(error) => reasons.push(format!("Clipped static frames: {error:#}")),
        }
        bail!("{}", reasons.join("; "))
    }

    pub fn required_native_envelope(&self, inventory: &Value, sheet: &str) -> Result<Option<super::Geometry>> {
        if let Some(package) = &self.mixed_button_notes {
            return reference_objects::required_mixed_button_note_envelope(inventory, sheet, package).map(Some);
        }
        if let Some(package) = &self.selection_controls {
            return ole_metadata::required_selection_control_envelope(&inventory["legacy_controls"], package, sheet).map(Some);
        }
        if !self.form_buttons.is_empty() {
            return reference_objects::required_form_button_envelope(inventory, &self.form_buttons).map(Some);
        }
        if !self.charts.is_empty() {
            return reference_objects::required_chart_frame_envelope(inventory, &self.charts);
        }
        if self.mixed_static.is_empty() {
            return Ok(None);
        }
        reference_objects::required_mixed_static_envelope(inventory, &self.mixed_static).map(Some)
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
            && self.icons.is_empty()
            && self.embedded_content.is_empty()
            && self.notes.is_empty()
            && self.pictures.is_empty()
            && self.mixed_static.is_empty()
            && self.charts.is_empty()
            && self.form_buttons.is_empty()
            && self.selection_controls.is_none()
            && self.mixed_button_notes.is_none()
    }

    pub fn needs_explicit_bounds(&self) -> bool {
        !self.icons.is_empty()
            || !self.embedded_content.is_empty()
            || !self.notes.is_empty()
            || !self.pictures.is_empty()
            || !self.mixed_static.is_empty()
            || !self.charts.is_empty()
            || !self.form_buttons.is_empty()
            || self.selection_controls.is_some()
            || self.mixed_button_notes.is_some()
    }

    pub fn has_form_controls(&self) -> bool {
        !self.form_buttons.is_empty() || self.selection_controls.is_some() || self.mixed_button_notes.is_some()
    }

    fn mixed_button_note_extent(&self) -> (u32, u32) {
        let Some(package) = &self.mixed_button_notes else { return (0, 0); };
        let buttons = package.buttons.iter()
            .map(|frame| (frame.vml.anchor_last_row, frame.vml.anchor_last_column));
        let notes = package.notes.iter().map(|frame| (frame.row, frame.column));
        buttons.chain(notes).fold((0, 0), |(bottom, right), (row, column)| (bottom.max(row), right.max(column)))
    }

    fn selection_extent(&self) -> (u32, u32) {
        let Some(package) = &self.selection_controls else { return (0, 0); };
        let drawing_ends = package.metadata.drawing_anchors.iter()
            .map(|anchor| (anchor.to[2] + 1, anchor.to[0] + 1));
        let control_ends = package.metadata.controls.iter()
            .map(|control| (control.vml.anchor[6] + 1, control.vml.anchor[4] + 1));
        drawing_ends.chain(control_ends).fold((0, 0), |(bottom, right), (row, column)| {
            (bottom.max(row), right.max(column))
        })
    }

    pub fn rectangle(&self, bottom_row: u32, right_column: u32) -> Rectangle {
        let (selection_bottom, selection_right) = self.selection_extent();
        let (mixed_bottom, mixed_right) = self.mixed_button_note_extent();
        let bottom = bottom_row.max(selection_bottom).max(mixed_bottom)
            .max(self.form_buttons.iter().map(|frame| frame.vml.anchor_last_row).max().unwrap_or(0))
            .max(self.charts.iter().map(|frame| frame.anchor_last_row).max().unwrap_or(0))
            .max(
                self.icons
                    .iter()
                    .chain(&self.embedded_content)
                    .map(|frame| frame.anchor_last_row)
                    .max()
                    .unwrap_or(0),
            )
            .max(self.notes.iter().map(|frame| frame.row).max().unwrap_or(0))
            .max(
                self.pictures
                    .iter()
                    .map(|frame| frame.anchor_last_row)
                    .max()
                    .unwrap_or(0),
            )
            .max(
                self.mixed_static
                    .iter()
                    .map(|frame| frame.anchor_last_row)
                    .max()
                    .unwrap_or(0),
            );
        let right = right_column.max(selection_right).max(mixed_right)
            .max(self.form_buttons.iter().map(|frame| frame.vml.anchor_last_column).max().unwrap_or(0))
            .max(self.charts.iter().map(|frame| frame.anchor_last_column).max().unwrap_or(0))
            .max(
                self.icons
                    .iter()
                    .chain(&self.embedded_content)
                    .map(|frame| frame.anchor_last_column)
                    .max()
                    .unwrap_or(0),
            )
            .max(
                self.notes
                    .iter()
                    .map(|frame| frame.column)
                    .max()
                    .unwrap_or(0),
            )
            .max(
                self.pictures
                    .iter()
                    .map(|frame| frame.anchor_last_column)
                    .max()
                    .unwrap_or(0),
            )
            .max(
                self.mixed_static
                    .iter()
                    .map(|frame| frame.anchor_last_column)
                    .max()
                    .unwrap_or(0),
            );
        Rectangle {
            top: 1,
            left: 1,
            bottom: bottom.saturating_add(2).min(1_048_576),
            right: if !self.has_form_controls() {
                right.saturating_add(1).min(16_384)
            } else {
                // Preserve foreground text overflow independently of control geometry.
                16_384
            },
        }
    }

    pub fn validate(
        &self,
        inventory: &Value,
        sheet: &str,
        areas: &[super::Geometry],
    ) -> Result<()> {
        if let Some(package) = &self.mixed_button_notes {
            return reference_objects::validate_mixed_button_note_sheet(inventory, sheet, areas, package);
        }
        if let Some(package) = &self.selection_controls {
            return ole_metadata::validate_selection_control_sheet(&inventory["legacy_controls"], package, sheet, areas).map(|_| ());
        }
        if !self.form_buttons.is_empty() {
            return reference_objects::validate_form_button_sheet(inventory, areas, &self.form_buttons);
        }
        if !self.charts.is_empty() {
            return reference_objects::validate_chart_frame_sheet(inventory, areas, &self.charts);
        }
        if !self.mixed_static.is_empty() {
            return reference_objects::validate_mixed_static_sheet(
                inventory,
                areas,
                &self.mixed_static,
            );
        }
        if !self.pictures.is_empty() {
            if self.notes.is_empty() {
                return reference_objects::validate_picture_sheet(
                    inventory, sheet, areas, &self.pictures,
                );
            }
            return reference_objects::validate_picture_note_sheet(
                inventory,
                sheet,
                areas,
                &self.notes,
                &self.pictures,
            );
        }
        if !self.notes.is_empty() {
            return reference_objects::validate_note_sheet(inventory, sheet, areas, &self.notes);
        }
        if !self.embedded_content.is_empty() {
            return reference_objects::validate_preview_sheet(
                inventory,
                areas,
                &self.embedded_content,
            );
        }
        if !self.icons.is_empty() {
            return reference_objects::validate_preview_sheet(inventory, areas, &self.icons);
        }
        reference_objects::validate_line_sheet(inventory, areas, &self.lines)
    }
}

/// Grow only dimensions whose measured extent does not yet contain the objects.
/// The caller remeasures the resulting cells; row/column size is never guessed.
pub(super) fn expand_rectangle(
    rectangle: Rectangle,
    measured: super::Geometry,
    required: super::Geometry,
) -> Option<Rectangle> {
    let bottom = if measured.top + measured.height < required.top + required.height {
        rectangle.bottom.saturating_mul(2).min(1_048_576)
    } else {
        rectangle.bottom
    };
    let right = if measured.left + measured.width < required.left + required.width {
        rectangle.right.saturating_mul(2).min(16_384)
    } else {
        rectangle.right
    };
    if bottom == rectangle.bottom && right == rectangle.right {
        return None;
    }
    Some(Rectangle {
        bottom,
        right,
        ..rectangle
    })
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "Requires hash-bound PLAIN_PICTURE_PLAN mutation controls"]
    fn actual_plain_picture_packages_reject_mixed_features() -> anyhow::Result<()> {
        use super::*;
        use anyhow::Context;
        let plan: Value = serde_json::from_slice(
            &std::fs::read(std::env::var("PLAIN_PICTURE_PLAN")?)?)?;
        let controls = plan["rejected"].as_array().context("Picture rejection controls missing")?;
        assert!(!controls.is_empty());
        for state in controls {
            let path = Path::new(state["source"].as_str().context("Control source missing")?);
            ensure!(deltasieve_engine::reuse::file_sha256(path)? == state["source_sha256"],
                "Picture control changed");
            assert!(Frames::read(path, "Options").is_err(), "{}", state["label"]);
        }
        Ok(())
    }
    #[test]
    #[ignore = "Requires hash-bound PLAIN_PICTURE_PLAN and PLAIN_PICTURE_OUTPUT"]
    fn actual_plain_picture_selection_retains_the_complete_family() -> anyhow::Result<()> {
        use super::*;
        use anyhow::Context;
        let plan: Value = serde_json::from_slice(
            &std::fs::read(std::env::var("PLAIN_PICTURE_PLAN")?)?)?;
        let mut observations = Vec::new();
        for state in plan["states"].as_array().context("Picture states missing")? {
            let path = Path::new(state["source"].as_str().context("Picture source missing")?);
            ensure!(deltasieve_engine::reuse::file_sha256(path)? == state["source_sha256"],
                "Picture source changed");
            let frames = Frames::read(path, "Options")?;
            assert_eq!(frames.pictures.len(), 1);
            assert!(frames.notes.is_empty() && frames.mixed_static.is_empty());
            assert!(!frames.is_empty() && frames.needs_explicit_bounds());
            assert_eq!(frames.pictures[0].name, "Picture 2");
            assert!(ole_metadata::mixed_picture_note_frames(path, "Options").is_err());
            observations.push(serde_json::json!({"lane": state["lane"],
                "pictures": frames.pictures, "notes": frames.notes,
                "native_coverage_qualified": false}));
        }
        std::fs::write(std::env::var("PLAIN_PICTURE_OUTPUT")?,
            serde_json::to_vec_pretty(&observations)?)?;
        Ok(())
    }
    #[test]
    #[ignore = "Requires hash-bound SELECTION_NATIVE_PLAN and SELECTION_STAGED_OUTPUT"]
    fn selection_family_keeps_foreground_width_and_validates_geometry_probes() -> anyhow::Result<()> {
        use super::*;
        use anyhow::Context;
        let plan: Value = serde_json::from_slice(&std::fs::read(std::env::var("SELECTION_NATIVE_PLAN")?)?)?;
        let mut observations = Vec::new();
        for state in plan["states"].as_array().context("Selection native states missing")? {
            let path = Path::new(state["source"].as_str().unwrap());
            let census_path = Path::new(state["census"].as_str().unwrap());
            ensure!(deltasieve_engine::reuse::file_sha256(path)? == state["source_sha256"], "Source changed");
            ensure!(deltasieve_engine::reuse::file_sha256(census_path)? == state["census_sha256"], "Census changed");
            let frames = Frames::read(path, "By Country")?;
            assert!(frames.selection_controls.is_some() && !frames.is_empty() && frames.needs_explicit_bounds());
            let rectangle = frames.rectangle(1, 1);
            assert_eq!((rectangle.top, rectangle.left, rectangle.bottom, rectangle.right), (1, 1, 49, 16_384));
            let census: Value = serde_json::from_slice(&std::fs::read(census_path)?)?;
            let inventory = serde_json::json!({"ok": true, "legacy_controls": census});
            let required = frames.required_native_envelope(&inventory, "By Country")?.context("Native envelope missing")?;
            assert!(required.fits());
            let probe = super::super::Geometry { left: 0.0, top: 0.0, width: 1_000_000.0, height: 1100.0 };
            assert!(!probe.fits());
            frames.validate(&inventory, "By Country", &[probe])?;
            assert!(frames.validate(&inventory, "By Country", &[super::super::Geometry { width: 1.0, ..probe }]).is_err());
            observations.push(serde_json::json!({"lane": state["lane"], "rectangle": rectangle,
                "required_envelope": required, "synthetic_geometry_probe_only": true,
                "probe_exceeds_image_budget": true, "image_capture_authorized": false}));
        }
        std::fs::write(std::env::var("SELECTION_STAGED_OUTPUT")?, serde_json::to_vec_pretty(&observations)?)?;
        Ok(())
    }
    use super::super::Geometry;
    use super::*;

    #[test]
    #[ignore = "Requires hash-bound FORM_NATIVE_OR/SDR reports and FORM_PLAN_PROFILE output"]
    fn retained_form_button_requests_keep_full_width_foreground_rows() -> Result<()> {
        use anyhow::Context;
        use std::{fs, path::PathBuf};
        let mut observations = Vec::new();
        for role in ["OR", "SDR"] {
            let folder = PathBuf::from(std::env::var(format!("FORM_NATIVE_{role}"))?);
            let report_path = folder.join("comparison/reference.json");
            let expected = std::env::var(format!("FORM_NATIVE_{role}_REPORT_SHA256"))?;
            ensure!(deltasieve_engine::reuse::file_sha256(&report_path)? == expected, "Native form plan report identity mismatch");
            let report: Value = serde_json::from_slice(&fs::read(&report_path)?)?;
            let path = folder.join("comparison/original.xlsx");
            let source_sha = deltasieve_engine::reuse::file_sha256(&path)?;
            ensure!(report["original_rebuilt_sha256"] == source_sha, "Native form plan snapshot mismatch");
            let plan = crate::regression::office_plan::build_workbook_visual_plan(&path)?;
            let sheet = plan.sheets.iter().find(|sheet| sheet.sheet == "MainMenu").context("MainMenu plan missing")?;
            let frames = Frames::read(&path, "MainMenu")?;
            assert_eq!(frames.form_buttons.len(), 2);
            let rectangle = frames.rectangle(sheet.bottom_row, sheet.base_right_column);
            assert_eq!((rectangle.top, rectangle.left, rectangle.right), (1, 1, 16_384));
            assert!(rectangle.bottom < 100);
            let inventory = &report["object_coverage"][0]["inventory"];
            let areas = serde_json::from_value::<Vec<super::super::Geometry>>(report["object_coverage"][0]["areas"].clone())?;
            frames.validate(inventory, "MainMenu", &areas)?;
            observations.push(serde_json::json!({"role":role,"source_sha256":source_sha,
                "requested_rectangle":rectangle,"complete_native_objects":2,
                "horizontal_text_context":"entire worksheet width retained"}));
        }
        fs::write(std::env::var("FORM_PLAN_PROFILE")?, serde_json::to_vec_pretty(&observations)?)?;
        Ok(())
    }

    #[test]
    fn expands_only_insufficient_measured_dimensions_and_stops_at_sheet_limits() {
        let start = Rectangle {
            top: 1,
            left: 1,
            bottom: 16,
            right: 10,
        };
        let measured = Geometry {
            left: 0.0,
            top: 0.0,
            width: 800.0,
            height: 300.0,
        };
        let required = Geometry {
            left: 480.0,
            top: 50.0,
            width: 450.0,
            height: 320.0,
        };
        let grown = expand_rectangle(start, measured, required).unwrap();
        assert_eq!((grown.bottom, grown.right), (32, 20));
        let wide = Geometry {
            width: 1200.0,
            ..measured
        };
        let grown = expand_rectangle(start, wide, required).unwrap();
        assert_eq!((grown.bottom, grown.right), (32, 10));
        assert!(expand_rectangle(
            start,
            Geometry {
                width: 1200.0,
                height: 600.0,
                ..measured
            },
            required
        )
        .is_none());
        let maximum = Rectangle {
            bottom: 1_048_576,
            right: 16_384,
            ..start
        };
        assert!(expand_rectangle(maximum, measured, required).is_none());
    }
}


#[cfg(test)]
mod mixed_button_note_tests {
    use super::*;
    use anyhow::Context;
    use crate::regression::targeted_comparison::xml_changes::Snapshot;
    use std::{collections::BTreeSet, fs, path::PathBuf};

    #[test]
    #[ignore = "Requires hash-bound POWER_EAST_CONTROL_PLAN and POWER_EAST_MIXED_STAGED_OUTPUT"]
    fn actual_mixed_frame_bounds_keep_full_width_and_revalidate_metadata() -> Result<()> {
        let plan: Value = serde_json::from_slice(&fs::read(std::env::var("POWER_EAST_CONTROL_PLAN")?)?)?;
        let records = plan["records"].as_array().context("Actual inventory missing")?;
        ensure!(records.len() == 4, "Expected four actual saved states");
        let temp_root = std::env::temp_dir().canonicalize()?;
        let directory = temp_root.join(format!("mixed-staged-bounds-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&directory)?;
        let result = (|| -> Result<Vec<Value>> {
            let mut observations = Vec::new();
            for record in records {
                let path = PathBuf::from(record["source"].as_str().context("Source missing")?);
                let sha = record["sha256"].as_str().context("Source SHA missing")?;
                ensure!(deltasieve_engine::reuse::file_sha256(&path)? == sha, "Actual input changed");
                let sheet = record["sheet"].as_str().context("Worksheet missing")?;
                let frames = Frames::read(&path, sheet)?;
                let package = frames.mixed_button_notes.as_ref().context("Mixed family not selected")?;
                ensure!(frames.form_buttons.is_empty() && frames.notes.is_empty()
                    && frames.selection_controls.is_none() && package.buttons.len() == 2,
                    "Mixed family duplicated into independent incomplete families");
                ensure!(!frames.is_empty() && frames.has_form_controls() && frames.needs_explicit_bounds(),
                    "Mixed object family was not retained");
                let rectangle = frames.rectangle(1, 1);
                ensure!(rectangle.right == 16384 && rectangle.bottom < 1048576
                    && package.notes.iter().all(|note| rectangle.bottom >= note.row),
                    "Mixed planning lost foreground width or indicator rows");
                let qualified = BTreeSet::from([sheet.to_owned()]);
                let raw = Snapshot::read_with_scratch(&path, &directory)?;
                // This manually supplied qualification set tests parser routing only.
                // It is not evidence that a native census or pixel control occurred.
                let bounded = Snapshot::read_with_qualified_form_controls(
                    &path, &directory, &qualified, &qualified, &qualified)?;
                let before = raw.sheets.get(sheet).context("Raw worksheet missing")?;
                let after = bounded.sheets.get(sheet).context("Bounded worksheet missing")?;
                let bounds = after.visual_bounds.context("Mixed bounded extent missing")?;
                ensure!(after.right == 16384 && bounds.right == 16384
                    && !after.width_only_column_tail_excluded && after.bottom < 1048576,
                    "Mixed control routing narrowed foreground width or retained full-grid fallback");
                observations.push(serde_json::json!({"source_sha256":sha,"requested":rectangle,
                    "raw_bottom":before.bottom,"bounded_bottom":after.bottom,"bounds":bounds,
                    "synthetic_qualification_routing_only":true,"native_renderer_qualification":false}));
            }
            Ok(observations)
        })();
        let resolved = directory.canonicalize()?;
        ensure!(resolved.starts_with(&temp_root) && resolved.parent() == Some(temp_root.as_path()),
            "Scratch cleanup escaped owned temp directory");
        fs::remove_dir_all(&resolved)?;
        fs::write(std::env::var("POWER_EAST_MIXED_STAGED_OUTPUT")?, serde_json::to_vec_pretty(&result?)?)?;
        Ok(())
    }
}

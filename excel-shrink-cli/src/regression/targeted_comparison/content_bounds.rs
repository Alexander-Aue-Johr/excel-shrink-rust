//! Restrict cell captures to real content retained across all comparison states.
use super::{
    conditional_formatting::cell_address, evidence::padded_range, xml_changes::Snapshot, Candidate,
};
use anyhow::{Context, Result};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// One-based inclusive coordinates for content and potentially visible formatting.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub(super) struct Rectangle {
    pub(super) top: u32,
    pub(super) left: u32,
    pub(super) bottom: u32,
    pub(super) right: u32,
}

impl Rectangle {
    pub(super) fn parse(address: &str) -> Result<Self> {
        let (start, end) = address.split_once(':').unwrap_or((address, address));
        let (top, left) = cell_address(start).context("Invalid capture start")?;
        let (bottom, right) = cell_address(end).context("Invalid capture end")?;
        anyhow::ensure!(top <= bottom && left <= right, "Reversed capture bounds");
        Ok(Self {
            top,
            left,
            bottom,
            right,
        })
    }

    fn padded(self) -> Self {
        Self {
            top: self.top.saturating_sub(1).max(1),
            left: self.left.saturating_sub(1).max(1),
            bottom: (self.bottom + 1).min(1_048_576),
            right: (self.right + 1).min(16_384),
        }
    }

    /// Preserve context above and beside content without measuring empty trailing rows.
    fn capture_bounds(self) -> Self {
        Self {
            bottom: self.bottom,
            ..self.padded()
        }
    }

    fn intersection(self, other: Self) -> Option<Self> {
        let result = Self {
            top: self.top.max(other.top),
            left: self.left.max(other.left),
            bottom: self.bottom.min(other.bottom),
            right: self.right.min(other.right),
        };
        (result.top <= result.bottom && result.left <= result.right).then_some(result)
    }

    pub(super) fn address(self) -> String {
        fn column(mut value: u32) -> String {
            let mut letters = String::new();
            while value > 0 {
                value -= 1;
                letters.insert(0, (b'A' + (value % 26) as u8) as char);
                value /= 26;
            }
            letters
        }
        format!(
            "{}{}:{}{}",
            column(self.left),
            self.top,
            column(self.right),
            self.bottom
        )
    }

    /// Use the existing CF capture grid; many changed cells in one tile need one image.
    fn capture_tiles(self) -> impl Iterator<Item = Self> {
        use super::{CAPTURE_COLUMNS, CAPTURE_ROWS};
        let first_row = ((self.top - 1) / CAPTURE_ROWS) * CAPTURE_ROWS + 1;
        let first_column = ((self.left - 1) / CAPTURE_COLUMNS) * CAPTURE_COLUMNS + 1;
        (first_row..=self.bottom)
            .step_by(CAPTURE_ROWS as usize)
            .flat_map(move |top| {
                (first_column..=self.right)
                    .step_by(CAPTURE_COLUMNS as usize)
                    .map(move |left| Self {
                        top,
                        left,
                        bottom: (top + CAPTURE_ROWS - 1).min(1_048_576),
                        right: (left + CAPTURE_COLUMNS - 1).min(16_384),
                    })
            })
    }
}

pub(super) fn include(bounds: &mut Option<Rectangle>, row: u32, column: u32) {
    *bounds = Some(match *bounds {
        Some(previous) => Rectangle {
            top: previous.top.min(row),
            left: previous.left.min(column),
            bottom: previous.bottom.max(row),
            right: previous.right.max(column),
        },
        None => Rectangle {
            top: row,
            left: column,
            bottom: row,
            right: column,
        },
    });
}

/// Counts describe selection, never a successful pixel comparison of skipped regions.
#[derive(Serialize)]
pub(super) struct Coverage {
    sheet: String,
    reason: &'static str,
    content_envelope_with_one_cell_margin: Option<Rectangle>,
    requested_candidates: usize,
    skipped_outside_content: usize,
    clipped_to_content: usize,
    selected_capture_regions: usize,
    selected_grid_tiles: usize,
    background_tail_sampling: bool,
    native_white_blank_tail_excluded: bool,
    cf_blank_tail_excluded: bool,
    inactive_list_validation_extensions: bool,
    inactive_standard_list_validations: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    finite_list_validation_capture_areas: Vec<Rectangle>,
    inactive_empty_data_consolidation: bool,
    redundant_inherited_rows: bool,
    unpainted_blank_row_tail_excluded: bool,
    solid_empty_row_tail_excluded: bool,
    width_only_column_tail_excluded: bool,
    inactive_stored_views: bool,
    custom_properties_background_qualified: bool,
    bounded_active_filter: bool,
}

/// Inputs to grid expansion, available even when expansion has not finished.
#[derive(Debug, Serialize)]
pub(super) struct SelectionInput<'a> {
    sheet: &'a str,
    requested_candidates: usize,
    content_envelope_with_one_cell_margin: Option<Rectangle>,
}

#[derive(Default)]
pub(super) struct ContentBounds {
    bounds: BTreeMap<String, Rectangle>,
    background_tail_sampling: BTreeSet<String>,
    native_white_blank_tail_excluded: BTreeSet<String>,
    cf_blank_tail_excluded: BTreeSet<String>,
    inactive_list_validation_extensions: BTreeSet<String>,
    inactive_standard_list_validations: BTreeSet<String>,
    finite_list_validation_areas: BTreeMap<String, Vec<Rectangle>>,
    inactive_empty_data_consolidation: BTreeSet<String>,
    redundant_inherited_rows: BTreeSet<String>,
    unpainted_blank_row_tail_excluded: BTreeSet<String>,
    solid_empty_row_tail_excluded: BTreeSet<String>,
    width_only_column_tail_excluded: BTreeSet<String>,
    inactive_stored_views: BTreeSet<String>,
    custom_properties_background_qualified: BTreeSet<String>,
    bounded_active_filters: BTreeSet<String>,
}

impl ContentBounds {
    pub fn selection_inputs<'a>(
        &'a self,
        requested: &'a BTreeSet<Candidate>,
    ) -> Vec<SelectionInput<'a>> {
        let mut counts = BTreeMap::new();
        for candidate in requested {
            *counts.entry(candidate.sheet.as_str()).or_insert(0) += 1;
        }
        for (sheet, areas) in &self.finite_list_validation_areas {
            *counts.entry(sheet.as_str()).or_insert(0) += areas.len();
        }
        counts
            .into_iter()
            .map(|(sheet, requested_candidates)| SelectionInput {
                sheet,
                requested_candidates,
                content_envelope_with_one_cell_margin: self
                    .bounds
                    .get(sheet)
                    .copied()
                    .map(Rectangle::capture_bounds),
            })
            .collect()
    }

    /// Expose the unpadded visible-content envelope to layout candidate selection.
    pub fn envelope(&self, sheet: &str) -> Option<Rectangle> {
        self.bounds.get(sheet).copied()
    }
    /// Account for both the candidate's neighborhood and the content margin before allocating a change.
    pub fn intersects_cell(&self, sheet: &str, row: u32, column: u32) -> bool {
        self.bounds.get(sheet).is_some_and(|bounds| {
            Rectangle {
                top: row,
                bottom: row,
                left: column,
                right: column,
            }
            .padded()
            .intersection(bounds.padded())
            .is_some()
        })
    }
    /// Include raw originals as well as saved/rebuilt variants: deleted real data stays covered.
    pub fn include(&mut self, snapshot: &Snapshot) {
        for (name, sheet) in &snapshot.sheets {
            if sheet.background_tail_sampling {
                self.background_tail_sampling.insert(name.clone());
            }
            if sheet.cf_blank_tail_excluded {
                self.cf_blank_tail_excluded.insert(name.clone());
            }
            if sheet.native_white_blank_tail_excluded {
                self.native_white_blank_tail_excluded.insert(name.clone());
            }
            if sheet.inactive_list_validation_extensions {
                self.inactive_list_validation_extensions.insert(name.clone());
            }
            if sheet.inactive_standard_list_validations {
                self.inactive_standard_list_validations.insert(name.clone());
            }
            if !sheet.finite_list_validation_areas.is_empty() {
                let areas = self.finite_list_validation_areas.entry(name.clone()).or_default();
                for area in &sheet.finite_list_validation_areas {
                    if !areas.contains(area) {
                        areas.push(*area);
                    }
                }
            }
            if sheet.inactive_empty_data_consolidation {
                self.inactive_empty_data_consolidation.insert(name.clone());
            }
            if sheet.redundant_inherited_rows {
                self.redundant_inherited_rows.insert(name.clone());
            }
            if sheet.unpainted_blank_row_tail_excluded {
                self.unpainted_blank_row_tail_excluded.insert(name.clone());
            }
            if sheet.solid_empty_row_tail_excluded {
                self.solid_empty_row_tail_excluded.insert(name.clone());
            }
            if sheet.width_only_column_tail_excluded {
                self.width_only_column_tail_excluded.insert(name.clone());
            }
            if sheet.inactive_stored_views {
                self.inactive_stored_views.insert(name.clone());
            }
            if sheet.custom_properties_background_qualified {
                self.custom_properties_background_qualified.insert(name.clone());
            }
            if sheet.bounded_active_filter {
                self.bounded_active_filters.insert(name.clone());
            }
            for bounds in [sheet.cells.content_bounds(), sheet.visual_bounds]
                .into_iter()
                .flatten()
                .chain(sheet.finite_list_validation_areas.iter().copied())
            {
                self.bounds
                    .entry(name.clone())
                    .and_modify(|previous| {
                        previous.top = previous.top.min(bounds.top);
                        previous.left = previous.left.min(bounds.left);
                        previous.bottom = previous.bottom.max(bounds.bottom);
                        previous.right = previous.right.max(bounds.right);
                    })
                    .or_insert(bounds);
            }
        }
    }

    /// The unpadded content intersection anchors comparison of extra blank edge cells.
    pub fn core_range(&self, candidate: &Candidate) -> Result<Option<String>> {
        let rectangle = Rectangle::parse(&candidate.cell)?;
        Ok(self
            .bounds
            .get(&candidate.sheet)
            .and_then(|bounds| bounds.intersection(rectangle))
            .map(Rectangle::address))
    }

    /// Heights above and within visible content affect its position. Context margin rows
    /// below content may change height without creating a visual regression candidate.
    pub fn last_relevant_row(&self, sheet: &str) -> u32 {
        self.bounds.get(sheet).map_or(0, |bounds| bounds.bottom)
    }

    fn coverage(&self, sheet: &str, bounds: Option<Rectangle>) -> Coverage {
        Coverage {
            sheet: sheet.into(),
            reason: "outside-content-envelope",
            content_envelope_with_one_cell_margin: bounds,
            requested_candidates: 0,
            skipped_outside_content: 0,
            clipped_to_content: 0,
            selected_capture_regions: 0,
            selected_grid_tiles: 0,
            background_tail_sampling: self.background_tail_sampling.contains(sheet),
            native_white_blank_tail_excluded: self.native_white_blank_tail_excluded.contains(sheet),
            cf_blank_tail_excluded: self.cf_blank_tail_excluded.contains(sheet),
            inactive_list_validation_extensions: self.inactive_list_validation_extensions.contains(sheet),
            inactive_standard_list_validations: self.inactive_standard_list_validations.contains(sheet),
            finite_list_validation_capture_areas: self.finite_list_validation_areas
                .get(sheet).cloned().unwrap_or_default(),
            inactive_empty_data_consolidation: self.inactive_empty_data_consolidation.contains(sheet),
            redundant_inherited_rows: self.redundant_inherited_rows.contains(sheet),
            unpainted_blank_row_tail_excluded: self.unpainted_blank_row_tail_excluded.contains(sheet),
            solid_empty_row_tail_excluded: self.solid_empty_row_tail_excluded.contains(sheet),
            width_only_column_tail_excluded: self.width_only_column_tail_excluded.contains(sheet),
            inactive_stored_views: self.inactive_stored_views.contains(sheet),
            custom_properties_background_qualified: self.custom_properties_background_qualified.contains(sheet),
            bounded_active_filter: self.bounded_active_filters.contains(sheet),
        }
    }

    /// Recompute after late discoveries; retained workbooks backfill newly eligible evidence.
    pub fn select(
        &self,
        requested: &BTreeSet<Candidate>,
    ) -> Result<(BTreeSet<Candidate>, Vec<Coverage>)> {
        let mut selected = BTreeSet::new();
        let mut coverage = BTreeMap::new();
        let mut whole_sheets = BTreeSet::new();
        let worksheet = Rectangle {
            top: 1,
            left: 1,
            bottom: 1_048_576,
            right: 16_384,
        };
        // Active prompt-free lists remain explicit image obligations, even if
        // their XML is unchanged and no other candidate requests that area.
        let validation_requests: Vec<_> = self.finite_list_validation_areas.iter()
            .flat_map(|(sheet, areas)| areas.iter().map(|area| Candidate {
                sheet: sheet.clone(), cell: area.address(),
            }))
            .collect();
        for candidate in requested.iter().chain(validation_requests.iter()) {
            let bounds = self
                .bounds
                .get(&candidate.sheet)
                .copied()
                .map(Rectangle::capture_bounds);
            let entry = coverage
                .entry(candidate.sheet.clone())
                .or_insert_with(|| self.coverage(&candidate.sheet, bounds));
            entry.requested_candidates += 1;
            let region = Rectangle::parse(&padded_range(&candidate.cell)?)?;
            let Some(clipped) = bounds.and_then(|bounds| region.intersection(bounds)) else {
                entry.skipped_outside_content += 1;
                continue;
            };
            entry.clipped_to_content += usize::from(region != clipped);
            if whole_sheets.contains(candidate.sheet.as_str()) {
                continue;
            }
            if clipped == worksheet {
                // The next planner coalesces these tiles back into this rectangle.
                // Preserve that union without allocating millions of temporary keys.
                selected.retain(|previous: &Candidate| previous.sheet != candidate.sheet);
                selected.insert(Candidate {
                    sheet: candidate.sheet.clone(),
                    cell: worksheet.address(),
                });
                whole_sheets.insert(candidate.sheet.as_str());
                entry.selected_capture_regions = 1;
                entry.selected_grid_tiles = ((worksheet.bottom / super::CAPTURE_ROWS)
                    * (worksheet.right / super::CAPTURE_COLUMNS))
                    as usize;
                continue;
            }
            for tile in clipped.capture_tiles() {
                let tile = tile
                    .intersection(bounds.expect("clipped region has content bounds"))
                    .expect("tile overlaps content");
                if selected.insert(Candidate {
                    sheet: candidate.sheet.clone(),
                    cell: tile.address(),
                }) {
                    entry.selected_capture_regions += 1;
                    entry.selected_grid_tiles += 1;
                }
            }
        }
        for sheet in self.inactive_stored_views.union(&self.bounded_active_filters) {
            coverage.entry(sheet.clone()).or_insert_with(|| {
                let bounds = self.bounds.get(sheet).copied().map(Rectangle::capture_bounds);
                let mut entry = self.coverage(sheet, bounds);
                entry.reason = if entry.inactive_stored_views {
                    "stored-alternate-view-metadata"
                } else {
                    "bounded-active-filter"
                };
                entry
            });
        }
        // A deterministic tail proof can remove the last candidate. Keep its
        // explanation visible without inventing a capture or pixel observation.
        for sheet in &self.solid_empty_row_tail_excluded {
            coverage.entry(sheet.clone()).or_insert_with(|| {
                let bounds = self.bounds.get(sheet).copied().map(Rectangle::capture_bounds);
                let mut entry = self.coverage(sheet, bounds);
                entry.reason = "solid-empty-background-tail-no-capture-candidate";
                entry
            });
        }
        Ok((selected, coverage.into_values().collect()))
    }
}

/// Keep internal grid accounting separate from the final image partition.
pub(super) fn record_partition(coverage: &mut [Coverage], candidates: &BTreeSet<Candidate>) {
    for sheet in coverage {
        sheet.selected_capture_regions =
            candidates.iter().filter(|c| c.sheet == sheet.sheet).count();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds(address: &str) -> Result<ContentBounds> {
        Ok(ContentBounds {
            bounds: BTreeMap::from([("Data".into(), Rectangle::parse(address)?)]),
            ..Default::default()
        })
    }

    #[test]
    fn coverage_reports_empty_consolidation_qualification() -> Result<()> {
        let snapshot = Snapshot {
            sheets: BTreeMap::from([("Data".into(), super::super::xml_changes::Sheet {
                visual_bounds: Some(Rectangle::parse("A1:D20")?),
                inactive_empty_data_consolidation: true,
                ..Default::default()
            })]),
            context: String::new(),
            layout_context: String::new(),
            stylesheet_editor_metadata: Vec::new(),
            cf_context: String::new(),
            sheet_names: None,
            defined_names: None,
        };
        let mut content = ContentBounds::default();
        content.include(&snapshot);
        let (_, coverage) = content.select(&BTreeSet::from([Candidate {
            sheet: "Data".into(), cell: "A1:D1048576".into(),
        }]))?;
        let json = serde_json::to_value(&coverage)?;
        assert_eq!(json[0]["inactive_empty_data_consolidation"], true);
        assert!(coverage[0].clipped_to_content > 0);
        Ok(())
    }

    #[test]
    fn finite_list_obligations_survive_unchanged_inputs_and_union_across_states() -> Result<()> {
        let mut content = ContentBounds::default();
        for area in ["B2:B20", "D4:D30", "B2:B20"] {
            let snapshot = Snapshot {
                sheets: BTreeMap::from([("Data".into(), super::super::xml_changes::Sheet {
                    visual_bounds: Some(Rectangle::parse("A1:C3")?),
                    finite_list_validation_areas: vec![Rectangle::parse(area)?],
                    ..Default::default()
                })]),
                context: String::new(), layout_context: String::new(),
                stylesheet_editor_metadata: Vec::new(), cf_context: String::new(),
                sheet_names: None, defined_names: None,
            };
            content.include(&snapshot);
        }
        let requested = BTreeSet::new();
        let inputs = content.selection_inputs(&requested);
        assert_eq!(inputs[0].requested_candidates, 2);
        let (selected, coverage) = content.select(&requested)?;
        assert!(!selected.is_empty());
        assert_eq!(coverage[0].finite_list_validation_capture_areas.len(), 2);
        assert!(!coverage[0].inactive_standard_list_validations);
        assert!(!coverage[0].inactive_list_validation_extensions);
        assert_eq!(coverage[0].requested_candidates, 2);
        for cell in ["B2", "B20", "D4", "D30"] {
            let cell = Rectangle::parse(cell)?;
            assert!(selected.iter().any(|candidate| {
                Rectangle::parse(&candidate.cell).unwrap().intersection(cell) == Some(cell)
            }));
        }
        assert_eq!(content.select(&requested)?.0, selected);
        Ok(())
    }

    #[test]
    fn empty_solid_tail_proof_is_reported_without_claiming_pixel_coverage() -> Result<()> {
        let mut content = bounds("A1:C3")?;
        content.solid_empty_row_tail_excluded.insert("Data".into());
        let (selected, coverage) = content.select(&BTreeSet::new())?;
        assert!(selected.is_empty());
        assert_eq!(coverage.len(), 1);
        assert_eq!(coverage[0].reason, "solid-empty-background-tail-no-capture-candidate");
        assert!(coverage[0].solid_empty_row_tail_excluded);
        assert_eq!(coverage[0].requested_candidates, 0);
        assert_eq!(coverage[0].selected_capture_regions, 0);
        assert_eq!(coverage[0].selected_grid_tiles, 0);
        let (_, with_candidate) = content.select(&BTreeSet::from([Candidate {
            sheet: "Data".into(), cell: "A1".into(),
        }]))?;
        assert_eq!(with_candidate.len(), 1);
        assert_eq!(with_candidate[0].reason, "outside-content-envelope");
        assert_eq!(with_candidate[0].requested_candidates, 1);
        assert_eq!(with_candidate[0].selected_capture_regions, 1);
        Ok(())
    }

    #[test]
    fn full_grid_union_does_not_materialize_millions_of_tiles() -> Result<()> {
        let content = bounds("A1:XFD1048576")?;
        let requested = BTreeSet::from([
            Candidate {
                sheet: "Data".into(),
                cell: "A1:A1048576".into(),
            },
            Candidate {
                sheet: "Data".into(),
                cell: "A1:XFD1048576".into(),
            },
            Candidate {
                sheet: "Data".into(),
                cell: "B2".into(),
            },
        ]);
        let (selected, coverage) = content.select(&requested)?;
        assert_eq!(selected.len(), 1);
        assert_eq!(selected.first().unwrap().cell, "A1:XFD1048576");
        assert_eq!(coverage[0].requested_candidates, 3);
        assert_eq!(coverage[0].selected_grid_tiles, 8_388_608);
        assert_eq!(super::super::capture_layout::coalesce(&selected)?, selected);
        Ok(())
    }

    #[test]
    fn stored_view_decisions_remain_reported_without_capture_candidates() -> Result<()> {
        let mut content = bounds("A1:C3")?;
        content.inactive_stored_views.insert("Data".into());
        let (selected, coverage) = content.select(&BTreeSet::new())?;
        assert!(selected.is_empty());
        assert_eq!(coverage.len(), 1);
        assert!(coverage[0].inactive_stored_views);
        assert_eq!(coverage[0].reason, "stored-alternate-view-metadata");
        assert_eq!(coverage[0].selected_capture_regions, 0);
        Ok(())
    }

    #[test]
    fn bounded_filter_decisions_remain_reported_without_capture_candidates() -> Result<()> {
        let mut content = bounds("A1:C13")?;
        content.bounded_active_filters.insert("Data".into());
        let (selected, coverage) = content.select(&BTreeSet::new())?;
        assert!(selected.is_empty());
        assert_eq!(coverage.len(), 1);
        assert!(coverage[0].bounded_active_filter);
        assert_eq!(coverage[0].reason, "bounded-active-filter");
        assert_eq!(coverage[0].selected_capture_regions, 0);
        Ok(())
    }

    #[test]
    fn full_grid_request_is_clipped_before_compaction() -> Result<()> {
        let content = bounds("A1:C3")?;
        let requested = BTreeSet::from([Candidate {
            sheet: "Data".into(),
            cell: "A1:XFD1048576".into(),
        }]);
        let (selected, coverage) = content.select(&requested)?;
        assert_eq!(selected.first().unwrap().cell, "A1:D3");
        assert_eq!(coverage[0].selected_grid_tiles, 1);
        Ok(())
    }

    #[test]
    fn selection_inputs_describe_full_grid_without_expanding_it() -> Result<()> {
        let content = bounds("A1:XFD1048576")?;
        let requested = BTreeSet::from([
            Candidate {
                sheet: "Data".into(),
                cell: "A1:XFD1048576".into(),
            },
            Candidate {
                sheet: "Data".into(),
                cell: "B2".into(),
            },
            Candidate {
                sheet: "Empty".into(),
                cell: "A1".into(),
            },
        ]);
        let summary = content.selection_inputs(&requested);
        assert_eq!(summary.len(), 2);
        assert_eq!(summary[0].sheet, "Data");
        assert_eq!(summary[0].requested_candidates, 2);
        assert_eq!(
            summary[0].content_envelope_with_one_cell_margin,
            Some(Rectangle::parse("A1:XFD1048576")?)
        );
        assert_eq!(summary[1].requested_candidates, 1);
        assert!(summary[1].content_envelope_with_one_cell_margin.is_none());
        assert_eq!(requested.len(), 3);
        Ok(())
    }

    #[test]
    fn captures_and_height_checks_stop_at_the_last_content_row() -> Result<()> {
        let bounds = bounds("B1:XFD83")?;
        assert_eq!(bounds.last_relevant_row("Data"), 83);
        assert_eq!(bounds.last_relevant_row("Missing"), 0);
        let requested = [Candidate {
            sheet: "Data".into(),
            cell: "B83".into(),
        }]
        .into();
        let (selected, _) = bounds.select(&requested)?;
        assert!(selected
            .iter()
            .all(|candidate| { Rectangle::parse(&candidate.cell).unwrap().bottom == 83 }));
        Ok(())
    }

    #[test]
    fn wanderungen_zero_width_region_excludes_only_rows_below_the_union_content() -> Result<()> {
        let requested = BTreeSet::from([Candidate {
            sheet: "Data".into(),
            cell: "IG1:JL85".into(),
        }]);
        for (last_content_row, expected_bottom) in [(84, 84), (96, 96)] {
            let content = bounds(&format!("A1:XFD{last_content_row}"))?;
            let (selected, _) = content.select(&requested)?;
            assert!(!selected.is_empty());
            assert!(selected
                .iter()
                .all(
                    |candidate| Rectangle::parse(&candidate.cell).unwrap().bottom
                        == expected_bottom
                ));
        }
        Ok(())
    }

    #[test]
    fn row_height_candidates_reach_content_starting_far_from_column_a() -> Result<()> {
        let bounds = bounds("T10:W20")?;
        let requested = BTreeSet::from([Candidate {
            sheet: "Data".into(),
            cell: "A12:XFD12".into(),
        }]);
        let (selected, coverage) = bounds.select(&requested)?;
        assert_eq!(
            selected,
            BTreeSet::from([Candidate {
                sheet: "Data".into(),
                cell: "S9:X20".into()
            }])
        );
        assert_eq!(coverage[0].skipped_outside_content, 0);
        Ok(())
    }

    #[test]
    fn dense_changes_share_tiles_without_dropping_grid_boundary_neighbors() -> Result<()> {
        let bounds = bounds("A1:Z1000")?;
        let requested = BTreeSet::from([Candidate {
            sheet: "Data".into(),
            cell: "P128".into(),
        }]);
        let (selected, _) = bounds.select(&requested)?;
        assert_eq!(
            selected
                .iter()
                .map(|candidate| candidate.cell.as_str())
                .collect::<BTreeSet<_>>(),
            BTreeSet::from(["A1:P128", "A129:P256", "Q1:AA128", "Q129:AA256"])
        );
        let requested = (1..=1000)
            .flat_map(|row| {
                (b'A'..=b'J').map(move |column| Candidate {
                    sheet: "Data".into(),
                    cell: format!("{}{row}", column as char),
                })
            })
            .collect();
        let (selected, _) = bounds.select(&requested)?;
        assert_eq!(selected.len(), 8);
        assert!(selected
            .iter()
            .all(|candidate| Rectangle::parse(&candidate.cell).unwrap().bottom <= 1000));
        Ok(())
    }

    #[test]
    fn deleted_blank_tail_does_not_expand_captures() -> Result<()> {
        let bounds = bounds("C1:F10")?;
        let requested = (1..=100_010)
            .map(|row| Candidate {
                sheet: "Data".into(),
                cell: format!("D{row}"),
            })
            .collect();
        let (selected, coverage) = bounds.select(&requested)?;
        assert_eq!(selected.len(), 1);
        assert_eq!(coverage[0].skipped_outside_content, 99_999);
        assert!(selected
            .iter()
            .all(|candidate| Rectangle::parse(&candidate.cell).unwrap().bottom <= 10));
        Ok(())
    }

    #[test]
    fn rectangles_are_intersected_and_empty_sheets_are_explicitly_skipped() -> Result<()> {
        let bounds = bounds("C5:F10")?;
        let requested = BTreeSet::from([
            Candidate {
                sheet: "Data".into(),
                cell: "A1:Z100000".into(),
            },
            Candidate {
                sheet: "Empty".into(),
                cell: "A1".into(),
            },
        ]);
        let (selected, coverage) = bounds.select(&requested)?;
        assert_eq!(
            selected,
            BTreeSet::from([Candidate {
                sheet: "Data".into(),
                cell: "B4:G10".into()
            }])
        );
        assert_eq!(coverage[0].clipped_to_content, 1);
        assert_eq!(coverage[1].skipped_outside_content, 1);
        Ok(())
    }
}

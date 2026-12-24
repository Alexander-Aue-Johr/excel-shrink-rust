//! Select height checks from actual changes; unchanged fixed rows need no automatic-height scan.
use super::{
    xml_changes::{Sheet, Snapshot},
    Candidate,
};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(super) struct HeightRun {
    pub start_row: u32,
    pub end_row: u32,
    pub height: f64,
}

#[derive(Serialize)]
pub(super) struct HeightDifference {
    start_row: u32,
    end_row: u32,
    before: f64,
    after: f64,
}

#[derive(Serialize)]
pub(super) struct HeightCheck {
    pub left: String,
    pub right: String,
    pub sheet: String,
    pub checked_spans: Vec<(u32, u32)>,
    pub unchanged_fixed_rows: usize,
    pub differences: Vec<HeightDifference>,
    pub complete: bool,
    /// Selection-only normalization backed by complete equal native heights.
    /// Raw XML changes and the original workbook snapshots remain retained.
    pub height_only_row_metadata_exclusions: Vec<u32>,
}

/// Return relevant automatic-height spans, excluding only retained identical fixed definitions.
pub(super) fn selection(
    before: &Snapshot,
    after: &Snapshot,
    sheet: &str,
    last_relevant_row: u32,
) -> Result<(Vec<(u32, u32)>, usize)> {
    let left = before
        .sheets
        .get(sheet)
        .ok_or_else(|| anyhow::anyhow!("Missing sheet {sheet}"))?;
    let right = after
        .sheets
        .get(sheet)
        .ok_or_else(|| anyhow::anyhow!("Missing partner sheet {sheet}"))?;
    ensure!(
        last_relevant_row <= 1_048_576,
        "Invalid height-selection boundary"
    );
    let global = left.columns != right.columns
        || left.defaults != right.defaults
        || before.layout_context != after.layout_context;
    let mut wanted = BTreeSet::new();
    let mut skipped = 0;
    let fixed: BTreeSet<u32> = left
        .rows
        .keys()
        .chain(right.rows.keys())
        .copied()
        .filter(|&row| {
            row <= last_relevant_row
                && left.fixed_height(row).is_some()
                && left.fixed_height(row) == right.fixed_height(row)
                && ["thickTop", "thickBot"].into_iter().all(|attribute| {
                    left.rows.get(&row).and_then(|attrs| attrs.get(attribute))
                        == right.rows.get(&row).and_then(|attrs| attrs.get(attribute))
                })
        })
        .collect();
    if global {
        // Keep all rows above content, including empty rows that move later captures.
        let mut spans = Vec::new();
        let mut start = 1;
        for row in fixed {
            if start < row {
                spans.push((start, row - 1));
            }
            start = row + 1;
            skipped += 1;
        }
        if start <= last_relevant_row {
            spans.push((start, last_relevant_row));
        }
        return Ok((spans, skipped));
    }
    left.cells.changes(&right.cells, |change| {
        wanted.insert(change.coordinate().row);
        Ok(())
    })?;
    for row in left.rows.keys().chain(right.rows.keys()) {
        if left.rows.get(row) != right.rows.get(row) {
            wanted.insert(*row);
        }
    }
    let mut spans: Vec<(u32, u32)> = Vec::new();
    for row in wanted.into_iter().filter(|row| *row <= last_relevant_row) {
        if fixed.contains(&row) {
            skipped += 1;
            continue;
        }
        if let Some(last) = spans.last_mut() {
            if last.1 + 1 == row {
                last.1 = row;
                continue;
            }
        }
        spans.push((row, row));
    }
    Ok((spans, skipped))
}

/// Validate exact span coverage before comparing runs; absent values never mean equality.
pub(super) fn validate(runs: &[HeightRun], spans: &[(u32, u32)]) -> Result<()> {
    let mut index = 0;
    for &(start, end) in spans {
        let mut next = start;
        while index < runs.len() && runs[index].start_row <= end {
            let run = &runs[index];
            ensure!(
                run.start_row == next
                    && run.end_row >= next
                    && run.end_row <= end
                    && run.height.is_finite()
                    && run.height >= 0.,
                "Invalid or incomplete measured height coverage"
            );
            next = run.end_row + 1;
            index += 1;
        }
        ensure!(next == end + 1, "Missing measured height rows");
    }
    ensure!(index == runs.len(), "Unexpected measured height rows");
    Ok(())
}

impl HeightCheck {
    /// Height-only row metadata cannot expand a CF capture after equal native
    /// geometry has been established. Fonts, descent, visibility and inherited
    /// styles remain independent dependencies and must match byte for byte.
    pub(super) fn normalize_equal_height_metadata(&mut self, before: &Sheet, after: &mut Sheet) {
        if !self.complete || !before.value_namespace_supported || !after.value_namespace_supported {
            return;
        }
        let empty = std::collections::BTreeMap::new();
        let rows: BTreeSet<_> = before
            .rows
            .keys()
            .chain(after.rows.keys())
            .copied()
            .collect();
        let mut proven = Vec::new();
        for row in rows {
            let a = before
                .rows
                .get(&row)
                .map(|value| value.as_ref())
                .unwrap_or(&empty);
            let b = after
                .rows
                .get(&row)
                .map(|value| value.as_ref())
                .unwrap_or(&empty);
            if a == b
                || !self
                    .checked_spans
                    .iter()
                    .any(|&(start, end)| start <= row && row <= end)
                || self
                    .differences
                    .iter()
                    .any(|difference| difference.start_row <= row && row <= difference.end_row)
            {
                continue;
            }
            let other_attributes_equal = a
                .iter()
                .filter(|(key, _)| !matches!(key.as_str(), "ht" | "customHeight"))
                .eq(b
                    .iter()
                    .filter(|(key, _)| !matches!(key.as_str(), "ht" | "customHeight")));
            if other_attributes_equal {
                proven.push(row);
            }
        }
        if proven.is_empty() {
            return;
        }
        let rows = std::sync::Arc::make_mut(&mut after.rows);
        for row in proven {
            if let Some(attributes) = before.rows.get(&row) {
                rows.insert(row, attributes.clone());
            } else {
                rows.remove(&row);
            }
            self.height_only_row_metadata_exclusions.push(row);
        }
    }
    /// Height changes above the first content row can move it even when their own cells are clipped.
    pub(super) fn changed_before(&self, row: u32) -> bool {
        self.differences.iter().any(|difference| difference.start_row < row)
    }

    /// Report every changed height run; select boundary images explicitly rather than a million images.
    pub(super) fn compare(
        &mut self,
        before: &[HeightRun],
        after: &[HeightRun],
    ) -> Result<BTreeSet<Candidate>> {
        validate(before, &self.checked_spans)?;
        validate(after, &self.checked_spans)?;
        let (mut i, mut j) = (0, 0);
        let mut candidates = BTreeSet::new();
        while i < before.len() && j < after.len() {
            let a = &before[i];
            let b = &after[j];
            let start = a.start_row.max(b.start_row);
            let end = a.end_row.min(b.end_row);
            if start <= end && a.height != b.height {
                self.differences.push(HeightDifference {
                    start_row: start,
                    end_row: end,
                    before: a.height,
                    after: b.height,
                });
                for row in [start, end, (end + 1).min(1_048_576)] {
                    candidates.insert(Candidate {
                        sheet: self.sheet.clone(),
                        // Row geometry affects content in every column, including sheets starting far from A.
                        cell: format!("A{row}:XFD{row}"),
                    });
                }
            }
            if a.end_row <= b.end_row {
                i += 1;
            }
            if b.end_row <= a.end_row {
                j += 1;
            }
        }
        self.complete = true;
        Ok(candidates)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::BTreeMap, sync::Arc};

    #[test]
    fn equal_native_heights_qualify_only_height_metadata() -> Result<()> {
        let before = Sheet {
            value_namespace_supported: true,
            rows: Arc::new(
                [(
                    2,
                    Arc::new(
                        [
                            ("ht".into(), "15".into()),
                            ("customHeight".into(), "1".into()),
                        ]
                        .into(),
                    ),
                )]
                .into(),
            ),
            ..Default::default()
        };
        let mut after = before.clone();
        Arc::make_mut(&mut after.rows).remove(&2);
        let mut check = HeightCheck {
            left: "OR".into(),
            right: "SDR".into(),
            sheet: "Data".into(),
            checked_spans: vec![(2, 2)],
            unchanged_fixed_rows: 0,
            differences: Vec::new(),
            complete: false,
            height_only_row_metadata_exclusions: Vec::new(),
        };
        let original_after = after.clone();
        check.normalize_equal_height_metadata(&before, &mut after);
        assert_eq!(after.rows, original_after.rows);
        check.compare(
            &[HeightRun {
                start_row: 2,
                end_row: 2,
                height: 15.0,
            }],
            &[HeightRun {
                start_row: 2,
                end_row: 2,
                height: 15.0,
            }],
        )?;
        check.normalize_equal_height_metadata(&before, &mut after);
        assert_eq!(after.rows, before.rows);
        assert_eq!(check.height_only_row_metadata_exclusions, vec![2]);
        assert_ne!(original_after.rows, before.rows);

        for attribute in ["s", "customFormat", "hidden", "x14ac:dyDescent", "thickBot"] {
            let mut partner = original_after.clone();
            Arc::make_mut(&mut partner.rows).insert(
                2,
                Arc::new(
                    [(attribute.into(), "1".into())]
                        .into_iter()
                        .collect::<BTreeMap<_, _>>(),
                ),
            );
            let untouched = partner.rows.clone();
            check.normalize_equal_height_metadata(&before, &mut partner);
            assert_eq!(partner.rows, untouched, "Must retain {attribute}");
        }
        let mut changed = original_after.clone();
        check.differences.push(HeightDifference {
            start_row: 2,
            end_row: 2,
            before: 15.0,
            after: 16.0,
        });
        check.normalize_equal_height_metadata(&before, &mut changed);
        assert_eq!(changed.rows, original_after.rows);
        check.differences.clear();
        check.checked_spans = vec![(3, 3)];
        check.normalize_equal_height_metadata(&before, &mut changed);
        assert_eq!(changed.rows, original_after.rows);
        Ok(())
    }
    #[test]
    fn changed_heights_above_content_keep_its_position_observable() -> Result<()> {
        let mut check = HeightCheck { left: "OR".into(), right: "SDR".into(), sheet: "Data".into(),
            checked_spans: vec![(1, 5)], unchanged_fixed_rows: 0, differences: Vec::new(), complete: false,
            height_only_row_metadata_exclusions: Vec::new() };
        check.compare(
            &[HeightRun { start_row: 1, end_row: 5, height: 15.0 }],
            &[HeightRun { start_row: 1, end_row: 5, height: 16.0 }],
        )?;
        assert!(check.changed_before(10));
        assert!(!check.changed_before(1));
        Ok(())
    }
    #[test]
    fn missing_height_partner_is_not_equal() {
        assert!(validate(&[], &[(1, 100)]).is_err());
    }
    #[test]
    fn fixed_height_requires_both_flag_and_retained_definition() {
        let mut sheet = super::super::xml_changes::Sheet::default();
        std::sync::Arc::make_mut(&mut sheet.rows).insert(
            8,
            std::sync::Arc::new([("ht".into(), "40".into())].into()),
        );
        assert!(sheet.fixed_height(8).is_none());
        std::sync::Arc::make_mut(
            std::sync::Arc::make_mut(&mut sheet.rows).get_mut(&8).unwrap(),
        )
        .insert("customHeight".into(), "1".into());
        assert_eq!(sheet.fixed_height(8), Some(("40", false)));
    }

    fn fixture() -> Snapshot {
        let mut sheet = super::super::xml_changes::Sheet::default();
        std::sync::Arc::make_mut(&mut sheet.rows).insert(
            8,
            std::sync::Arc::new(
                [
                    ("ht".into(), "40".into()),
                    ("customHeight".into(), "1".into()),
                ].into(),
            ),
        );
        Snapshot {
            sheets: [("Rows".into(), sheet)].into(),
            context: "same styles".into(),
            layout_context: "same layout".into(),
            stylesheet_editor_metadata: Vec::new(),
            cf_context: "same CF context".into(),
            sheet_names: Some(["rows".into()].into()),
            defined_names: None,
        }
    }

    #[test]
    fn unchanged_fixed_rows_are_excluded_but_deleted_rows_are_not() {
        let mut before = fixture();
        before.sheets.get_mut("Rows").unwrap().cells =
            super::super::cell_stream::Cells::empty_font_cell();
        let mut after = fixture();
        assert_eq!(
            selection(&before, &after, "Rows", 1_048_576).unwrap(),
            (vec![], 1)
        );
        std::sync::Arc::make_mut(&mut after.sheets.get_mut("Rows").unwrap().rows).clear();
        assert_eq!(
            selection(&before, &after, "Rows", 1_048_576).unwrap(),
            (vec![(8, 8)], 0)
        );
    }

    #[test]
    fn column_change_checks_the_full_height_except_retained_fixed_rows() {
        let before = fixture();
        let mut after = fixture();
        after.sheets.get_mut("Rows").unwrap().columns = b"changed column style".to_vec();
        assert_eq!(
            selection(&before, &after, "Rows", 1_048_576).unwrap(),
            (vec![(1, 7), (9, 1_048_576)], 1)
        );
    }

    #[test]
    fn changed_border_height_hint_is_measured_even_with_equal_fixed_height() {
        let before = fixture();
        let mut after = before.clone();
        std::sync::Arc::make_mut(
            std::sync::Arc::make_mut(&mut after.sheets.get_mut("Rows").unwrap().rows)
                .get_mut(&8).unwrap(),
        )
        .insert("thickTop".into(), "1".into());
        assert_eq!(selection(&before, &after, "Rows", 100).unwrap(), (vec![(8, 8)], 0));
        assert_eq!(selection(&after, &after, "Rows", 100).unwrap(), (vec![], 0));
    }

    #[test]
    fn column_changes_keep_rows_above_content_but_not_the_empty_tail() {
        let before = fixture();
        let mut after = fixture();
        after.sheets.get_mut("Rows").unwrap().columns = b"changed column style".to_vec();
        assert_eq!(
            selection(&before, &after, "Rows", 20).unwrap(),
            (vec![(1, 7), (9, 20)], 1)
        );
        assert_eq!(
            selection(&before, &after, "Rows", 3).unwrap(),
            (vec![(1, 3)], 0)
        );
        assert_eq!(selection(&before, &after, "Rows", 0).unwrap(), (vec![], 0));
    }
    #[test]
    fn cancelling_height_changes_are_not_hidden_by_equal_totals() {
        let mut check = HeightCheck {
            left: "O".into(),
            right: "SD".into(),
            sheet: "Rows".into(),
            checked_spans: vec![(1, 2)],
            unchanged_fixed_rows: 0,
            differences: Vec::new(),
            complete: false,
            height_only_row_metadata_exclusions: Vec::new(),
        };
        let a = [
            HeightRun {
                start_row: 1,
                end_row: 1,
                height: 15.,
            },
            HeightRun {
                start_row: 2,
                end_row: 2,
                height: 30.,
            },
        ];
        let b = [
            HeightRun {
                start_row: 1,
                end_row: 1,
                height: 30.,
            },
            HeightRun {
                start_row: 2,
                end_row: 2,
                height: 15.,
            },
        ];
        assert!(!check.compare(&a, &b).unwrap().is_empty());
        assert_eq!(check.differences.len(), 2);
    }
}

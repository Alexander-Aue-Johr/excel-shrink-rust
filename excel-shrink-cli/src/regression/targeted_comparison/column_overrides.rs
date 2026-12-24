//! Reconcile a sparse inherited column with an explicitly formatted dense column.
//! Raw XML evidence stays unchanged; only fully proved capture candidates are omitted.
use super::{
    content_bounds::{ContentBounds, Rectangle},
    heights::HeightCheck,
    style_identity::StyleIdentity,
    xml_changes::{Sheet, Snapshot},
    Candidate,
};
use crate::regression::xml_views::{Attributes, Kind, Reader};
use anyhow::Result;
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::Read,
    path::Path,
};
use zip::ZipArchive;

mod metadata_scope;
mod package_scope;

const MAX_PROOF_XML_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Serialize)]
pub(super) struct PairCheck {
    pub left: String,
    pub right: String,
    pub checks: Vec<Proof>,
}

#[derive(Serialize)]
pub(super) struct Proof {
    pub sheet: String,
    pub column: u16,
    pub through_row: u32,
    pub dense_side: &'static str,
    pub empty_cells_reconciled: usize,
    pub inherited_alignment_rows: Vec<u32>,
    pub retained_row_spans: Vec<(u32, u32)>,
    pub metadata_application_areas: [usize; 2],
    pub native_height_check_index: usize,
    pub method: &'static str,
}

/// Apply only certificates returned by inspect_pair. Previously requested height
/// or other-pair captures remain intact; retained input/metadata bands keep a full-row halo.
pub(super) fn apply_to_selection(
    before: &Snapshot,
    after: &Snapshot,
    content: &ContentBounds,
    proofs: &BTreeMap<String, Proof>,
    cells: BTreeSet<Candidate>,
    requested: &mut BTreeSet<Candidate>,
) -> Snapshot {
    requested.extend(
        cells
            .into_iter()
            .filter(|candidate| !proofs.contains_key(&candidate.sheet)),
    );
    let mut layout_after = after.clone();
    for (name, proof) in proofs {
        layout_after
            .sheets
            .get_mut(name)
            .expect("Qualified partner sheet")
            .cf_columns = before.sheets[name].cf_columns.clone();
        if let Some(bounds) = content.envelope(name) {
            for &(first, last) in &proof.retained_row_spans {
                if last < bounds.top || first > bounds.bottom {
                    continue;
                }
                requested.insert(Candidate {
                    sheet: name.clone(),
                    cell: Rectangle {
                        top: first.saturating_sub(1).max(bounds.top),
                        bottom: last.saturating_add(1).min(bounds.bottom),
                        ..bounds
                    }
                    .address(),
                });
            }
        }
    }
    layout_after
}

/// Native heights remain a prerequisite, even when stored formats are equivalent.
pub(super) fn inspect_pair(
    before: &Snapshot,
    after: &Snapshot,
    paths: (&Path, &Path),
    content: &ContentBounds,
    heights: &[HeightCheck],
) -> Result<BTreeMap<String, Proof>> {
    let mut result = BTreeMap::new();
    let mut package_supported = None;
    for (name, left) in &before.sheets {
        let Some(right) = after.sheets.get(name) else {
            continue;
        };
        let Some(bounds) = content.envelope(name) else {
            continue;
        };
        let Some((column, left_style, right_style, height_index)) =
            candidate_column(before, after, name, bounds, heights)
        else {
            continue;
        };
        // A broad snapshot blocker is replaced only by the independent package
        // and worksheet inventories below, not by a blanket exemption.
        let supported = match package_supported {
            Some(value) => value,
            None => {
                let value = package_scope::supports_pair(paths, before, after)?;
                package_supported = Some(value);
                value
            }
        };
        if !supported {
            continue;
        }
        let mut left_archive = ZipArchive::new(File::open(paths.0)?)?;
        let mut right_archive = ZipArchive::new(File::open(paths.1)?)?;
        let (Some(left_xml), Some(right_xml)) = (
            read_part(&mut left_archive, &left.source_part, MAX_PROOF_XML_BYTES)?,
            read_part(&mut right_archive, &right.source_part, MAX_PROOF_XML_BYTES)?,
        ) else {
            continue;
        };
        let (Some(left_areas), Some(right_areas)) = (
            metadata_scope::capture_areas(&left_xml)?,
            metadata_scope::capture_areas(&right_xml)?,
        ) else {
            continue;
        };
        let mut retained_row_spans = left.cells.input_row_spans()?;
        retained_row_spans.extend(right.cells.input_row_spans()?);
        retained_row_spans.extend(
            left_areas
                .iter()
                .chain(&right_areas)
                .map(|area| (area.top, area.bottom)),
        );
        let Some(left_styles) = read_styles(paths.0)? else {
            continue;
        };
        let Some(right_styles) = read_styles(paths.1)? else {
            continue;
        };
        if left_styles.1.conditional_context != right_styles.1.conditional_context {
            continue;
        }
        let (Some(a), Some(b)) = (
            left_styles
                .1
                .without_wrap_identity(&left_styles.0, &left_style)?,
            right_styles
                .1
                .without_wrap_identity(&right_styles.0, &right_style)?,
        ) else {
            continue;
        };
        if a != b
            || !StyleIdentity::all_format_rotations_are_zero(&left_styles.0)?
            || !StyleIdentity::all_format_rotations_are_zero(&right_styles.0)?
        {
            continue;
        }
        for (sparse, dense, xml, styles, style_bytes, inherited_style, side) in [
            (
                left,
                right,
                right_xml.as_slice(),
                &right_styles.1,
                &right_styles.0,
                &left_style,
                "right",
            ),
            (
                right,
                left,
                left_xml.as_slice(),
                &left_styles.1,
                &left_styles.0,
                &right_style,
                "left",
            ),
        ] {
            let Some((reconciled, inherited_alignment_rows)) = prove_dense_column(
                sparse,
                dense,
                xml,
                styles,
                style_bytes,
                column,
                inherited_style,
                bounds.bottom,
            )?
            else {
                continue;
            };
            result.insert(
                name.clone(),
                Proof {
                    sheet: name.clone(),
                    column,
                    through_row: bounds.bottom,
                    dense_side: side,
                    empty_cells_reconciled: reconciled,
                    retained_row_spans: merge_row_spans(retained_row_spans.iter().copied()
                        .chain(inherited_alignment_rows.iter().map(|&row| (row, row)))),
                    inherited_alignment_rows,
                    metadata_application_areas: [left_areas.len(), right_areas.len()],
                    native_height_check_index: height_index,
                    method: "wrap_only_column_change_with_input_and_metadata_band_captures_and_equal_native_heights",
                },
            );
            break;
        }
    }
    Ok(result)
}

fn merge_row_spans(spans: impl IntoIterator<Item = (u32, u32)>) -> Vec<(u32, u32)> {
    let mut spans: Vec<_> = spans.into_iter().collect();
    spans.sort_unstable();
    let mut merged: Vec<(u32, u32)> = Vec::new();
    for (first, last) in spans {
        match merged.last_mut() {
            Some((_, end)) if first <= end.saturating_add(1) => *end = (*end).max(last),
            _ => merged.push((first, last)),
        }
    }
    merged
}

fn read_styles(path: &Path) -> Result<Option<(Vec<u8>, StyleIdentity)>> {
    let mut archive = ZipArchive::new(File::open(path)?)?;
    let Some(bytes) = read_part(&mut archive, "xl/styles.xml", 16 * 1024 * 1024)? else {
        return Ok(None);
    };
    let styles = StyleIdentity::read(&bytes)?;
    Ok(styles.is_resolved().then_some((bytes, styles)))
}

fn read_part(archive: &mut ZipArchive<File>, part: &str, limit: u64) -> Result<Option<Vec<u8>>> {
    let mut entry = archive.by_name(part)?;
    if entry.size() > limit {
        return Ok(None);
    }
    let mut bytes = Vec::new();
    (&mut entry).take(limit + 1).read_to_end(&mut bytes)?;
    Ok((bytes.len() as u64 <= limit).then_some(bytes))
}

fn candidate_column(
    before: &Snapshot,
    after: &Snapshot,
    name: &str,
    bounds: Rectangle,
    heights: &[HeightCheck],
) -> Option<(u16, Vec<u8>, Vec<u8>, usize)> {
    let (left, right) = (before.sheets.get(name)?, after.sheets.get(name)?);
    if before.layout_context != after.layout_context
        || before.cf_context != after.cf_context
        || left.defaults != right.defaults
        || left.cf_layout != right.cf_layout
        || [left, right].iter().any(|sheet| {
            !sheet.value_namespace_supported
                || !sheet.conditional.blocks.is_empty()
                || !sheet.conditional.fingerprints.is_empty()
                || sheet
                    .rows
                    .values()
                    .any(|attrs| attrs.contains_key("s") || attrs.contains_key("customFormat"))
        })
    {
        return None;
    }
    let (column, a, b) = left
        .cf_columns
        .single_style_change(&right.cf_columns, bounds.right)?;
    // Unknown/raw style indices cannot become a format-equivalence certificate.
    if [a.as_slice(), b.as_slice()]
        .iter()
        .any(|value| value.len() != 64 || !value.iter().all(u8::is_ascii_hexdigit))
    {
        return None;
    }
    let height_index = heights.iter().position(|check| {
        check.sheet == name
            && check.complete
            && check.differences.is_empty()
            && check
                .checked_spans
                .iter()
                .any(|&(first, last)| first == 1 && last >= bounds.bottom)
    })?;
    Some((column, a, b, height_index))
}

fn prove_dense_column(
    sparse: &Sheet,
    dense: &Sheet,
    xml: &[u8],
    styles: &StyleIdentity,
    style_bytes: &[u8],
    column: u16,
    inherited_style: &[u8],
    through: u32,
) -> Result<Option<(usize, Vec<u32>)>> {
    if metadata_scope::capture_areas(xml)?.is_none() {
        return Ok(None);
    }
    let Some((empty_rows, uncovered)) =
        dense_empty_rows(xml, styles, style_bytes, column, inherited_style, through)?
    else {
        return Ok(None);
    };
    let mut valid = true;
    let mut reconciled = 0;
    sparse.cells.changes(&dense.cells, |change| {
        let admissible = change.before.is_none()
            && change.after.is_some_and(|cell| {
                cell.column == column
                    && !cell.visible
                    && !cell.has_formula
                    && !cell.has_non_numeric_type
                    && empty_rows.binary_search(&cell.row).is_ok()
            });
        valid &= admissible;
        reconciled += usize::from(admissible);
        Ok(())
    })?;
    Ok(valid.then_some((reconciled, uncovered)))
}

/// At most one u32 per Excel row (4 MiB), without an XML DOM or a cell map.
fn dense_empty_rows(
    xml: &[u8],
    styles: &StyleIdentity,
    style_bytes: &[u8],
    column: u16,
    inherited_style: &[u8],
    through: u32,
) -> Result<Option<(Vec<u32>, Vec<u32>)>> {
    let explicit_alignments = StyleIdentity::explicit_alignment_indices(style_bytes)?;
    let mut reader = Reader::<128>::new(xml)?;
    let Some(root) = reader.next()? else {
        return Ok(None);
    };
    if root.name != b"worksheet"
        || root.attr(b"xmlns")?
            != Some(b"http://schemas.openxmlformats.org/spreadsheetml/2006/main")
    {
        return Ok(None);
    }
    let mut label = String::new();
    let mut number = u32::from(column);
    while number > 0 {
        number -= 1;
        label.insert(0, char::from(b'A' + (number % 26) as u8));
        number /= 26;
    }
    let mut data = false;
    let mut row = None;
    let mut next = 1;
    let mut empty_rows = Vec::new();
    let mut uncovered = Vec::new();
    while let Some(tag) = reader.next()? {
        for attribute in Attributes::new(tag.attrs) {
            let (name, _) = attribute?;
            if data && (name == b"xmlns" || name.starts_with(b"xmlns:")) {
                return Ok(None);
            }
        }
        match (tag.depth, tag.name, tag.kind) {
            (1, b"sheetData", Kind::Start) => data = true,
            (1, b"sheetData", Kind::End) => data = false,
            (2, b"row", Kind::Start) if data => {
                row = tag
                    .attr(b"r")?
                    .and_then(|value| std::str::from_utf8(value).ok()?.parse::<u32>().ok());
            }
            (2, b"row", Kind::End) => row = None,
            (3, b"c", Kind::Start | Kind::Empty) if data => {
                let Some(address) = tag.attr(b"r")? else {
                    return Ok(None);
                };
                let split = address
                    .iter()
                    .position(u8::is_ascii_digit)
                    .unwrap_or(address.len());
                if &address[..split] != label.as_bytes() {
                    continue;
                }
                let Some(number) = std::str::from_utf8(&address[split..])
                    .ok()
                    .and_then(|value| value.parse::<u32>().ok())
                else {
                    return Ok(None);
                };
                if number > through {
                    continue;
                }
                if number != next || row != Some(number) {
                    return Ok(None);
                }
                next += 1;
                let attributes = Attributes::new(tag.attrs).collect::<Result<Vec<_>>>()?;
                if attributes.iter().enumerate().any(|(i, (name, _))| {
                    attributes[..i].iter().any(|(earlier, _)| earlier == name)
                }) {
                    return Ok(None);
                }
                let style = tag.attr(b"s")?;
                let explicit_alignment = style
                    .and_then(|value| std::str::from_utf8(value).ok()?.parse::<usize>().ok())
                    .is_some_and(|index| explicit_alignments.contains(&index));
                if !explicit_alignment {
                    // Existing text may inherit the changed default. It remains
                    // in the capture bands; only canonical empty additions can
                    // be reconciled by the cell-stream proof below.
                    uncovered.push(number);
                }
                if tag.kind == Kind::Empty
                    && attributes.len() == 2
                    && attributes
                        .iter()
                        .all(|(name, _)| matches!(*name, b"r" | b"s"))
                    && style
                        .map(|value| styles.index_text(value))
                        .transpose()?
                        .is_some_and(|identity| identity.as_bytes() == inherited_style)
                {
                    empty_rows.push(number);
                }
            }
            _ => {}
        }
    }
    Ok(
        (through <= 1_048_576 && next == through + 1 && uncovered.len() < through as usize)
            .then_some((empty_rows, uncovered)),
    )
}

#[cfg(test)]
mod tests;

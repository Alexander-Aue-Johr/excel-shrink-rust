//! Stream cell fingerprints through owned scratch files instead of an in-memory cell index.
use crate::regression::{
    streaming_xml::Event,
    xml_views::Kind,
};
use anyhow::{ensure, Context, Result};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{BufRead, BufReader, BufWriter, Read, Write},
    path::PathBuf,
    sync::Arc,
};

const RECORD_BYTES: usize = 40;

mod display_extent;
use display_extent::DisplayExtent;

#[derive(Clone, Default)]
pub(super) struct Cells(Option<Arc<Records>>);

struct Records {
    path: PathBuf,
    digest: [u8; 32],
    has_formulas: bool,
    display_extent: DisplayExtent,
    content_bounds: Option<super::content_bounds::Rectangle>,
}

impl Drop for Records {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_file(&self.path) {
            tracing::warn!(path=%self.path.display(),%error,"Cannot remove cell fingerprint scratch file");
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Cell {
    pub row: u32,
    pub column: u16,
    pub digest: [u8; 32],
    pub visible: bool,
    pub has_formula: bool,
    /// Keep explicit nonnumeric blank encodings conservative for CF dependencies.
    pub has_non_numeric_type: bool,
}
impl Cell {
    fn key(&self) -> (u32, u16) {
        (self.row, self.column)
    }
    pub fn address(&self) -> String {
        let mut column = u32::from(self.column);
        let mut letters = String::new();
        while column > 0 {
            column -= 1;
            letters.insert(0, (b'A' + (column % 26) as u8) as char);
            column /= 26;
        }
        format!("{letters}{}", self.row)
    }
}

pub(super) struct CellChange {
    pub before: Option<Cell>,
    pub after: Option<Cell>,
}
impl CellChange {
    pub fn coordinate(&self) -> Cell {
        self.before
            .or(self.after)
            .expect("merge emits at least one side")
    }
    pub fn visible(&self) -> bool {
        self.before.is_some_and(|c| c.visible) || self.after.is_some_and(|c| c.visible)
    }

    /// Empty untyped cells and absent cells supply the same blank CF input.
    /// The full visual digest still detects their style and presence changes.
    pub fn may_change_input(&self) -> bool {
        [self.before, self.after]
            .into_iter()
            .flatten()
            .any(|cell| cell.visible || cell.has_non_numeric_type)
    }
}

pub(super) struct Writer {
    output: Option<BufWriter<File>>,
    path: PathBuf,
    complete: bool,
    current: Option<(Cell, Sha256)>,
    last: Option<(u32, u16)>,
    digest: Sha256,
    has_formulas: bool,
    display_extent: DisplayExtent,
    content_bounds: Option<super::content_bounds::Rectangle>,
}

impl Writer {
    pub fn new() -> Result<Self> {
        Self::new_in(&std::env::temp_dir())
    }

    /// Keep retained workbook fingerprints on their attempt's volume, not the system disk.
    pub fn new_in(directory: &std::path::Path) -> Result<Self> {
        std::fs::create_dir_all(directory)?;
        let path = directory.join(format!("excel-shrink-cells-{}.bin", uuid::Uuid::new_v4()));
        let output = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        Ok(Self {
            output: Some(BufWriter::with_capacity(128 * 1024, output)),
            path,
            complete: false,
            current: None,
            last: None,
            digest: Sha256::new(),
            has_formulas: false,
            display_extent: DisplayExtent::default(),
            content_bounds: None,
        })
    }

    /// Hash text incrementally; even a large cell body is never accumulated in a Vec.
    #[cfg(test)]
    pub fn event(&mut self, event: &Event<'_>) -> Result<()> {
        self.event_with_styles(event, &super::style_identity::StyleIdentity::default())
    }

    pub fn event_with_styles(
        &mut self,
        event: &Event<'_>,
        styles: &super::style_identity::StyleIdentity,
    ) -> Result<()> {
        match event {
            Event::Tag(tag) => {
                self.display_extent.observe(*tag)?;
                if tag.local() == b"c" && matches!(tag.kind, Kind::Start | Kind::Empty) {
                    ensure!(
                        self.current.is_none(),
                        "Nested worksheet cells are unsupported"
                    );
                    let address = tag.attr(b"r")?.context("Worksheet cell has no address")?;
                    let split = address
                        .iter()
                        .position(u8::is_ascii_digit)
                        .context("Invalid cell address")?;
                    let mut column = 0u32;
                    for &letter in &address[..split] {
                        ensure!(letter.is_ascii_uppercase(), "Invalid cell column");
                        column = column
                            .checked_mul(26)
                            .and_then(|v| v.checked_add(u32::from(letter - b'A') + 1))
                            .context("Cell column overflow")?;
                    }
                    let row = std::str::from_utf8(&address[split..])?.parse::<u32>()?;
                    ensure!(
                        (1..=1_048_576).contains(&row) && (1..=16384).contains(&column),
                        "Cell outside Excel grid"
                    );
                    self.current = Some((
                        Cell {
                            row,
                            column: column as u16,
                            digest: [0; 32],
                            visible: false,
                            has_formula: false,
                            has_non_numeric_type: tag.attr(b"t")?.is_some_and(|kind| kind != b"n"),
                        },
                        Sha256::new(),
                    ));
                }
                if let Some((cell, hash)) = &mut self.current {
                    hash.update([
                        0,
                        match tag.kind {
                            Kind::Start => 1,
                            Kind::Empty => 2,
                            Kind::End => 3,
                        },
                    ]);
                    hash.update(tag.name);
                    hash.update([0]);
                    if tag.local() == b"c" && tag.kind != Kind::End {
                        styles.hash_cell_attributes(hash, tag.attrs)?;
                    } else {
                        hash.update(tag.attrs);
                    }
                    hash.update([0]);
                    cell.visible |= matches!(tag.local(), b"v" | b"f" | b"is" | b"t");
                    cell.has_formula |= tag.local() == b"f";
                }
                if tag.local() == b"c" && matches!(tag.kind, Kind::End | Kind::Empty) {
                    self.finish_cell()?;
                }
            }
            Event::Text(bytes) | Event::Cdata(bytes) => {
                if let Some((_, hash)) = &mut self.current {
                    hash.update(bytes);
                }
            }
        }
        Ok(())
    }

    fn finish_cell(&mut self) -> Result<()> {
        let (mut cell, hash) = self.current.take().context("Unexpected cell end")?;
        ensure!(
            self.last.is_none_or(|last| last < cell.key()),
            "Worksheet cells must have unique ascending numeric coordinates"
        );
        self.last = Some(cell.key());
        cell.digest = hash.finalize().into();
        self.write_cell(cell)
    }

    fn write_cell(&mut self, cell: Cell) -> Result<()> {
        self.has_formulas |= cell.has_formula;
        if cell.visible {
            super::content_bounds::include(
                &mut self.content_bounds,
                cell.row,
                u32::from(cell.column),
            );
        }
        let mut record = [0u8; RECORD_BYTES];
        record[..4].copy_from_slice(&cell.row.to_le_bytes());
        record[4..6].copy_from_slice(&cell.column.to_le_bytes());
        record[6] = u8::from(cell.visible);
        record[7] = u8::from(cell.has_formula) | (u8::from(cell.has_non_numeric_type) << 1);
        record[8..].copy_from_slice(&cell.digest);
        self.output
            .as_mut()
            .context("Cell writer closed")?
            .write_all(&record)?;
        self.digest.update(record);
        Ok(())
    }

    pub fn finish(mut self) -> Result<Cells> {
        ensure!(self.current.is_none(), "Unclosed worksheet cell");
        self.output.as_mut().unwrap().flush()?;
        self.output.take();
        let records = Records {
            path: self.path.clone(),
            digest: self.digest.clone().finalize().into(),
            has_formulas: self.has_formulas,
            display_extent: self.display_extent,
            content_bounds: self.content_bounds,
        };
        self.complete = true;
        Ok(Cells(Some(Arc::new(records))))
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        self.output.take();
        if !self.complete {
            let _ = fs::remove_file(&self.path);
        }
    }
}

fn next_cell(reader: &mut Option<BufReader<File>>) -> Result<Option<Cell>> {
    let Some(reader) = reader else {
        return Ok(None);
    };
    if reader.fill_buf()?.is_empty() {
        return Ok(None);
    }
    let mut record = [0; RECORD_BYTES];
    reader.read_exact(&mut record)?;
    Ok(Some(Cell {
        row: u32::from_le_bytes(record[..4].try_into().unwrap()),
        column: u16::from_le_bytes(record[4..6].try_into().unwrap()),
        visible: record[6] != 0,
        has_formula: record[7] & 1 != 0,
        has_non_numeric_type: record[7] & 2 != 0,
        digest: record[8..].try_into().unwrap(),
    }))
}

impl Cells {
    /// Share complete immutable records only within the owning comparison cache.
    /// This digest covers coordinates, visual/input flags and cell fingerprints.
    pub fn intern(&mut self, streams: &mut BTreeMap<[u8; 32], Self>) -> bool {
        let Some(records) = &self.0 else {
            return false;
        };
        // The stream digest covers cells, not merge metadata outside sheetData.
        // Keep conservative display guards local instead of replacing them with
        // a cell-identical stream from a differently shaped worksheet.
        if records.display_extent.unmodeled() {
            return false;
        }
        match streams.entry(records.digest) {
            std::collections::btree_map::Entry::Occupied(entry) => {
                *self = entry.get().clone();
                true
            }
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(self.clone());
                false
            }
        }
    }

    pub fn content_bounds(&self) -> Option<super::content_bounds::Rectangle> {
        self.0.as_ref().and_then(|records| records.content_bounds)
    }

    /// Merges, arrays, data tables, rich cell metadata and unfamiliar formula
    /// attributes cannot certify a display footprint from serialized cells alone.
    pub fn has_unmodeled_display_extent(&self) -> bool {
        self.0.as_ref().is_some_and(|records| records.display_extent.unmodeled())
    }

    /// A finite color-scale footprint may include a merge within content bounds.
    pub fn has_bounded_color_scale_extent(&self) -> bool {
        self.0.as_ref().is_none_or(|records| {
            records.display_extent.bounded_by(records.content_bounds)
        })
    }

    /// Apply package-level uncertainty before this newly read stream is interned.
    pub fn require_full_display_extent(&mut self) -> Result<()> {
        if let Some(records) = &mut self.0 {
            Arc::get_mut(records)
                .context("Display extent must be restricted before sharing cell streams")?
                .display_extent.require_full();
        }
        Ok(())
    }
    pub fn has_formulas(&self) -> bool {
        self.0.as_ref().is_some_and(|records| records.has_formulas)
    }

    /// Search value-bearing or explicitly typed inputs without loading the cell index.
    pub fn any_input(&self, mut matches: impl FnMut(Cell) -> bool) -> Result<bool> {
        let mut reader = self
            .0
            .as_ref()
            .map(|records| File::open(&records.path).map(BufReader::new))
            .transpose()?;
        while let Some(cell) = next_cell(&mut reader)? {
            if (cell.visible || cell.has_formula || cell.has_non_numeric_type) && matches(cell) {
                return Ok(true);
            }
        }
        Ok(false)
    }
    /// Return contiguous input-bearing row spans in grid order. The disk stream
    /// stays bounded; empty formatting-only cells do not enlarge these spans.
    pub fn input_row_spans(&self) -> Result<Vec<(u32, u32)>> {
        let mut reader = self
            .0
            .as_ref()
            .map(|records| File::open(&records.path).map(BufReader::new))
            .transpose()?;
        let mut spans: Vec<(u32, u32)> = Vec::new();
        while let Some(cell) = next_cell(&mut reader)? {
            if !cell.visible && !cell.has_formula && !cell.has_non_numeric_type {
                continue;
            }
            match spans.last_mut() {
                Some((_, last)) if cell.row <= last.saturating_add(1) => {
                    *last = (*last).max(cell.row);
                }
                _ => spans.push((cell.row, cell.row)),
            }
        }
        Ok(spans)
    }

    /// Formula XML/cache equality alone cannot establish nonvolatile conditional-format inputs.
    pub fn formula_cells(&self, mut emit: impl FnMut(Cell) -> Result<()>) -> Result<()> {
        if !self.0.as_ref().is_some_and(|records| records.has_formulas) {
            return Ok(());
        }
        let mut reader = self
            .0
            .as_ref()
            .map(|records| File::open(&records.path).map(BufReader::new))
            .transpose()?;
        while let Some(cell) = next_cell(&mut reader)? {
            if cell.has_formula {
                emit(cell)?;
            }
        }
        Ok(())
    }
    /// Merge two immutable disk streams in numeric grid order; emit only actual differences.
    pub fn changes(
        &self,
        other: &Self,
        mut emit: impl FnMut(CellChange) -> Result<()>,
    ) -> Result<()> {
        if self
            .0
            .as_ref()
            .zip(other.0.as_ref())
            .is_some_and(|(a, b)| a.digest == b.digest)
        {
            return Ok(());
        }
        let open = |cells: &Self| -> Result<_> {
            cells
                .0
                .as_ref()
                .map(|r| File::open(&r.path).map(BufReader::new))
                .transpose()
                .map_err(Into::into)
        };
        let (mut a, mut b) = (open(self)?, open(other)?);
        let (mut left, mut right) = (next_cell(&mut a)?, next_cell(&mut b)?);
        while left.is_some() || right.is_some() {
            match (left, right) {
                (Some(x), Some(y)) if x.key() == y.key() => {
                    if x.digest != y.digest {
                        emit(CellChange {
                            before: left,
                            after: right,
                        })?;
                    }
                    left = next_cell(&mut a)?;
                    right = next_cell(&mut b)?;
                }
                (Some(x), Some(y)) if x.key() > y.key() => {
                    emit(CellChange {
                        before: None,
                        after: right,
                    })?;
                    right = next_cell(&mut b)?;
                }
                (Some(_), _) => {
                    emit(CellChange {
                        before: left,
                        after: None,
                    })?;
                    left = next_cell(&mut a)?;
                }
                (_, Some(_)) => {
                    emit(CellChange {
                        before: None,
                        after: right,
                    })?;
                    right = next_cell(&mut b)?;
                }
                _ => break,
            }
        }
        Ok(())
    }

    #[cfg(test)]
    pub fn empty_font_cell() -> Self {
        let mut writer = Writer::new().unwrap();
        writer
            .write_cell(Cell {
                row: 8,
                column: 2,
                digest: [1; 32],
                visible: false,
                has_formula: false,
                has_non_numeric_type: false,
            })
            .unwrap();
        writer.finish().unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::regression::streaming_xml;

    fn cells(xml: &[u8]) -> Result<Cells> {
        let mut writer = Writer::new()?;
        streaming_xml::scan(xml, |event| writer.event(&event))?;
        writer.finish()
    }

    #[test]
    fn contained_merges_bound_color_scale_without_relaxing_interning() -> Result<()> {
        let xml = br#"<worksheet><sheetData><row><c r="A1"><v>1</v></c><c r="D30"><v>2</v></c></row></sheetData><mergeCells><mergeCell ref="A1:D1"/></mergeCells></worksheet>"#;
        let mut merged = cells(xml)?;
        assert!(merged.has_unmodeled_display_extent());
        assert!(merged.has_bounded_color_scale_extent());
        assert!(!merged.intern(&mut BTreeMap::new()));
        merged.require_full_display_extent()?;
        assert!(!merged.has_bounded_color_scale_extent());
        Ok(())
    }

    #[test]
    fn merge_footprints_fail_closed_outside_content_or_with_unknown_metadata() -> Result<()> {
        for merge in [
            r#"<mergeCell ref="A1:D31"/>"#,
            r#"<mergeCell ref="A1:E1"/>"#,
            r#"<mergeCell ref="A1:D1" unknown="1"/>"#,
            r#"<mergeCell ref="A1:INVALID"/>"#,
            r#"<mergeCell ref="D1:A1"/>"#,
            r#"<mergeCell/>"#,
        ] {
            let xml = format!(r#"<worksheet><sheetData><row><c r="A1"><v>1</v></c><c r="D30"><v>2</v></c></row></sheetData><mergeCells>{merge}</mergeCells></worksheet>"#);
            let merged = cells(xml.as_bytes())?;
            assert!(merged.has_unmodeled_display_extent(), "{merge}");
            assert!(!merged.has_bounded_color_scale_extent(), "{merge}");
        }
        Ok(())
    }

    #[test]
    fn contained_merges_do_not_hide_array_or_rich_cell_uncertainty() -> Result<()> {
        for cell in [
            r#"<c r="B2" cm="1"><v>1</v></c>"#,
            r#"<c r="B2" vm="1"><v>1</v></c>"#,
            r#"<c r="B2"><f t="array" ref="B2:B100">SEQUENCE(99)</f><v>1</v></c>"#,
            r#"<c r="B2"><f t="shared" si="0" ref="B2:B30" unknown="1">1</f><v>1</v></c>"#,
        ] {
            let xml = format!(r#"<worksheet><sheetData><row><c r="A1"><v>1</v></c>{cell}<c r="D30"><v>2</v></c></row></sheetData><mergeCells><mergeCell ref="A1:D1"/></mergeCells></worksheet>"#);
            assert!(!cells(xml.as_bytes())?.has_bounded_color_scale_extent(), "{cell}");
        }
        Ok(())
    }

    #[test]
    fn content_bounds_ignore_styles_but_preserve_deleted_values_and_formulas() -> Result<()> {
        let original = cells(br#"<row><c r="C5"><v>1</v></c><c r="F10"><f>IF(TRUE,\"\",0)</f></c><c r="XFD100000" s="1"/></row>"#)?;
        let shrunk = cells(br#"<row><c r="C5"><v>1</v></c></row>"#)?;
        assert_ne!(original.content_bounds(), shrunk.content_bounds());
        let bounds = original.content_bounds().unwrap();
        let expected = cells(br#"<row><c r="C5"><v>1</v></c><c r="F10"><v>2</v></c></row>"#)?;
        assert_eq!(Some(bounds), expected.content_bounds());
        Ok(())
    }

    #[test]
    fn interning_cannot_drop_merge_display_guards() -> Result<()> {
        let value = br#"<worksheet><sheetData><row><c r="A1"><v>1</v></c></row></sheetData></worksheet>"#;
        let merged = br#"<worksheet><sheetData><row><c r="A1"><v>1</v></c></row></sheetData><mergeCells><mergeCell ref="A1:A1000"/></mergeCells></worksheet>"#;
        for merge_first in [false, true] {
            let mut plain = cells(value)?;
            let mut extended = cells(merged)?;
            let mut streams = BTreeMap::new();
            if merge_first {
                assert!(!extended.intern(&mut streams));
                assert!(!plain.intern(&mut streams));
            } else {
                assert!(!plain.intern(&mut streams));
                assert!(!extended.intern(&mut streams));
            }
            assert!(!plain.has_unmodeled_display_extent());
            assert!(extended.has_unmodeled_display_extent());
        }
        Ok(())
    }

    #[test]
    fn interning_releases_duplicate_files_without_changing_cell_evidence() -> Result<()> {
        let mut streams = BTreeMap::new();
        let mut first = cells(br#"<c r="A1"><f>1+2</f><v>3</v></c>"#)?;
        let first_path = first.0.as_ref().unwrap().path.clone();
        assert!(!first.intern(&mut streams));
        let mut duplicate = cells(br#"<c r="A1"><f>1+2</f><v>3</v></c>"#)?;
        let duplicate_path = duplicate.0.as_ref().unwrap().path.clone();
        assert!(duplicate_path.exists());
        assert!(duplicate.intern(&mut streams));
        assert!(!duplicate_path.exists());
        assert!(Arc::ptr_eq(first.0.as_ref().unwrap(), duplicate.0.as_ref().unwrap()));
        assert_eq!(first.content_bounds(), duplicate.content_bounds());
        let mut formulas = Vec::new();
        duplicate.formula_cells(|cell| { formulas.push(cell.address()); Ok(()) })?;
        assert_eq!(formulas, ["A1"]);
        for xml in [
            br#"<c r="A1"><f>1+2</f><v>4</v></c>"#.as_slice(),
            br#"<c r="B1"><f>1+2</f><v>3</v></c>"#.as_slice(),
            br#"<c r="A1" s="7"><f>1+2</f><v>3</v></c>"#.as_slice(),
        ] {
            assert!(!cells(xml)?.intern(&mut streams));
        }
        streams.clear();
        assert!(first_path.exists());
        drop(first);
        assert!(first_path.exists());
        drop(duplicate);
        assert!(!first_path.exists());
        Ok(())
    }

    #[test]
    fn interning_keeps_independent_input_and_visibility_flags() -> Result<()> {
        let mut streams = BTreeMap::new();
        for (visible, has_formula, has_non_numeric_type) in [
            (false, false, false), (true, false, false),
            (false, true, false), (false, false, true),
        ] {
            let mut writer = Writer::new()?;
            writer.write_cell(Cell {
                row: 1, column: 1, digest: [0; 32],
                visible, has_formula, has_non_numeric_type,
            })?;
            assert!(!writer.finish()?.intern(&mut streams));
        }
        assert_eq!(streams.len(), 4);
        Ok(())
    }

    #[test]
    fn six_repeated_states_retain_one_owned_record_file() -> Result<()> {
        let directory = std::env::temp_dir().join(format!("cell-interning-{}", uuid::Uuid::new_v4()));
        let mut streams = BTreeMap::new();
        let mut states = Vec::new();
        for version in 0..6 {
            let mut writer = Writer::new_in(&directory)?;
            for row in 1..=20_000 {
                writer.write_cell(Cell {
                    row, column: 1, digest: [7; 32], visible: true,
                    has_formula: false, has_non_numeric_type: false,
                })?;
            }
            let mut state = writer.finish()?;
            assert_eq!(fs::read_dir(&directory)?.count(), if version == 0 { 1 } else { 2 });
            assert_eq!(state.intern(&mut streams), version != 0);
            assert_eq!(fs::read_dir(&directory)?.count(), 1);
            states.push(state);
        }
        let path = states[0].0.as_ref().unwrap().path.clone();
        assert_eq!(fs::metadata(&path)?.len(), 20_000 * RECORD_BYTES as u64);
        for state in &states[1..] {
            states[0].changes(state, |_| anyhow::bail!("Identical records changed"))?;
        }
        drop(streams);
        assert!(path.exists());
        drop(states);
        assert!(!path.exists());
        fs::remove_dir(directory)?;
        Ok(())
    }

    #[test]
    fn repeated_cell_payloads_share_a_digest_and_keep_distinct_coordinate_keys() -> Result<()> {
        let source = cells(br#"<row><c r="A1" s="7"/><c r="B1" s="7"/><c r="A2" s="7"/></row>"#)?;
        let mut changes = Vec::new();
        source.changes(&Cells::default(), |change| {
            changes.push(change.before.unwrap());
            Ok(())
        })?;
        assert_eq!(changes.len(), 3);
        assert!(changes.iter().all(|cell| cell.digest == changes[0].digest));
        assert_eq!(
            changes.iter().map(Cell::address).collect::<Vec<_>>(),
            ["A1", "B1", "A2"]
        );
        Ok(())
    }

    #[test]
    fn coordinate_independent_payload_hashes_preserve_moves_and_value_changes() -> Result<()> {
        let before = cells(br#"<row><c r="A1"><v>7</v></c><c r="B1"><f>A1+1</f><v>8</v></c></row>"#)?;
        let after = cells(br#"<row><c r="A1"><v>9</v></c><c r="C1"><f>A1+1</f><v>8</v></c></row>"#)?;
        let mut found = Vec::new();
        before.changes(&after, |change| {
            found.push((
                change.coordinate().address(),
                change.before.is_some(),
                change.after.is_some(),
            ));
            Ok(())
        })?;
        assert_eq!(
            found,
            [("A1".into(), true, true), ("B1".into(), true, false), ("C1".into(), false, true)]
        );
        Ok(())
    }

    #[test]
    fn repeated_blank_change_evidence_compresses_without_coordinate_hash_entropy() -> Result<()> {
        use flate2::{write::GzEncoder, Compression};
        let mut xml = String::from("<sheetData>");
        for row in 1..=20_000 {
            xml.push_str(&format!("<row r=\"{row}\"><c r=\"A{row}\" s=\"7\"/></row>"));
        }
        xml.push_str("</sheetData>");
        let source = cells(xml.as_bytes())?;
        let mut old_output = GzEncoder::new(Vec::new(), Compression::new(6));
        let mut new_output = GzEncoder::new(Vec::new(), Compression::new(6));
        source.changes(&Cells::default(), |change| {
            let cell = change.before.unwrap();
            let address = cell.address();
            // Previous empty-cell fingerprint with an unresolved style table.
            let mut old = Sha256::new();
            old.update([0, 2]);
            old.update(b"c\0");
            old.update(format!(" r=\"{address}\" s=\"7\"").as_bytes());
            old.update([0]);
            let old_hash = format!("{:x}", old.finalize());
            let new_hash = cell
                .digest
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>();
            for (output, hash) in [(&mut old_output, old_hash), (&mut new_output, new_hash)] {
                serde_json::to_writer(
                    &mut *output,
                    &("Rows", format!("cell:{address}"), hash, None::<&str>, 0, 1, false),
                )?;
                output.write_all(b"\n")?;
            }
            Ok(())
        })?;
        let old_bytes = old_output.finish()?.len();
        let new_bytes = new_output.finish()?.len();
        eprintln!("Repeated-blank gzip evidence: {old_bytes} -> {new_bytes} bytes");
        assert!(new_bytes * 4 < old_bytes);
        Ok(())
    }

    #[test]
    fn duplicate_coordinate_attributes_are_rejected() {
        assert!(cells(br#"<c r="A1" r="B1"/>"#).is_err());
    }

    #[test]
    fn merge_preserves_numeric_order_and_deleted_cells() -> Result<()> {
        let before =
            cells(br#"<row><c r="Z9"><v>1</v></c><c r="AA9"/><c r="A10"><v>3</v></c></row>"#)?;
        let after =
            cells(br#"<row><c r="Z9"><v>2</v></c><c r="AB9"/><c r="A10"><v>3</v></c></row>"#)?;
        let mut found = Vec::new();
        before.changes(&after, |change| {
            found.push((
                change.coordinate().address(),
                change.before.is_some(),
                change.after.is_some(),
            ));
            Ok(())
        })?;
        assert_eq!(
            found,
            vec![
                ("Z9".into(), true, true),
                ("AA9".into(), true, false),
                ("AB9".into(), false, true)
            ]
        );
        Ok(())
    }

    #[test]
    fn input_row_spans_keep_text_formulas_and_typed_inputs_but_not_empty_formats() -> Result<()> {
        let source = cells(br#"<sheetData>
            <row r="1"><c r="A1" s="7"/></row>
            <row r="2"><c r="A2"><v>1</v></c><c r="B2"><v>2</v></c></row>
            <row r="3"><c r="A3" t="s"><v>0</v></c></row>
            <row r="4"><c r="A4" s="7"/></row>
            <row r="5"><c r="A5"><f>1</f><v>1</v></c></row>
            <row r="6"><c r="A6" t="str"/></row>
            <row r="1048576"><c r="A1048576"><v>0</v></c></row>
        </sheetData>"#)?;
        assert_eq!(source.input_row_spans()?, [(2, 3), (5, 6), (1_048_576, 1_048_576)]);
        assert!(Cells::default().input_row_spans()?.is_empty());
        assert!(cells(br#"<c r="A1" s="7"/>"#)?.input_row_spans()?.is_empty());
        Ok(())
    }

    #[test]
    fn scratch_file_lives_until_the_last_snapshot_is_dropped() -> Result<()> {
        let original = cells(br#"<c r="A1"/>"#)?;
        let path = original.0.as_ref().unwrap().path.clone();
        let retained = original.clone();
        drop(original);
        assert!(path.exists());
        drop(retained);
        assert!(!path.exists());
        Ok(())
    }
}

#[cfg(test)]
mod verification;

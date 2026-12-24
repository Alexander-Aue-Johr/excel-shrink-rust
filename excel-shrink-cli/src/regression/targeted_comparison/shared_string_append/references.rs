//! Stream literal SST references without retaining a worksheet-sized cell index.
//!
//! This proves only the ordinary cell/reference obligation. It does not qualify
//! foreign metadata, shapes, controls or other consumers of cell values.

use super::super::ole_metadata::namespaces::Namespaces;
use crate::regression::{
    streaming_xml::{self, Event},
    xml_views::{Attributes, Kind, Tag},
};
use anyhow::{ensure, Context, Result};
use std::io::Read;

const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const MAX_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct References {
    pub cells: u64,
    pub shared_cells: u64,
    pub maximum_index: Option<u32>,
}

enum Cell {
    Other,
    SharedAwaitingValue,
    SharedReading(Index),
    SharedComplete(u32),
}

#[derive(Default)]
struct Index {
    value: u32,
    digits: bool,
    trailing_space: bool,
}

impl Index {
    fn feed(&mut self, bytes: &[u8]) -> Result<()> {
        for byte in bytes {
            if byte.is_ascii_whitespace() {
                self.trailing_space |= self.digits;
                continue;
            }
            ensure!(
                byte.is_ascii_digit() && !self.trailing_space,
                "Noninteger shared-string index"
            );
            self.value = self
                .value
                .checked_mul(10)
                .and_then(|value| value.checked_add(u32::from(byte - b'0')))
                .context("Shared-string index overflow")?;
            self.digits = true;
        }
        Ok(())
    }

    fn finish(self, entries: usize) -> Result<u32> {
        ensure!(self.digits, "Empty shared-string index");
        ensure!(
            (self.value as u64) < entries as u64,
            "Shared-string reference out of bounds"
        );
        Ok(self.value)
    }
}

struct Inspector {
    namespaces: Namespaces,
    root_seen: bool,
    data_seen: bool,
    in_data: bool,
    row: Option<u32>,
    previous_row: u32,
    previous_column: u32,
    cell: Option<Cell>,
    entries: usize,
    result: References,
}

impl Inspector {
    fn new(entries: usize) -> Self {
        Self {
            namespaces: Namespaces::default(),
            root_seen: false,
            data_seen: false,
            in_data: false,
            row: None,
            previous_row: 0,
            previous_column: 0,
            cell: None,
            entries,
            result: References {
                cells: 0,
                shared_cells: 0,
                maximum_index: None,
            },
        }
    }

    fn observe(&mut self, event: Event<'_>) -> Result<()> {
        match event {
            Event::Tag(tag) => self.tag(tag),
            Event::Text(bytes) => {
                match &mut self.cell {
                    Some(Cell::SharedReading(index)) => index.feed(bytes)?,
                    Some(Cell::SharedAwaitingValue | Cell::SharedComplete(_)) => {
                        ensure!(
                            bytes.iter().all(u8::is_ascii_whitespace),
                            "Text outside shared-string value"
                        );
                    }
                    _ => {}
                }
                Ok(())
            }
            Event::Cdata(_) => {
                ensure!(self.cell.is_none(), "CDATA cell content is not qualified");
                Ok(())
            }
        }
    }

    fn tag(&mut self, tag: Tag<'_>) -> Result<()> {
        self.namespaces.observe(tag)?;
        if tag.kind == Kind::End {
            match (tag.depth, tag.name) {
                (3, b"c") => self.close_cell()?,
                (4, b"v") => self.close_value()?,
                (2, b"row") => {
                    ensure!(
                        self.row.take().is_some() && self.cell.is_none(),
                        "Incomplete row"
                    );
                }
                (1, b"sheetData") => self.in_data = false,
                _ => {}
            }
            return Ok(());
        }
        if tag.depth == 0 {
            ensure!(
                !self.root_seen && tag.name == b"worksheet" && self.main(tag)?,
                "Unsupported worksheet root/namespace"
            );
            self.root_seen = true;
            return Ok(());
        }
        if tag.local() == b"sheetData" {
            ensure!(
                tag.depth == 1 && tag.name == b"sheetData" && self.main(tag)? && !self.data_seen,
                "Ambiguous worksheet data"
            );
            self.data_seen = true;
            self.closed_attributes(tag, &[])?;
            self.in_data = tag.kind == Kind::Start;
            return Ok(());
        }
        if tag.local() == b"c" {
            ensure!(
                self.in_data
                    && self.row.is_some()
                    && tag.depth == 3
                    && tag.name == b"c"
                    && self.main(tag)?
                    && self.cell.is_none(),
                "Cell outside ordinary worksheet rows"
            );
            self.open_cell(tag)?;
            if tag.kind == Kind::Empty {
                self.close_cell()?;
            }
            return Ok(());
        }
        if self.in_data && tag.depth == 2 {
            ensure!(
                tag.name == b"row" && self.main(tag)? && self.row.is_none(),
                "Unsupported worksheet-data child"
            );
            let row = decimal(
                tag.attr(b"r")?
                    .context("Explicit row coordinate required")?,
            )?;
            ensure!(
                row > self.previous_row && row <= 1_048_576,
                "Unsorted or invalid worksheet row"
            );
            self.previous_row = row;
            self.previous_column = 0;
            self.closed_attributes(
                tag,
                &[
                    b"r",
                    b"spans",
                    b"s",
                    b"customFormat",
                    b"ht",
                    b"hidden",
                    b"customHeight",
                    b"outlineLevel",
                    b"collapsed",
                    b"thickTop",
                    b"thickBot",
                    b"ph",
                ],
            )?;
            self.row = (tag.kind == Kind::Start).then_some(row);
            return Ok(());
        }
        if self.in_data && tag.depth == 3 {
            anyhow::bail!("Unsupported worksheet-row child");
        }
        if matches!(self.cell, Some(Cell::Other)) {
            ensure!(
                tag.depth == 4 && self.main(tag)?,
                "Unknown nonshared cell consumer"
            );
            match tag.name {
                b"v" => self.closed_attributes(tag, &[])?,
                b"f" => self.closed_attributes(
                    tag,
                    &[
                        b"t", b"ref", b"si", b"aca", b"bx", b"ca", b"del1", b"del2", b"dt2D",
                        b"dtr", b"r1", b"r2",
                    ],
                )?,
                _ => anyhow::bail!("Unknown nonshared cell child"),
            }
        }
        if matches!(
            self.cell,
            Some(Cell::SharedAwaitingValue | Cell::SharedReading(_) | Cell::SharedComplete(_))
        ) {
            ensure!(
                tag.depth == 4
                    && tag.name == b"v"
                    && self.main(tag)?
                    && Attributes::new(tag.attrs).next().is_none(),
                "Unsupported shared-string cell content"
            );
            ensure!(
                matches!(self.cell, Some(Cell::SharedAwaitingValue)),
                "Repeated shared-string value"
            );
            self.cell = Some(Cell::SharedReading(Index::default()));
            if tag.kind == Kind::Empty {
                self.close_value()?;
            }
        }
        Ok(())
    }

    fn main(&self, tag: Tag<'_>) -> Result<bool> {
        Ok(self.namespaces.element(tag.name)?.as_deref() == Some(MAIN))
    }

    fn closed_attributes(&self, tag: Tag<'_>, allowed: &[&[u8]]) -> Result<()> {
        let mut seen = std::collections::BTreeSet::new();
        for attribute in Attributes::new(tag.attrs) {
            let (key, value) = attribute?;
            ensure!(seen.insert(key), "Duplicate worksheet-data attribute");
            if key == b"xmlns" || key.starts_with(b"xmlns:") {
                continue;
            }
            let descent = tag.name == b"row"
                && key.splitn(2, |byte| *byte == b':').nth(1) == Some(b"dyDescent".as_slice())
                && self.namespaces.element(key)?.as_deref()
                    == Some("http://schemas.microsoft.com/office/spreadsheetml/2009/9/ac");
            let literal_space = tag.name == b"v"
                && key == b"xml:space"
                && matches!(value, b"preserve" | b"default")
                && self
                    .namespaces
                    .element(key)?
                    .as_deref()
                    .is_none_or(|namespace| namespace == "http://www.w3.org/XML/1998/namespace");
            ensure!(
                allowed.contains(&key) || descent || literal_space,
                "Unknown worksheet-data attribute {:?}",
                String::from_utf8_lossy(key)
            );
        }
        Ok(())
    }

    fn open_cell(&mut self, tag: Tag<'_>) -> Result<()> {
        let mut keys = std::collections::BTreeSet::new();
        for attribute in Attributes::new(tag.attrs) {
            let (name, _) = attribute?;
            ensure!(
                matches!(name, b"r" | b"s" | b"t") && keys.insert(name),
                "Unsupported or duplicate cell metadata"
            );
        }
        let address = tag.attr(b"r")?.context("Cell address required")?;
        let (row, column) = coordinate(address)?;
        ensure!(
            Some(row) == self.row && column > self.previous_column,
            "Unsorted, duplicate or wrong-row cell"
        );
        self.previous_column = column;
        self.result.cells += 1;
        self.cell = Some(match tag.attr(b"t")? {
            Some(b"s") => Cell::SharedAwaitingValue,
            None | Some(b"n" | b"b" | b"e" | b"str" | b"d") => Cell::Other,
            _ => anyhow::bail!("Unsupported cell type"),
        });
        Ok(())
    }

    fn close_value(&mut self) -> Result<()> {
        self.cell = match self.cell.take() {
            Some(Cell::SharedReading(index)) => {
                Some(Cell::SharedComplete(index.finish(self.entries)?))
            }
            // A nonshared cell's ordinary value is outside this proof obligation.
            Some(Cell::Other) => Some(Cell::Other),
            None => None,
            _ => anyhow::bail!("Shared-string value end in an invalid state"),
        };
        Ok(())
    }

    fn close_cell(&mut self) -> Result<()> {
        match self.cell.take().context("Cell end without a cell")? {
            Cell::Other => {}
            Cell::SharedComplete(index) => {
                self.result.shared_cells += 1;
                self.result.maximum_index = Some(
                    self.result
                        .maximum_index
                        .map_or(index, |old| old.max(index)),
                );
            }
            _ => anyhow::bail!("Missing or incomplete shared-string value"),
        }
        Ok(())
    }

    fn finish(self) -> Result<References> {
        ensure!(
            self.root_seen
                && self.data_seen
                && !self.in_data
                && self.row.is_none()
                && self.cell.is_none(),
            "Incomplete worksheet reference inspection"
        );
        Ok(self.result)
    }
}

struct Counted<R> {
    inner: R,
    count: u64,
}

impl<R: Read> Read for Counted<R> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let read = self.inner.read(buffer)?;
        self.count += read as u64;
        Ok(read)
    }
}

pub(super) fn inspect(input: impl Read, entries: usize) -> Result<References> {
    let mut counted = Counted {
        inner: input.take(MAX_BYTES + 1),
        count: 0,
    };
    let mut inspector = Inspector::new(entries);
    streaming_xml::scan(&mut counted, |event| inspector.observe(event))?;
    ensure!(
        counted.count <= MAX_BYTES,
        "Worksheet reference inspection budget exceeded"
    );
    inspector.finish()
}

fn decimal(bytes: &[u8]) -> Result<u32> {
    ensure!(!bytes.is_empty(), "Empty coordinate");
    let mut result = 0_u32;
    for byte in bytes {
        ensure!(byte.is_ascii_digit(), "Noninteger coordinate");
        result = result
            .checked_mul(10)
            .and_then(|n| n.checked_add(u32::from(byte - b'0')))
            .context("Coordinate overflow")?;
    }
    Ok(result)
}

fn coordinate(address: &[u8]) -> Result<(u32, u32)> {
    let letters = address
        .iter()
        .take_while(|byte| byte.is_ascii_uppercase())
        .count();
    ensure!((1..=3).contains(&letters), "Invalid column coordinate");
    let mut column = 0_u32;
    for byte in &address[..letters] {
        column = column * 26 + u32::from(byte - b'A' + 1);
    }
    let row = decimal(&address[letters..])?;
    ensure!(
        column <= 16_384 && (1..=1_048_576).contains(&row),
        "Cell coordinate out of bounds"
    );
    Ok((row, column))
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>2</v></c><c r="C1"><f>1+2</f><v>3</v></c></row></sheetData></worksheet>"#;

    #[test]
    fn counts_only_literal_shared_references() -> Result<()> {
        assert_eq!(
            inspect(XML.as_bytes(), 3)?,
            References {
                cells: 3,
                shared_cells: 2,
                maximum_index: Some(2)
            }
        );
        Ok(())
    }

    struct TinyChunks<'a>(&'a [u8]);
    impl Read for TinyChunks<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
            let count = buffer.len().min(1).min(self.0.len());
            buffer[..count].copy_from_slice(&self.0[..count]);
            self.0 = &self.0[count..];
            Ok(count)
        }
    }

    #[test]
    fn index_state_survives_every_byte_boundary() -> Result<()> {
        let xml = XML.replace("<v>2</v>", "<v>  0002 \n</v>");
        assert_eq!(inspect(TinyChunks(xml.as_bytes()), 3)?.shared_cells, 2);
        Ok(())
    }

    #[test]
    fn rejects_invalid_indices_cell_metadata_and_namespace_contexts() {
        for xml in [
            XML.replace("<v>2</v>", "<v>3</v>"),
            XML.replace("<v>2</v>", "<v>-1</v>"),
            XML.replace("<v>2</v>", "<v>1.5</v>"),
            XML.replace("<v>2</v>", "<v>4294967296</v>"),
            XML.replace("<v>2</v>", "<v>1 2</v>"),
            XML.replace("<v>2</v>", "<v/>"),
            XML.replace("<v>2</v>", ""),
            XML.replace("<v>2</v>", "<v>2</v><v>2</v>"),
            XML.replace("<v>2</v>", "<f>1</f><v>2</v>"),
            XML.replace("<v>2</v>", "<v><![CDATA[2]]></v>"),
            XML.replace("<v>2</v>", "<v xmlns=\"foreign\">2</v>"),
            XML.replace("r=\"B1\"", "r=\"A1\""),
            XML.replace("r=\"B1\"", "r=\"B2\""),
            XML.replace("r=\"B1\"", "r=\"XFE1\""),
            XML.replace("r=\"B1\"", "r=\"B1\" cm=\"1\""),
            XML.replace("<row r=\"1\">", "<row>"),
            XML.replace("</sheetData>", "<extLst/></sheetData>"),
            XML.replace("</worksheet>", "<sheetData/></worksheet>"),
            XML.replace(
                "</worksheet>",
                "<c r=\"A2\" t=\"s\"><v>0</v></c></worksheet>",
            ),
            XML.replace("spreadsheetml/2006/main", "spreadsheetml/unknown"),
        ] {
            assert!(inspect(xml.as_bytes(), 3).is_err(), "{xml}");
        }
    }

    #[test]
    fn empty_sheet_and_nonshared_values_need_no_table_entry() -> Result<()> {
        let empty = br#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData/></worksheet>"#;
        assert_eq!(inspect(empty.as_slice(), 0)?.shared_cells, 0);
        let values = XML.replace(" t=\"s\"", "");
        assert_eq!(inspect(values.as_bytes(), 0)?.shared_cells, 0);
        Ok(())
    }

    #[test]
    fn refuses_oversized_input_without_retaining_its_text() {
        let prefix = br#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData/>"#;
        let input = prefix
            .as_slice()
            .chain(std::io::repeat(b' ').take(MAX_BYTES))
            .chain(b"</worksheet>".as_slice());
        assert!(inspect(input, 0).is_err());
    }

    #[test]
    fn unknown_consumers_in_nonshared_cells_and_rows_require_fallback() {
        for xml in [
            XML.replace("<f>1+2</f>", "<f xmlns=\"foreign\">1+2</f>"),
            XML.replace("<f>1+2</f>", "<f unknown=\"1\">1+2</f>"),
            XML.replace("<f>1+2</f>", "<extLst><unknown sst=\"1\"/></extLst>"),
            XML.replace("<f>1+2</f>", "<f><unknown/></f>"),
            XML.replace("<f>1+2</f>", "<f><![CDATA[1+2]]></f>"),
            XML.replace("<c r=\"C1\">", "<c r=\"C1\" t=\"inlineStr\">"),
            XML.replace("<row r=\"1\">", "<row r=\"1\" unknown=\"1\">"),
            XML.replace(
                "<row r=\"1\">",
                "<row r=\"1\" x:dyDescent=\"0.2\" xmlns:x=\"foreign\">",
            ),
            XML.replace("<sheetData>", "<sheetData unknown=\"1\">"),
            XML.replace("<v>3</v>", "<v xml:space=\"unknown\">3</v>"),
            XML.replace(
                "<v>3</v>",
                "<v xml:space=\"preserve\" xmlns:xml=\"foreign\">3</v>",
            ),
        ] {
            assert!(inspect(xml.as_bytes(), 3).is_err(), "{xml}");
        }
    }

    #[test]
    fn literal_whitespace_annotation_is_closed_and_does_not_read_the_table() -> Result<()> {
        let xml = XML.replace("<v>3</v>", "<v xml:space=\"preserve\"> 3 </v>");
        assert_eq!(inspect(xml.as_bytes(), 3)?.shared_cells, 2);
        Ok(())
    }

    #[test]
    #[ignore = "requires hash-bound saved native inputs supplied by the experiment runner"]
    fn recorded_native_worksheets_have_only_valid_shared_indices() -> Result<()> {
        for (key, entries) in [
            ("DELTASIEVE_SST_APPEND_REAL_BEFORE", 1513),
            ("DELTASIEVE_SST_APPEND_REAL_AFTER", 1514),
        ] {
            let path = std::env::var(key).context("Missing recorded-input binding")?;
            let mut archive = zip::ZipArchive::new(std::fs::File::open(path)?)?;
            let names: Vec<_> = archive
                .file_names()
                .filter(|name| name.starts_with("xl/worksheets/") && name.ends_with(".xml"))
                .map(str::to_owned)
                .collect();
            assert_eq!(names.len(), 34);
            let mut shared_cells = 0;
            for name in names {
                let part = archive.by_name(&name)?;
                ensure!(
                    part.size() <= MAX_BYTES,
                    "Recorded worksheet exceeds budget"
                );
                shared_cells += inspect(part, entries)
                    .with_context(|| format!("Inspecting {key} {name}"))?
                    .shared_cells;
            }
            assert_eq!(shared_cells, 3873);
        }
        Ok(())
    }
}

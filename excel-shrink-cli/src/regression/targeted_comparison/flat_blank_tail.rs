//! Enumerate closed empty-tail contexts; this module never grants a capture exclusion.
//!
//! Each candidate still needs opaque uniform native background probes in the
//! exact live state. Callers must also close package/display dependencies and
//! retain the full foreground prefix and width. No fill color is assumed here.

use super::{content_bounds::Rectangle, style_identity};
use crate::regression::xml_views::{Attributes, Kind, Reader, Tag};
use anyhow::{bail, ensure, Context, Result};
use serde::Serialize;
use sha2::Digest;
use std::collections::{BTreeMap, BTreeSet};
use std::{fs::File, io::Read, path::Path};
use zip::ZipArchive;

const MAX_STORED_ROWS: usize = 16_384;
const MAX_PROBES: usize = 64;
const MAIN_NS: &[u8] = b"http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const DESCENT_NS: &[u8] = b"http://schemas.microsoft.com/office/spreadsheetml/2009/9/ac";

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub(super) enum ContextKind {
    DefaultRow,
    EmptyRow {
        attributes: Vec<(String, String)>,
    },
    EmptyCell {
        row_attributes: Vec<(String, String)>,
        style: usize,
    },
}

#[derive(Debug, Serialize)]
pub(super) struct Probe {
    pub column_style: usize,
    pub context: ContextKind,
    pub cell: String,
}

#[derive(Debug, Serialize)]
pub(super) struct CandidateProfile {
    pub retained_last_row: u32,
    pub last_stored_row: u32,
    pub empty_tail_rows: usize,
    pub probes: Vec<Probe>,
    pub empty_query_domain: Option<&'static str>,
}

struct Styles {
    paint_supported: Vec<bool>,
}

struct Row {
    index: u32,
    attributes: Vec<(String, String)>,
    empty_cells: Vec<(u32, usize)>,
    has_content: bool,
}

struct Layout {
    columns: Vec<usize>,
    default_descent: Option<Vec<u8>>,
    descent_namespace_known: bool,
    merge_bottom: u32,
}

/// External-link caches may remain in other sheets. This candidate sheet has
/// no formulas; active package refresh, macros and sheet objects remain barred.
pub(super) fn inspect_package(
    path: &Path,
    sheet_part: &str,
    minimum_foreground_bottom: u32,
) -> Result<CandidateProfile> {
    let mut archive = ZipArchive::new(File::open(path)?)?;
    inspect_archive(&mut archive, sheet_part, minimum_foreground_bottom)
}

fn inspect_archive<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
    sheet_part: &str,
    minimum_foreground_bottom: u32,
) -> Result<CandidateProfile> {
    ensure!(
        sheet_part.starts_with("xl/worksheets/")
            && sheet_part.ends_with(".xml")
            && !sheet_part.contains("..")
            && !sheet_part.contains('\\'),
        "Noncanonical candidate sheet part"
    );
    ensure!(archive.len() <= 65_536, "Oversized package inventory");
    let mut unique = BTreeSet::new();
    for name in archive.file_names() {
        let lower = name.to_ascii_lowercase();
        ensure!(
            unique.insert(lower.clone()),
            "Ambiguous duplicate package part"
        );
        ensure!(
            !lower.contains("vbaproject")
                && !lower.starts_with("xl/macrosheets/")
                && !lower.starts_with("xl/dialogsheets/")
                && !lower.starts_with("xl/activex/")
                && !lower.starts_with("xl/embeddings/")
                && !lower.starts_with("xl/querytables/")
                && !lower.starts_with("xl/model/")
                && !lower.starts_with("xl/richdata/")
                && !lower.starts_with("customui/")
                && lower != "xl/xmlmaps.xml"
                && lower != "xl/connections.xml",
            "Active or unmodeled package dependency {name}"
        );
    }
    let custom_parts: Vec<_> = archive
        .file_names()
        .filter(|name| name.to_ascii_lowercase().starts_with("customxml/"))
        .map(str::to_owned)
        .collect();
    let empty_query_domain = if custom_parts.is_empty() {
        None
    } else {
        let known = &super::empty_query_alias_policy::PARTS;
        ensure!(
            custom_parts.len() == known.len(),
            "Unknown custom XML catalogue"
        );
        for (name, expected) in known {
            let bytes = read_part(archive, name, 1024 * 1024)?;
            ensure!(
                format!("{:x}", sha2::Sha256::digest(&bytes)) == *expected,
                "Unknown or changed empty-query part {name}"
            );
        }
        Some("observed-empty-query-mashup-v1")
    };
    let file_name = sheet_part
        .rsplit('/')
        .next()
        .context("Missing sheet file")?;
    let relations = format!("xl/worksheets/_rels/{file_name}.rels");
    if unique.contains(&relations.to_ascii_lowercase()) {
        let bytes = read_part(archive, &relations, 1024 * 1024)?;
        for printer_part in passive_printer_relationships(&bytes)? {
            ensure!(
                unique.contains(&printer_part.to_ascii_lowercase()),
                "Missing printer-settings target"
            );
        }
    }
    let workbook = read_part(archive, "xl/workbook.xml", 8 * 1024 * 1024)?;
    let mut reader = Reader::<128>::new(&workbook)?;
    while let Some(tag) = reader.next()? {
        if tag.local() != b"definedName" || tag.kind == Kind::End {
            continue;
        }
        for attribute in [b"function".as_slice(), b"vbProcedure", b"xlm"] {
            ensure!(
                matches!(tag.attr(attribute)?, None | Some(b"0") | Some(b"false")),
                "Executable defined name"
            );
        }
        if let Some(name) = tag.attr(b"name")? {
            let name = std::str::from_utf8(name)?.to_ascii_lowercase();
            ensure!(
                !name.ends_with("auto_open") && !name.ends_with("auto_close"),
                "Workbook automation defined name"
            );
        }
    }
    let styles = read_part(archive, "xl/styles.xml", 8 * 1024 * 1024)?;
    let worksheet = read_part(archive, sheet_part, 64 * 1024 * 1024)?;
    let mut profile = inspect(&worksheet, &styles, minimum_foreground_bottom)?;
    profile.empty_query_domain = empty_query_domain;
    Ok(profile)
}

fn read_part<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
    name: &str,
    limit: u64,
) -> Result<Vec<u8>> {
    let mut part = archive.by_name(name)?;
    ensure!(
        part.size() <= limit,
        "Oversized background dependency {name}"
    );
    let mut bytes = Vec::new();
    part.read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn passive_printer_relationships(bytes: &[u8]) -> Result<Vec<String>> {
    let mut reader = Reader::<128>::new(bytes)?;
    let mut root_count = 0;
    let mut identifiers = BTreeSet::new();
    let mut targets = Vec::new();
    while let Some(tag) = reader.next()? {
        if tag.kind == Kind::End {
            ensure!(
                tag.depth == 0 && tag.name == b"Relationships",
                "Unknown relationship nesting"
            );
            continue;
        }
        if tag.depth == 0 {
            root_count += 1;
            ensure!(
                tag.name == b"Relationships"
                    && tag.attr(b"xmlns")?
                        == Some(b"http://schemas.openxmlformats.org/package/2006/relationships"),
                "Unknown relationship namespace"
            );
            require_attributes(tag, &[b"xmlns"])?;
            continue;
        }
        ensure!(
            tag.depth == 1 && tag.name == b"Relationship" && tag.kind == Kind::Empty,
            "Unknown sheet relationship structure"
        );
        require_attributes(tag, &[b"Id", b"Type", b"Target"])?;
        let id = tag.attr(b"Id")?.context("Missing relationship identity")?;
        ensure!(
            !id.is_empty() && identifiers.insert(id.to_vec()),
            "Duplicate relationship identity"
        );
        ensure!(tag.attr(b"Type")? == Some(b"http://schemas.openxmlformats.org/officeDocument/2006/relationships/printerSettings"),
                "Non-printer sheet dependency");
        let target = std::str::from_utf8(tag.attr(b"Target")?.context("Missing printer target")?)?;
        let name = target
            .strip_prefix("../printerSettings/")
            .context("Unknown printer target path")?;
        ensure!(
            !name.is_empty()
                && !name.contains("..")
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_')),
            "Noncanonical printer target"
        );
        targets.push(format!("xl/printerSettings/{name}"));
    }
    ensure!(root_count == 1, "Missing or duplicated relationship root");
    Ok(targets)
}

/// A candidate is descriptive only. Reading it cannot change Snapshot bounds.
pub(super) fn inspect(
    worksheet: &[u8],
    stylesheet: &[u8],
    minimum_foreground_bottom: u32,
) -> Result<CandidateProfile> {
    ensure!(
        worksheet.len() <= 64 * 1024 * 1024,
        "Oversized tail-profile worksheet"
    );
    super::shared_string_append::require_known_processing_instructions(worksheet)?;
    let styles = Styles::read(stylesheet)?;
    let layout = Layout::read(worksheet, &styles)?;
    let rows = read_rows(worksheet)?;
    let foreground = rows
        .iter()
        .filter(|row| row.has_content)
        .map(|row| row.index)
        .max()
        .unwrap_or(1)
        .max(layout.merge_bottom)
        .max(minimum_foreground_bottom);
    let retained_last_row = foreground
        .checked_add(1)
        .context("Foreground row overflow")?;
    let last_stored_row = rows.last().context("No stored rows")?.index;
    ensure!(
        retained_last_row < last_stored_row && last_stored_row < 1_048_576,
        "No finite empty tail with a default-row baseline"
    );
    let tail: Vec<_> = rows
        .iter()
        .filter(|row| row.index > retained_last_row)
        .collect();
    for row in &tail {
        ensure!(
            !row.has_content,
            "Tail contains nonempty or unknown cell content"
        );
        validate_row(row, &layout, &styles)?;
    }
    let probes = enumerate_probes(&layout, &tail, last_stored_row)?;
    ensure!(
        probes.len() <= MAX_PROBES,
        "Too many independent background contexts"
    );
    Ok(CandidateProfile {
        retained_last_row,
        last_stored_row,
        empty_tail_rows: tail.len(),
        probes,
        empty_query_domain: None,
    })
}

impl Styles {
    fn read(bytes: &[u8]) -> Result<Self> {
        ensure!(
            bytes.len() <= 8 * 1024 * 1024,
            "Oversized tail-profile stylesheet"
        );
        ensure!(
            style_identity::StyleIdentity::read(bytes)?.is_resolved(),
            "Unresolved stylesheet dependencies"
        );
        let styles = style_identity::blank_row_visual_styles(bytes)?;
        let solid_fills = style_identity::solid_fill_ids(bytes)?;
        // Rotation can move foreground glyphs outside their ordinary row prefix.
        // Keep this first family conservative even for unused rotated formats.
        let mut reader = Reader::<128>::new(bytes)?;
        while let Some(tag) = reader.next()? {
            if tag.local() == b"alignment" && tag.kind != Kind::End {
                ensure!(
                    matches!(tag.attr(b"textRotation")?, None | Some(b"0")),
                    "Rotated text is outside the flat-tail family"
                );
            }
        }
        Ok(Self {
            paint_supported: styles
                .iter()
                .map(|style| {
                    !style.has_visible_border
                        && (!style.has_visible_fill
                            || style
                                .fill_id
                                .is_some_and(|fill| solid_fills.contains(&fill)))
                })
                .collect(),
        })
    }

    fn require_plain_paint(&self, index: usize) -> Result<()> {
        ensure!(
            self.paint_supported.get(index) == Some(&true),
            "Unknown, bordered or non-solid background style {index}"
        );
        Ok(())
    }

    fn require_known_style(&self, index: usize) -> Result<()> {
        ensure!(
            index < self.paint_supported.len(),
            "Unknown cell style {index}"
        );
        Ok(())
    }
}

impl Layout {
    fn read(bytes: &[u8], styles: &Styles) -> Result<Self> {
        let mut result = Self {
            columns: vec![0; 16_384],
            default_descent: None,
            descent_namespace_known: false,
            merge_bottom: 1,
        };
        let mut assigned = vec![false; 16_384];
        let mut views = 0;
        let mut defaults = 0;
        let mut parents: Vec<&[u8]> = Vec::new();
        let mut sections = BTreeSet::new();
        let mut reader = Reader::<128>::new(bytes)?;
        while let Some(tag) = reader.next()? {
            if tag.kind == Kind::End {
                ensure!(
                    parents.pop() == Some(tag.name),
                    "Mismatched worksheet element"
                );
                continue;
            }
            ensure!(parents.len() == tag.depth, "Unexpected worksheet nesting");
            ensure!(
                known_child(parents.last().copied(), tag.name),
                "Unsupported worksheet nesting"
            );
            if tag.depth == 1 {
                ensure!(sections.insert(tag.name), "Duplicated worksheet section");
            }
            if tag.kind == Kind::Start {
                parents.push(tag.name);
            }
            if tag.depth == 0 {
                ensure!(
                    tag.name == b"worksheet" && tag.attr(b"xmlns")? == Some(MAIN_NS),
                    "Unknown worksheet namespace"
                );
                for attribute in Attributes::new(tag.attrs) {
                    let (name, _) = attribute?;
                    ensure!(
                        name == b"xmlns"
                            || name.starts_with(b"xmlns:")
                            || matches!(name, b"mc:Ignorable" | b"xr:uid"),
                        "Unknown worksheet-root attribute"
                    );
                }
                result.descent_namespace_known = tag.attr(b"xmlns:x14ac")? == Some(DESCENT_NS);
            } else {
                for attribute in Attributes::new(tag.attrs) {
                    let (name, _) = attribute?;
                    ensure!(!name.starts_with(b"xmlns"), "Local namespace rebinding");
                }
            }
            match tag.name {
                b"sheetPr" if tag.depth == 1 => {
                    require_attributes(tag, &[b"codeName"])?;
                }
                b"sheetView" if tag.depth == 2 => {
                    require_attributes(
                        tag,
                        &[
                            b"workbookViewId",
                            b"showGridLines",
                            b"view",
                            b"tabSelected",
                            b"zoomScale",
                            b"zoomScaleNormal",
                        ],
                    )?;
                    views += 1;
                    ensure!(
                        matches!(tag.attr(b"showGridLines")?, Some(b"0") | Some(b"false")),
                        "Gridlines are visible or unknown"
                    );
                    ensure!(
                        matches!(tag.attr(b"view")?, None | Some(b"normal")),
                        "Non-normal worksheet view"
                    );
                }
                b"sheetFormatPr" if tag.depth == 1 => {
                    require_attributes(
                        tag,
                        &[
                            b"baseColWidth",
                            b"defaultColWidth",
                            b"defaultRowHeight",
                            b"zeroHeight",
                            b"x14ac:dyDescent",
                        ],
                    )?;
                    defaults += 1;
                    ensure!(
                        matches!(tag.attr(b"zeroHeight")?, None | Some(b"0") | Some(b"false")),
                        "Default rows may be hidden"
                    );
                    let height: f64 = std::str::from_utf8(
                        tag.attr(b"defaultRowHeight")?
                            .context("Missing default row height")?,
                    )?
                    .parse()?;
                    ensure!(
                        height.is_finite() && height > 0.0 && height <= 409.5,
                        "Unknown default row geometry"
                    );
                    result.default_descent = tag.attr(b"x14ac:dyDescent")?.map(Vec::from);
                }
                b"col" if tag.depth == 2 => {
                    require_attributes(
                        tag,
                        &[
                            b"min",
                            b"max",
                            b"style",
                            b"width",
                            b"customWidth",
                            b"bestFit",
                            b"collapsed",
                            b"hidden",
                            b"outlineLevel",
                        ],
                    )?;
                    ensure!(
                        matches!(tag.attr(b"hidden")?, None | Some(b"0") | Some(b"false"))
                            && matches!(tag.attr(b"outlineLevel")?, None | Some(b"0")),
                        "Hidden or grouped columns"
                    );
                    for key in [b"customWidth".as_slice(), b"bestFit", b"collapsed"] {
                        ensure!(
                            matches!(
                                tag.attr(key)?,
                                None | Some(b"0") | Some(b"1") | Some(b"false") | Some(b"true")
                            ),
                            "Unknown column flag"
                        );
                    }
                    if let Some(width) = tag.attr(b"width")? {
                        let width: f64 = std::str::from_utf8(width)?.parse()?;
                        ensure!(
                            width.is_finite() && width > 0.0 && width <= 255.0,
                            "Unknown column width"
                        );
                    }
                    let first = number(tag, b"min")?;
                    let last = number(tag, b"max")?;
                    ensure!(
                        first > 0 && first <= last && last <= 16_384,
                        "Invalid column span"
                    );
                    let style = style_index(tag, b"style")?;
                    styles.require_plain_paint(style)?;
                    for column in first..=last {
                        let index = (column - 1) as usize;
                        ensure!(!assigned[index], "Overlapping column records");
                        assigned[index] = true;
                        result.columns[index] = style;
                    }
                }
                b"mergeCell" if tag.depth == 2 => {
                    require_attributes(tag, &[b"ref"])?;
                    let area = Rectangle::parse(std::str::from_utf8(
                        tag.attr(b"ref")?.context("Missing merged range")?,
                    )?)?;
                    result.merge_bottom = result.merge_bottom.max(area.bottom);
                }
                b"f" if tag.depth == 4 => {
                    // This first family has no formula-driven or externally
                    // refreshed display extent to infer from cached XML.
                    bail!("Formula-bearing sheets are outside the flat-tail family");
                }
                b"hyperlink" if tag.depth == 2 => {
                    require_attributes(
                        tag,
                        &[
                            b"ref",
                            b"location",
                            b"display",
                            b"tooltip",
                            b"r:id",
                            b"xr:uid",
                        ],
                    )?;
                    let area = Rectangle::parse(std::str::from_utf8(
                        tag.attr(b"ref")?.context("Missing hyperlink range")?,
                    )?)?;
                    // Retain hyperlink-bearing rows even if their cells have
                    // no stored value; they are not plain background contexts.
                    result.merge_bottom = result.merge_bottom.max(area.bottom);
                }
                b"c" if tag.depth == 3 => {
                    require_attributes(tag, &[b"r", b"s", b"t"])?;
                    styles.require_known_style(style_index(tag, b"s")?)?;
                }
                b"row" if tag.depth == 2 => styles.require_known_style(style_index(tag, b"s")?)?,
                _ => {}
            }
        }
        ensure!(parents.is_empty(), "Unclosed worksheet elements");
        styles.require_plain_paint(0)?;
        ensure!(
            views > 0 && defaults == 1,
            "Missing or duplicated sheet view/defaults"
        );
        Ok(result)
    }
}

fn known_child(parent: Option<&[u8]>, child: &[u8]) -> bool {
    let allowed: &[&[u8]] = match parent {
        None => &[b"worksheet"],
        Some(b"worksheet") => &[
            b"sheetPr",
            b"dimension",
            b"sheetViews",
            b"sheetFormatPr",
            b"cols",
            b"sheetData",
            b"mergeCells",
            b"hyperlinks",
            b"pageMargins",
            b"pageSetup",
            b"ignoredErrors",
        ],
        Some(b"sheetPr") => &[b"tabColor", b"outlinePr", b"pageSetUpPr"],
        Some(b"sheetViews") => &[b"sheetView"],
        Some(b"sheetView") => &[b"pane", b"selection"],
        Some(b"cols") => &[b"col"],
        Some(b"sheetData") => &[b"row"],
        Some(b"row") => &[b"c"],
        Some(b"c") => &[b"v", b"f", b"is"],
        Some(b"is") => &[b"t", b"r", b"rPh", b"phoneticPr"],
        Some(b"r") => &[b"rPr", b"t"],
        Some(b"rPh") => &[b"t"],
        Some(b"rPr") => &[
            b"b",
            b"i",
            b"sz",
            b"color",
            b"rFont",
            b"family",
            b"charset",
            b"scheme",
            b"u",
            b"strike",
            b"outline",
            b"shadow",
            b"condense",
            b"extend",
            b"vertAlign",
        ],
        Some(b"mergeCells") => &[b"mergeCell"],
        Some(b"hyperlinks") => &[b"hyperlink"],
        Some(b"ignoredErrors") => &[b"ignoredError"],
        _ => &[],
    };
    allowed.contains(&child)
}

fn require_attributes(tag: Tag<'_>, allowed: &[&[u8]]) -> Result<()> {
    let mut seen = BTreeSet::new();
    for attribute in Attributes::new(tag.attrs) {
        let (name, _) = attribute?;
        ensure!(
            seen.insert(name) && allowed.contains(&name),
            "Unknown or duplicate attribute"
        );
    }
    Ok(())
}

fn number(tag: Tag<'_>, attribute: &[u8]) -> Result<u32> {
    Ok(std::str::from_utf8(tag.attr(attribute)?.context("Missing coordinate")?)?.parse()?)
}

fn style_index(tag: Tag<'_>, attribute: &[u8]) -> Result<usize> {
    tag.attr(attribute)?
        .map(|value| Ok(std::str::from_utf8(value)?.parse()?))
        .unwrap_or(Ok(0))
}

fn read_rows(bytes: &[u8]) -> Result<Vec<Row>> {
    let mut rows: Vec<Row> = Vec::new();
    let mut in_data = false;
    let mut in_row = false;
    let mut previous_end = 0;
    let mut reader = Reader::<128>::new(bytes)?;
    while let Some(tag) = reader.next()? {
        if in_row
            && !bytes[previous_end..tag.start]
                .iter()
                .all(u8::is_ascii_whitespace)
        {
            rows.last_mut()
                .context("Row text without a row")?
                .has_content = true;
        }
        previous_end = tag.end;
        if tag.name == b"sheetData" && tag.depth == 1 {
            in_data = tag.kind == Kind::Start;
            continue;
        }
        if !in_data {
            continue;
        }
        if tag.name == b"row" && tag.depth == 2 && tag.kind == Kind::End {
            in_row = false;
        }
        if tag.kind == Kind::End {
            continue;
        }
        if tag.name == b"row" && tag.depth == 2 {
            let index = number(tag, b"r")?;
            ensure!(
                index > 0
                    && index <= 1_048_576
                    && rows.last().is_none_or(|previous| previous.index < index),
                "Invalid or unordered row coordinate"
            );
            let attributes = Attributes::new(tag.attrs)
                .map(|attribute| {
                    let (name, value) = attribute?;
                    Ok((
                        String::from_utf8(name.to_vec())?,
                        String::from_utf8(value.to_vec())?,
                    ))
                })
                .collect::<Result<Vec<_>>>()?;
            rows.push(Row {
                index,
                attributes,
                empty_cells: Vec::new(),
                has_content: false,
            });
            in_row = tag.kind == Kind::Start;
            ensure!(
                rows.len() <= MAX_STORED_ROWS,
                "Too many stored rows for this family"
            );
        } else if tag.depth == 3 {
            let row = rows.last_mut().context("Cell without a stored row")?;
            ensure!(tag.name == b"c", "Unknown row child");
            let reference =
                std::str::from_utf8(tag.attr(b"r")?.context("Cell coordinate missing")?)?;
            let area = Rectangle::parse(reference)?;
            ensure!(
                area.top == row.index
                    && area.bottom == row.index
                    && area.left == area.right
                    && area.left > 0
                    && area.left <= 16_384,
                "Cell coordinate does not match row"
            );
            if tag.kind != Kind::Empty || tag.attr(b"t")?.is_some() {
                row.has_content = true;
                continue;
            }
            ensure!(
                row.empty_cells
                    .last()
                    .is_none_or(|(column, _)| *column < area.left),
                "Unordered empty cells"
            );
            row.empty_cells.push((area.left, style_index(tag, b"s")?));
        }
    }
    Ok(rows)
}

fn validate_row(row: &Row, layout: &Layout, styles: &Styles) -> Result<()> {
    let mut seen = BTreeSet::new();
    for (name, value) in &row.attributes {
        ensure!(seen.insert(name), "Duplicated row attribute");
        match name.as_str() {
            "r" | "spans" => {}
            "s" => styles.require_plain_paint(value.parse()?)?,
            "customFormat" if ["0", "1", "false", "true"].contains(&value.as_str()) => {}
            "x14ac:dyDescent"
                if layout.descent_namespace_known
                    && layout.default_descent.as_deref() == Some(value.as_bytes()) => {}
            _ => bail!("Unknown or non-default empty-row geometry/metadata"),
        }
    }
    for (_, style) in &row.empty_cells {
        styles.require_plain_paint(*style)?;
    }
    Ok(())
}

fn enumerate_probes(layout: &Layout, rows: &[&Row], last_row: u32) -> Result<Vec<Probe>> {
    let mut column_groups: BTreeMap<usize, Vec<u32>> = BTreeMap::new();
    for (index, style) in layout.columns.iter().enumerate() {
        column_groups
            .entry(*style)
            .or_default()
            .push(index as u32 + 1);
    }
    let mut requests = BTreeMap::new();
    for (style, columns) in &column_groups {
        requests.insert(
            (ContextKind::DefaultRow, *style),
            (last_row + 1, columns[0]),
        );
    }
    for row in rows {
        let mut attributes: Vec<_> = row
            .attributes
            .iter()
            .filter(|(name, _)| name != "r" && name != "spans")
            .cloned()
            .collect();
        attributes.sort();
        let explicit: BTreeSet<_> = row.empty_cells.iter().map(|(column, _)| *column).collect();
        for (style, columns) in &column_groups {
            let key = (
                ContextKind::EmptyRow {
                    attributes: attributes.clone(),
                },
                *style,
            );
            if !requests.contains_key(&key) {
                if let Some(column) = columns.iter().find(|column| !explicit.contains(column)) {
                    requests.insert(key, (row.index, *column));
                }
            }
        }
        for (column, style) in &row.empty_cells {
            requests
                .entry((
                    ContextKind::EmptyCell {
                        row_attributes: attributes.clone(),
                        style: *style,
                    },
                    layout.columns[(*column - 1) as usize],
                ))
                .or_insert((row.index, *column));
        }
        ensure!(
            requests.len() <= MAX_PROBES,
            "Too many independent background contexts"
        );
    }
    Ok(requests
        .into_iter()
        .map(|((context, column_style), (row, column))| Probe {
            context,
            column_style,
            cell: Rectangle {
                top: row,
                bottom: row,
                left: column,
                right: column,
            }
            .address(),
        })
        .collect())
}

#[cfg(test)]
#[path = "flat_blank_tail_tests.rs"]
mod tests;

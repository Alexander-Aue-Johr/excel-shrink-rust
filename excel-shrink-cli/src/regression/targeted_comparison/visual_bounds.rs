//! Visible formatting contributes to the validation extent even without cell values.
use super::content_bounds::{include, Rectangle};
use crate::regression::xml_views::{Attributes, Kind, Tag};
use anyhow::{Context, Result};
use excel_shrink_core::models::{CenteredTextSpan, ColumnDefinition, ColumnRangeMap, Xf};
use std::collections::BTreeSet;

pub(super) struct VisualBounds<'a> {
    styles: &'a [Xf],
    has_centered_styles: bool,
    centered_span: CenteredTextSpan,
    pending_cell: Option<PendingCell>,
    columns: ColumnRangeMap,
    column_bounds: Option<Rectangle>,
    explicit_cells: Option<Rectangle>,
    row_styles: BTreeSet<usize>,
    column_styles: BTreeSet<usize>,
    band_bottom: u32,
    band_right: u32,
    row_styles_known: bool,
    row_bounds: Option<Rectangle>,
    columns_known: bool,
    pending_row: Option<PendingRow>,
    rows_started: bool,
    descent_namespace_known: bool,
    inheritance_namespace_known: bool,
    default_descent: Option<Vec<u8>>,
    pub redundant_inherited_rows: bool,
    pub bounds: Option<Rectangle>,
}

struct PendingRow {
    index: u32,
    redundant: bool,
    explicit_cells: Option<Rectangle>,
    visible_cells: Option<Rectangle>,
}

struct PendingCell {
    row: u32,
    column: u32,
    centered: bool,
    has_content: bool,
}

impl<'a> VisualBounds<'a> {
    pub fn new(styles: &'a [Xf]) -> Self {
        Self {
            styles,
            has_centered_styles: styles.iter().any(|style| style.centers_across_selection),
            centered_span: CenteredTextSpan::default(),
            pending_cell: None,
            columns: ColumnRangeMap::default(),
            column_bounds: None,
            explicit_cells: None,
            row_styles: BTreeSet::new(),
            column_styles: BTreeSet::new(),
            band_bottom: 1,
            band_right: 1,
            row_styles_known: true,
            row_bounds: None,
            columns_known: true,
            pending_row: None,
            rows_started: false,
            descent_namespace_known: false,
            inheritance_namespace_known: false,
            default_descent: None,
            redundant_inherited_rows: false,
            bounds: None,
        }
    }

    /// Descent is qualified only with the known namespace and an identical default.
    /// Row-local declarations and unfamiliar row/cell attributes retain their extent.
    pub fn observe_defaults(&mut self, tag: Tag<'_>) -> Result<()> {
        if tag.kind == Kind::End {
            return Ok(());
        }
        if tag.name == b"worksheet" && tag.depth == 0 {
            self.inheritance_namespace_known = tag.attr(b"xmlns")?
                == Some(b"http://schemas.openxmlformats.org/spreadsheetml/2006/main");
            self.descent_namespace_known = tag.attr(b"xmlns:x14ac")?
                == Some(b"http://schemas.microsoft.com/office/spreadsheetml/2009/9/ac");
        } else if tag.attr(b"xmlns:x14ac")?.is_some() {
            self.descent_namespace_known = false;
        }
        if tag.depth > 0 && tag.attr(b"xmlns")?.is_some() {
            self.inheritance_namespace_known = false;
        }
        if tag.name == b"sheetFormatPr" && tag.depth == 1 {
            self.default_descent = tag.attr(b"x14ac:dyDescent")?.map(Vec::from);
        }
        Ok(())
    }

    fn default_row_attributes(&self, tag: Tag<'_>) -> Result<bool> {
        for attribute in Attributes::new(tag.attrs) {
            let (name, value) = attribute?;
            match name {
                b"r" | b"spans" => {}
                b"x14ac:dyDescent"
                    if self.descent_namespace_known
                        && self.default_descent.as_deref() == Some(value) => {}
                _ => return Ok(false),
            }
        }
        Ok(tag.name == b"row" && self.inheritance_namespace_known)
    }

    pub fn observe_row_structure(&mut self, tag: Tag<'_>) {
        if tag.name == b"row" && tag.kind == Kind::End {
            self.finish_row();
        } else if !matches!(tag.name, b"row" | b"c" | b"v" | b"f" | b"is") {
            if let Some(row) = &mut self.pending_row {
                row.redundant = false;
            }
        }
    }

    pub fn observe_row_text(&mut self, bytes: &[u8]) {
        if !bytes.iter().all(u8::is_ascii_whitespace) {
            if let Some(row) = &mut self.pending_row {
                row.redundant = false;
            }
        }
    }

    fn inherited_blank_cell(&self, tag: Tag<'_>, column: u32) -> Result<bool> {
        if tag.name != b"c" || tag.kind != Kind::Empty || !self.columns_known {
            return Ok(false);
        }
        for attribute in Attributes::new(tag.attrs) {
            if !matches!(attribute?.0, b"r" | b"s") {
                return Ok(false);
            }
        }
        let index = tag
            .attr(b"s")?
            .map(|value| -> Result<usize> { Ok(std::str::from_utf8(value)?.parse()?) })
            .transpose()?
            .unwrap_or(0);
        let explicit = self.styles.get(index);
        let inherited = self
            .columns
            .get(column)
            .and_then(|definition| definition.cell_xf.as_ref());
        Ok(
            explicit.is_some_and(|style| style.non_font_style_id.is_some())
                && explicit == inherited,
        )
    }

    fn finish_row(&mut self) {
        let Some(row) = self.pending_row.take() else {
            return;
        };
        if row.redundant {
            self.redundant_inherited_rows |= row.explicit_cells.is_some();
            return;
        }
        self.band_bottom = self
            .band_bottom
            .max(row.index.saturating_add(1).min(1_048_576));
        if let Some(area) = row.explicit_cells {
            include(&mut self.explicit_cells, area.top, area.left);
            include(&mut self.explicit_cells, area.bottom, area.right);
        }
        if let Some(area) = row.visible_cells {
            self.include_rectangle(area.top, area.left, area.bottom, area.right);
        }
    }

    /// Row and column formats apply beyond explicitly serialized cells.
    /// Unknown styles remain potential visual content instead of proving an empty tail.
    pub fn observe(&mut self, tag: Tag<'_>) -> Result<()> {
        if self.has_centered_styles {
            self.observe_centered_span(tag)?;
        }
        if tag.kind == Kind::End {
            return Ok(());
        }
        let row_style = if tag.local() == b"row" {
            let custom_format = tag.attr(b"customFormat")?;
            self.row_styles_known &= matches!(
                custom_format,
                None | Some(b"0") | Some(b"1") | Some(b"false") | Some(b"true")
            );
            let explicit = tag
                .attr(b"s")?
                .map(|value| -> Result<usize> { Ok(std::str::from_utf8(value)?.parse()?) })
                .transpose()?;
            // CT_Row.s defaults to zero, including a custom format with no s attribute.
            explicit.or_else(|| crate::regression::xml_views::truth(custom_format).then_some(0))
        } else {
            None
        };
        match tag.local() {
            b"col" => {
                if self.rows_started {
                    self.inheritance_namespace_known = false;
                    if let Some(row) = &mut self.pending_row {
                        row.redundant = false;
                    }
                }
                self.columns_known &= tag.name == b"col" && tag.kind == Kind::Empty;
                let number = |name| -> Result<u32> {
                    Ok(
                        std::str::from_utf8(tag.attr(name)?.context("Missing column boundary")?)?
                            .parse()?,
                    )
                };
                let style = tag
                    .attr(b"style")?
                    .map(|value| -> Result<usize> { Ok(std::str::from_utf8(value)?.parse()?) })
                    .transpose()?;
                self.column_styles.insert(style.unwrap_or(0));
                let first = number(b"min")?;
                let last = number(b"max")?;
                self.band_right = self.band_right.max(first);
                if last < 16_384 {
                    self.band_right = self.band_right.max(last + 1);
                }
                self.columns.add(ColumnDefinition {
                    min: first,
                    max: last,
                    cell_xf: style.and_then(|index| self.styles.get(index)).cloned(),
                    hidden: crate::regression::xml_views::truth(tag.attr(b"hidden")?),
                });
            }
            b"row" => {
                self.finish_row();
                if !self.rows_started {
                    self.columns.finalize();
                    self.rows_started = true;
                }
                let row: u32 =
                    std::str::from_utf8(tag.attr(b"r")?.context("Missing row coordinate")?)?
                        .parse()?;
                self.pending_row = Some(PendingRow {
                    index: row,
                    redundant: self.default_row_attributes(tag)? && self.columns_known,
                    explicit_cells: None,
                    visible_cells: None,
                });
                if let Some(index) = row_style {
                    self.row_styles.insert(index);
                }
            }
            b"c" => {
                let address =
                    std::str::from_utf8(tag.attr(b"r")?.context("Missing cell coordinate")?)?;
                let (row, column) = super::conditional_formatting::cell_address(address)
                    .context("Invalid cell coordinate")?;
                let inherited = self.pending_row.as_ref().is_some_and(|row| row.redundant)
                    && self.inherited_blank_cell(tag, column)?;
                if let Some(pending) = &mut self.pending_row {
                    pending.redundant &= inherited && pending.index == row;
                    include(&mut pending.explicit_cells, row, column);
                } else {
                    include(&mut self.explicit_cells, row, column);
                }
            }
            _ => {}
        }
        let attribute = if tag.local() == b"col" {
            b"style".as_slice()
        } else {
            b"s"
        };
        let style = if tag.local() == b"row" {
            row_style
        } else {
            tag.attr(attribute)?
                .map(|value| -> Result<usize> { Ok(std::str::from_utf8(value)?.parse()?) })
                .transpose()?
        };
        let Some(index) = style else {
            return Ok(());
        };
        if self
            .styles
            .get(index)
            .is_some_and(|xf| !xf.has_visible_fill && !xf.has_visible_border)
        {
            return Ok(());
        }
        match tag.local() {
            b"c" => {
                let address = std::str::from_utf8(
                    tag.attr(b"r")?.context("Missing styled cell coordinate")?,
                )?;
                let (row, column) = super::conditional_formatting::cell_address(address)
                    .filter(|(row, column)| *row > 0 && *column > 0)
                    .context("Invalid styled cell coordinate")?;
                if let Some(pending) = &mut self.pending_row {
                    include(&mut pending.visible_cells, row, column);
                } else {
                    include(&mut self.bounds, row, column);
                }
            }
            b"row" if crate::regression::xml_views::truth(tag.attr(b"customFormat")?) => {
                let row: u32 =
                    std::str::from_utf8(tag.attr(b"r")?.context("Missing styled row")?)?.parse()?;
                include(&mut self.row_bounds, row, 1);
                include(&mut self.row_bounds, row, 16_384);
            }
            b"col" => {
                let left: u32 =
                    std::str::from_utf8(tag.attr(b"min")?.context("Missing column start")?)?
                        .parse()?;
                let right: u32 =
                    std::str::from_utf8(tag.attr(b"max")?.context("Missing column end")?)?
                        .parse()?;
                include(&mut self.column_bounds, 1, left);
                include(&mut self.column_bounds, 1_048_576, right);
            }
            _ => {}
        }
        Ok(())
    }

    /// Reuse the shrinker's span rule so centered text can extend past value cells.
    fn observe_centered_span(&mut self, tag: Tag<'_>) -> Result<()> {
        if tag.local() == b"c" {
            if tag.kind == Kind::End {
                self.finish_centered_cell();
                return Ok(());
            }
            let address = std::str::from_utf8(tag.attr(b"r")?.context("Missing cell coordinate")?)?;
            let (row, column) = super::conditional_formatting::cell_address(address)
                .context("Invalid cell coordinate")?;
            let style = tag
                .attr(b"s")?
                .map(|index| -> Result<usize> { Ok(std::str::from_utf8(index)?.parse()?) })
                .transpose()?;
            self.pending_cell = Some(PendingCell {
                row,
                column,
                has_content: false,
                centered: style
                    .and_then(|index| self.styles.get(index))
                    .is_some_and(|style| style.centers_across_selection),
            });
            if tag.kind == Kind::Empty {
                self.finish_centered_cell();
            }
        } else if tag.kind != Kind::End && matches!(tag.local(), b"v" | b"f" | b"is") {
            if let Some(cell) = &mut self.pending_cell {
                cell.has_content = true;
            }
        }
        Ok(())
    }

    fn finish_centered_cell(&mut self) {
        if let Some(cell) = self.pending_cell.take() {
            if self.centered_span.observe_cell(
                cell.row,
                cell.column,
                cell.centered,
                cell.has_content,
            ) {
                include(&mut self.bounds, cell.row, cell.column);
            }
        }
    }

    pub fn include_rectangle(&mut self, top: u32, left: u32, bottom: u32, right: u32) {
        include(&mut self.bounds, top, left);
        include(&mut self.bounds, bottom, right);
    }

    /// Inherited fills and borders repeat beyond their last finite transition. Preserve
    /// every explicit cell and transition, plus one tail row/column. Gridline
    /// visibility is sheet-wide, so it adds no transition in the repeating tail.
    /// Unsupported worksheet features retain their fallback.
    pub fn finish_background_bands(
        &mut self,
        solid_fills: &BTreeSet<u32>,
        finite: Rectangle,
        allowed: bool,
    ) -> bool {
        self.finish_row();
        if !allowed
            || !self.columns_known
            || !self.row_styles_known
            || (self.column_bounds.is_none() && self.row_bounds.is_none())
        {
            return false;
        }
        let supported = std::iter::once(&0)
            .chain(self.column_styles.iter())
            .chain(self.row_styles.iter())
            .all(|index| {
                self.styles.get(*index).is_some_and(|style| {
                    !style.has_visible_fill
                        || style
                            .fill_id
                            .is_some_and(|fill| solid_fills.contains(&fill))
                })
            });
        let column_border = std::iter::once(&0)
            .chain(self.column_styles.iter())
            .any(|index| {
                self.styles
                    .get(*index)
                    .is_some_and(|style| style.has_visible_border)
            });
        if !supported {
            return false;
        }
        self.columns.finalize();
        // Unfilled columns leave each solid row background unchanged across width
        // and font boundaries. Explicit cells and finite fill transitions stay below.
        let columns_without_fill =
            std::iter::once(&0)
                .chain(self.column_styles.iter())
                .all(|index| {
                    self.styles
                        .get(*index)
                        .is_some_and(|style| !style.has_visible_fill)
                });
        let uniform_column_fill = self
            .columns
            .uniform_background_fill()
            .is_some_and(|fill| solid_fills.contains(&fill));
        let row_border = self.row_styles.iter().any(|index| {
            self.styles
                .get(*index)
                .is_some_and(|style| style.has_visible_border)
        });
        let right = if row_border || column_border {
            // Keep every inherited border transition and its following column.
            // Beyond the finite row/column records, the same default geometry
            // and border pattern repeat. Explicit overrides remain below.
            finite.right.max(self.band_right)
        } else if columns_without_fill || uniform_column_fill {
            finite.right.saturating_add(1).min(16_384)
        } else {
            finite.right.max(self.band_right)
        };
        self.include_rectangle(1, 1, finite.bottom.max(self.band_bottom), right);
        if let Some(bounds) = self.explicit_cells {
            self.include_rectangle(bounds.top, bounds.left, bounds.bottom, bounds.right);
        }
        true
    }

    /// A proven solid background has no finite lower or right edge to capture.
    /// Keep every serialized cell, merge/content extent and a background sample.
    pub fn finish_columns(
        &mut self,
        solid_fills: &BTreeSet<u32>,
        finite: Rectangle,
        allow_uniform: bool,
    ) {
        self.finish_row();
        self.columns.finalize();
        let uniform = allow_uniform
            && self.columns_known
            && self.row_styles_known
            && self.columns.uniform_background_fill().is_some_and(|fill| {
                solid_fills.contains(&fill)
                    && self.row_styles.iter().all(|index| {
                        self.styles.get(*index).is_some_and(|style| {
                            style.fill_id == Some(fill)
                                && style.has_visible_fill
                                && !style.has_visible_border
                        })
                    })
            });
        let bounds = if uniform {
            self.include_rectangle(finite.top, finite.left, finite.bottom, finite.right);
            self.explicit_cells
        } else {
            self.column_bounds
        };
        if let Some(bounds) = bounds {
            self.include_rectangle(bounds.top, bounds.left, bounds.bottom, bounds.right);
        }
        if !uniform {
            if let Some(bounds) = self.row_bounds {
                self.include_rectangle(bounds.top, bounds.left, bounds.bottom, bounds.right);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::regression::xml_views::Reader;

    #[test]
    fn horizontal_fill_overrides_are_qualified_only_on_wholly_empty_rows() -> Result<()> {
        let styles_xml = br#"<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fills><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill><fill><patternFill patternType="solid"><fgColor rgb="FFFFFFFF"/></patternFill></fill></fills><cellXfs><xf fontId="0" fillId="0" borderId="0"/><xf fontId="0" fillId="2" borderId="0" xfId="0" applyFill="1"/><xf fontId="0" fillId="2" borderId="0" xfId="0" applyFill="1" applyAlignment="1"><alignment horizontal="fill"/></xf></cellXfs></styleSheet>"#;
        let original_styles = excel_shrink_core::styles::parse_xfs(styles_xml)?;
        assert_ne!(original_styles[1], original_styles[2]);
        let styles = super::super::style_identity::blank_row_visual_styles(styles_xml)?;
        assert_eq!(styles[1], styles[2]);
        for (content, pruned) in [("", true), (r#"<c r="A50000" s="2"><v>1</v></c>"#, false)] {
            let xml = format!(
                r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><cols><col min="1" max="16384" style="1"/></cols><sheetData><row r="50000">{content}<c r="B50000" s="2"/></row></sheetData></worksheet>"#
            );
            let mut bounds = VisualBounds::new(&styles);
            let mut reader = Reader::<32>::new(xml.as_bytes())?;
            while let Some(tag) = reader.next()? {
                bounds.observe_defaults(tag)?;
                bounds.observe_row_structure(tag);
                bounds.observe(tag)?;
            }
            assert!(bounds.finish_background_bands(
                &BTreeSet::from([2]),
                Rectangle::parse("A1:B3")?,
                true
            ));
            assert_eq!(bounds.redundant_inherited_rows, pruned);
            assert_eq!(
                bounds.bounds.unwrap().bottom,
                if pruned { 3 } else { 50001 }
            );
        }
        Ok(())
    }

    /// Native oracle 173 verifies identical inherited formatting and distinct
    /// row-format, empty-font, fill and height counterexamples independently.
    #[test]
    fn blank_column_inheritance_requires_a_closed_default_row() -> Result<()> {
        let fill = Xf {
            non_font_style_id: Some(1),
            font_id: Some(0),
            fill_id: Some(2),
            has_visible_fill: true,
            apply_fill: true,
            ..Default::default()
        };
        let styles = [
            Xf::default(),
            fill.clone(),
            Xf {
                font_id: Some(2),
                ..fill.clone()
            },
            Xf {
                non_font_style_id: Some(2),
                ..fill
            },
        ];
        for (row_attributes, cell, pruned) in [
            ("", r#"<c r="B1048575" s="1"/>"#, true),
            (
                r#"spans="2:2" x14ac:dyDescent="0.25""#,
                r#"<c r="B1048575" s="1"/>"#,
                true,
            ),
            (
                r#"x14ac:dyDescent="0.3""#,
                r#"<c r="B1048575" s="1"/>"#,
                false,
            ),
            (
                r#"ht="15" customHeight="1""#,
                r#"<c r="B1048575" s="1"/>"#,
                false,
            ),
            (
                r#"s="1" customFormat="1""#,
                r#"<c r="B1048575" s="1"/>"#,
                false,
            ),
            (r#"hidden="1""#, r#"<c r="B1048575" s="1"/>"#, false),
            (r#"outlineLevel="1""#, r#"<c r="B1048575" s="1"/>"#, false),
            ("", r#"<c r="B1048575" s="2"/>"#, false),
            ("", r#"<c r="B1048575" s="3"/>"#, false),
            ("", r#"<c r="B1048575" s="1" t="n"/>"#, false),
            ("", r#"<c r="B1048575" s="1"/><extLst/>"#, false),
            ("", r#"<c r="B1048575" s="1"></c>"#, false),
            ("", r#"<c r="B1048575" s="1"><v>1</v></c>"#, false),
            ("", r#"<c r="B1048575" s="1"><f>NOW()</f></c>"#, false),
            (
                "",
                r#"<c r="A1048575" s="1"><v>1</v></c><c r="B1048575" s="1"/>"#,
                false,
            ),
            (
                r#"xmlns:x14ac="urn:foreign" x14ac:dyDescent="0.25""#,
                r#"<c r="B1048575" s="1"/>"#,
                false,
            ),
            (
                "",
                r#"<c r="B1048575" s="1" xmlns:x14ac="urn:foreign"/>"#,
                false,
            ),
        ] {
            let xml = format!(
                r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:x14ac="http://schemas.microsoft.com/office/spreadsheetml/2009/9/ac"><sheetFormatPr defaultRowHeight="15" x14ac:dyDescent="0.25"/><cols><col min="1" max="16384" style="1"/></cols><sheetData><row r="2"><c r="A2" s="1"><v>1</v></c></row><row r="1048575" {row_attributes}>{cell}</row></sheetData></worksheet>"#
            );
            let mut bounds = VisualBounds::new(&styles);
            let mut reader = Reader::<32>::new(xml.as_bytes())?;
            while let Some(tag) = reader.next()? {
                bounds.observe_defaults(tag)?;
                bounds.observe_row_structure(tag);
                bounds.observe(tag)?;
            }
            assert!(bounds.finish_background_bands(
                &BTreeSet::from([2]),
                Rectangle::parse("A1:B3")?,
                true,
            ));
            assert_eq!(
                bounds.redundant_inherited_rows, pruned,
                "{row_attributes}: {cell}"
            );
            assert_eq!(
                bounds.bounds.unwrap().bottom,
                if pruned { 3 } else { 1_048_576 },
                "{row_attributes}: {cell}"
            );
        }
        Ok(())
    }

    #[test]
    fn inherited_blank_descent_requires_its_known_default_namespace() -> Result<()> {
        let fill = Xf {
            non_font_style_id: Some(1),
            fill_id: Some(2),
            has_visible_fill: true,
            ..Default::default()
        };
        let styles = [Xf::default(), fill];
        for (namespace, default_descent, data_namespace) in [
            ("urn:foreign", r#"x14ac:dyDescent="0.25""#, ""),
            (
                "http://schemas.microsoft.com/office/spreadsheetml/2009/9/ac",
                "",
                "",
            ),
            (
                "http://schemas.microsoft.com/office/spreadsheetml/2009/9/ac",
                r#"x14ac:dyDescent="0.25""#,
                r#"xmlns:x14ac="urn:foreign""#,
            ),
        ] {
            let xml = format!(
                r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:x14ac="{namespace}"><sheetFormatPr {default_descent}/><col min="1" max="16384" style="1"/><sheetData {data_namespace}><row r="1048575" x14ac:dyDescent="0.25"><c r="B1048575" s="1"/></row></sheetData></worksheet>"#
            );
            let mut bounds = VisualBounds::new(&styles);
            let mut reader = Reader::<32>::new(xml.as_bytes())?;
            while let Some(tag) = reader.next()? {
                bounds.observe_defaults(tag)?;
                bounds.observe_row_structure(tag);
                bounds.observe(tag)?;
            }
            assert!(bounds.finish_background_bands(
                &BTreeSet::from([2]),
                Rectangle::parse("A1:B3")?,
                true
            ));
            assert!(!bounds.redundant_inherited_rows);
            assert_eq!(bounds.bounds.unwrap().bottom, 1_048_576);
        }
        Ok(())
    }

    #[test]
    fn uniform_background_ignores_distant_width_boundaries_but_keeps_overrides() -> Result<()> {
        let fill = Xf {
            fill_id: Some(2),
            has_visible_fill: true,
            apply_fill: true,
            ..Default::default()
        };
        let styles = [
            Xf::default(),
            fill.clone(),
            fill,
            Xf {
                has_visible_border: true,
                ..Default::default()
            },
        ];
        for (extra, allowed, expected, right) in [
            ("", true, true, 11),
            (r#"<c r="AZ30" s="3"/>"#, true, true, 52),
            ("", false, false, 0),
            (r#"<row r="30" s="99" customFormat="1"/>"#, true, false, 0),
        ] {
            let xml = format!(
                r#"<col min="1" max="256" width="9" style="1"/><col min="257" max="16384" width="15" style="2"/><c r="J20"/>{extra}"#
            );
            let mut bounds = VisualBounds::new(&styles);
            let mut reader = Reader::<32>::new(xml.as_bytes())?;
            while let Some(tag) = reader.next()? {
                bounds.observe(tag)?;
            }
            assert_eq!(
                bounds.finish_background_bands(
                    &BTreeSet::from([2]),
                    Rectangle::parse("A1:J20")?,
                    allowed,
                ),
                expected
            );
            if expected {
                assert_eq!(bounds.bounds.unwrap().right, right);
                assert!(bounds.bounds.unwrap().bottom >= 20);
            }
        }
        Ok(())
    }

    /// anbau-gartenbaugewaechse-2030224169005.xlsx, including sheet 1901.01.
    /// Repeated width records outside A1:J166 inflated the live plan to 16,101
    /// regions. Rebuilt XML partners must retain all cells but bound the background.
    #[test]
    #[ignore = "requires ANBAU_BACKGROUND_FIXTURE with retained rebuilt XLSX partners"]
    fn retained_anbau_uniform_background_bounds_capture_selection() -> Result<()> {
        use super::super::{
            capture_layout,
            content_bounds::ContentBounds,
            layout_candidates,
            xml_changes::{cell_candidates, Snapshot},
        };
        let root = std::path::PathBuf::from(std::env::var("ANBAU_BACKGROUND_FIXTURE")?);
        let left = Snapshot::read(&root.join("OR-rebuilt.xlsx"))?;
        let right = Snapshot::read(&root.join("SDR-rebuilt.xlsx"))?;
        assert!(left.sheets["1901.01"].visual_bounds.unwrap().right < 20);
        let mut bounds = ContentBounds::default();
        bounds.include(&left);
        bounds.include(&right);
        let mut candidates = cell_candidates(&left.content_changes(&right)?.0);
        layout_candidates::select(&left, &right, &bounds, &mut candidates)?;
        let (selected, _) = bounds.select(&candidates)?;
        let coalesced = capture_layout::coalesce(&selected)?;
        assert_eq!(coalesced.len(), 164);
        Ok(())
    }

    /// Municipal-finance Inquire output, GENESIS-Online. Its mixed drawing
    /// objects still require qualification before background-tail sampling.
    #[test]
    #[ignore = "requires GENESIS_BACKGROUND_FIXTURE with retained rebuilt XLSX partners"]
    fn retained_genesis_drawing_keeps_background_fallback() -> Result<()> {
        use super::super::xml_changes::Snapshot;
        let root = std::path::PathBuf::from(std::env::var("GENESIS_BACKGROUND_FIXTURE")?);
        let original = Snapshot::read(&root.join("OR-rebuilt.xlsx"))?;
        let sheet = &original.sheets["GENESIS-Online"];
        assert!(!sheet.background_tail_sampling);
        let bounds = sheet.visual_bounds.unwrap();
        assert_eq!(bounds.right, 16_384);
        assert_eq!(bounds.bottom, 1_048_576);
        Ok(())
    }

    /// kulturfinanzbericht-gesamtmaterial-1023003229005.xlsx, Tabelle 8.2-1.
    /// Repeated width/font records up to XFD added 125 far-tail grey-band findings.
    /// Native v15 selection needs one sheet region instead of 127; all 350
    /// selected workbook regions compare equal. The independent A1:BP114
    /// reference also remains pixel-identical.
    #[test]
    fn unfilled_column_widths_do_not_bound_solid_row_backgrounds() -> Result<()> {
        let styles = [
            Xf::default(),
            Xf {
                font_id: Some(5),
                ..Default::default()
            },
            Xf {
                fill_id: Some(2),
                has_visible_fill: true,
                apply_fill: true,
                ..Default::default()
            },
            Xf {
                has_visible_border: true,
                ..Default::default()
            },
        ];
        for (extra, expected_right, sampled) in [
            ("", 68, true),
            (r#"<c r="ZA42" s="3"/>"#, 677, true),
            (r#"<col min="1000" max="1000" style="2"/>"#, 1001, true),
            (r#"<col min="1000" max="1000" style="3"/>"#, 1001, true),
            (r#"<col min="1000" max="1000" style="99"/>"#, 0, false),
        ] {
            let xml = format!(
                r#"<col min="1" max="105" width="9" style="0"/><col min="106" max="256" width="11" style="1"/><col min="257" max="16384" width="17" style="1"/><row r="24" s="2" customFormat="1"/>{extra}"#
            );
            let mut bounds = VisualBounds::new(&styles);
            let mut reader = Reader::<32>::new(xml.as_bytes())?;
            while let Some(tag) = reader.next()? {
                bounds.observe(tag)?;
            }
            assert_eq!(
                bounds.finish_background_bands(
                    &BTreeSet::from([2]),
                    Rectangle::parse("A1:BO113")?,
                    true,
                ),
                sampled,
            );
            if sampled {
                assert_eq!(bounds.bounds.unwrap().right, expected_right);
                assert_eq!(bounds.bounds.unwrap().bottom, 113);
            }
        }
        Ok(())
    }

    #[test]
    fn distant_column_fill_transition_and_border_remain_relevant() -> Result<()> {
        let styles = [
            Xf::default(),
            Xf {
                fill_id: Some(2),
                has_visible_fill: true,
                apply_fill: true,
                ..Default::default()
            },
            Xf {
                has_visible_border: true,
                ..Default::default()
            },
        ];
        for (tail_style, sampled) in [(0, true), (2, true), (99, false)] {
            let xml = format!(
                r#"<col min="1" max="256" style="1"/><col min="257" max="16384" style="{tail_style}"/>"#
            );
            let mut bounds = VisualBounds::new(&styles);
            let mut reader = Reader::<32>::new(xml.as_bytes())?;
            while let Some(tag) = reader.next()? {
                bounds.observe(tag)?;
            }
            assert_eq!(
                bounds.finish_background_bands(
                    &BTreeSet::from([2]),
                    Rectangle::parse("A1:J20")?,
                    true,
                ),
                sampled
            );
            if sampled {
                assert!(bounds.bounds.unwrap().right >= 257);
            }
        }
        Ok(())
    }

    #[test]
    fn background_bands_keep_finite_edges_overrides_and_unknown_style_fallback() -> Result<()> {
        let styles = [
            Xf::default(),
            Xf {
                fill_id: Some(2),
                has_visible_fill: true,
                apply_fill: true,
                ..Default::default()
            },
            Xf {
                fill_id: Some(3),
                has_visible_fill: true,
                apply_fill: true,
                ..Default::default()
            },
            Xf {
                has_visible_border: true,
                ..Default::default()
            },
        ];
        for (extra, fills, allowed, expected) in [
            ("", BTreeSet::from([2, 3]), true, true),
            ("", BTreeSet::from([2]), true, false),
            ("", BTreeSet::from([2, 3]), false, false),
            (
                r#"<row r="9" s="99" customFormat="1"/>"#,
                BTreeSet::from([2, 3]),
                true,
                false,
            ),
        ] {
            let mut bounds = VisualBounds::new(&styles);
            let xml = format!(
                r#"<col min="1" max="3" style="1"/><col min="4" max="4" style="0"/><col min="5" max="16384" style="1"/><row r="20" s="2" customFormat="1"/><c r="Z40"/>{extra}"#
            );
            let mut reader = Reader::<32>::new(xml.as_bytes())?;
            while let Some(tag) = reader.next()? {
                bounds.observe(tag)?;
            }
            let sampled =
                bounds.finish_background_bands(&fills, Rectangle::parse("A1:T20")?, allowed);
            assert_eq!(sampled, expected);
            if sampled {
                assert_eq!(bounds.bounds.unwrap().address(), "A1:Z40");
            }
        }
        Ok(())
    }

    #[test]
    fn repeating_row_border_keeps_a_finite_background_sample() -> Result<()> {
        let styles = [
            Xf::default(),
            Xf {
                fill_id: Some(2),
                has_visible_fill: true,
                apply_fill: true,
                ..Default::default()
            },
            Xf {
                has_visible_border: true,
                ..Default::default()
            },
        ];
        for custom_format in ["1", "true"] {
            let xml = format!(
                r#"<col min="1" max="16384" style="1"/><row r="9" s="2" customFormat="{custom_format}"/><c r="C25"/>"#
            );
            let mut bounds = VisualBounds::new(&styles);
            let mut reader = Reader::<32>::new(xml.as_bytes())?;
            while let Some(tag) = reader.next()? {
                bounds.observe(tag)?;
            }
            assert!(bounds.finish_background_bands(
                &BTreeSet::from([2]),
                Rectangle::parse("A1:C25")?,
                true,
            ));
            assert_eq!(bounds.bounds.unwrap().address(), "A1:C25");
        }
        Ok(())
    }

    #[test]
    fn repeating_row_borders_keep_column_transitions_and_explicit_overrides() -> Result<()> {
        let styles = [
            Xf::default(),
            Xf {
                has_visible_border: true,
                ..Default::default()
            },
        ];
        for (extra, expected) in [
            ("", "A1:O20"),
            (r#"<c r="ALM3" s="1"/>"#, "A1:ALM20"),
            (r#"<c r="XFD3"/>"#, "A1:XFD20"),
        ] {
            let xml = format!(
                r#"<col min="12" max="12" width="25"/><col min="14" max="14" hidden="1"/>
                    <row r="3" s="1" customFormat="1"/>{extra}"#
            );
            let mut bounds = VisualBounds::new(&styles);
            let mut reader = Reader::<32>::new(xml.as_bytes())?;
            while let Some(tag) = reader.next()? {
                bounds.observe(tag)?;
            }
            assert!(bounds.finish_background_bands(
                &BTreeSet::new(),
                Rectangle::parse("A1:C20")?,
                true,
            ));
            assert_eq!(bounds.bounds.unwrap().address(), expected);
        }
        Ok(())
    }

    #[test]
    fn omitted_row_style_matches_explicit_zero_for_known_format_flags() -> Result<()> {
        let styles = [
            Xf {
                fill_id: Some(2),
                has_visible_fill: true,
                ..Default::default()
            },
            Xf {
                has_visible_border: true,
                ..Default::default()
            },
        ];
        for custom_format in ["0", "false", "1", "true"] {
            let mut observed = Vec::new();
            for style in ["", r#" s="0""#] {
                let xml = format!(
                    r#"<col min="2" max="2" style="1"/>
                        <row r="3" customFormat="{custom_format}"{style} ht="12.75"/>"#
                );
                let mut bounds = VisualBounds::new(&styles);
                let mut reader = Reader::<32>::new(xml.as_bytes())?;
                while let Some(tag) = reader.next()? {
                    bounds.observe(tag)?;
                }
                assert!(bounds.finish_background_bands(
                    &BTreeSet::from([2]),
                    Rectangle::parse("A1:C20")?,
                    true,
                ));
                observed.push(bounds.bounds);
            }
            assert_eq!(observed[0], observed[1]);
            assert_eq!(observed[0].unwrap().address(), "A1:C20");
        }
        Ok(())
    }

    #[test]
    fn unknown_row_format_flags_and_style_indices_keep_the_fallback() -> Result<()> {
        let styles = [Xf {
            has_visible_border: true,
            ..Default::default()
        }];
        for row in [
            r#"<row r="3" customFormat="unknown"/>"#,
            r#"<row r="3" customFormat="unknown" s="0"/>"#,
            r#"<row r="3" customFormat="1" s="99"/>"#,
        ] {
            let xml = format!(r#"<col min="2" max="2" style="0"/>{row}"#);
            let mut bounds = VisualBounds::new(&styles);
            let mut reader = Reader::<32>::new(xml.as_bytes())?;
            while let Some(tag) = reader.next()? {
                bounds.observe(tag)?;
            }
            assert!(!bounds.finish_background_bands(
                &BTreeSet::new(),
                Rectangle::parse("A1:C20")?,
                true,
            ));
        }
        Ok(())
    }

    #[test]
    fn finite_background_band_keeps_both_edges_and_a_following_row() -> Result<()> {
        let styles = [
            Xf::default(),
            Xf {
                fill_id: Some(2),
                has_visible_fill: true,
                apply_fill: true,
                ..Default::default()
            },
        ];
        let mut bounds = VisualBounds::new(&styles);
        let mut reader = Reader::<32>::new(
            br#"<col min="8" max="10" style="1"/><row r="20" s="1" customFormat="1"/>"#,
        )?;
        while let Some(tag) = reader.next()? {
            bounds.observe(tag)?;
        }
        assert!(bounds.finish_background_bands(
            &BTreeSet::from([2]),
            Rectangle::parse("A1:C5")?,
            true
        ));
        assert_eq!(bounds.bounds.unwrap().address(), "A1:K21");
        Ok(())
    }

    #[test]
    fn repeating_column_borders_keep_row_transitions_and_explicit_overrides() -> Result<()> {
        let styles = [
            Xf::default(),
            Xf {
                has_visible_border: true,
                ..Default::default()
            },
        ];
        for (extra, expected) in [
            ("", "A1:D22"),
            (r#"<row r="70" ht="30" customHeight="1"/>"#, "A1:D71"),
            (r#"<row r="70" hidden="1"/>"#, "A1:D71"),
            (r#"<c r="Z1000" s="1"/>"#, "A1:Z1000"),
            (r#"<row r="7" s="1" customFormat="1"/>"#, "A1:D22"),
        ] {
            let xml = format!(r#"<col min="2" max="3" style="1"/><row r="21"/>{extra}"#);
            let mut bounds = VisualBounds::new(&styles);
            let mut reader = Reader::<32>::new(xml.as_bytes())?;
            while let Some(tag) = reader.next()? {
                bounds.observe(tag)?;
            }
            assert!(bounds.finish_background_bands(
                &BTreeSet::new(),
                Rectangle::parse("A1:C20")?,
                true,
            ));
            assert_eq!(bounds.bounds.unwrap().address(), expected);
        }
        Ok(())
    }

    #[test]
    fn uniform_background_keeps_explicit_overrides_and_conservative_exceptions() -> Result<()> {
        let base = Xf {
            fill_id: Some(2),
            apply_fill: true,
            has_visible_fill: true,
            ..Default::default()
        };
        for (columns, row, solid, allow, finite_expected) in [
            (
                r#"<col min="1" max="16384" style="1"/>"#,
                r#"<row r="3" s="1" customFormat="1"/>"#,
                true,
                true,
                true,
            ),
            (
                r#"<col min="1" max="16384" style="1"/>"#,
                "",
                true,
                true,
                true,
            ),
            (
                r#"<col min="2" max="16384" style="1"/>"#,
                "",
                true,
                true,
                false,
            ),
            (
                r#"<col min="1" max="16384" style="1"/>"#,
                r#"<row r="3" s="0"/>"#,
                true,
                true,
                false,
            ),
            (
                r#"<col min="1" max="16384" style="1"/>"#,
                "",
                false,
                true,
                false,
            ),
            (
                r#"<col min="1" max="16384" style="1"/>"#,
                "",
                true,
                false,
                false,
            ),
        ] {
            let styles = [Xf::default(), base.clone()];
            let mut bounds = VisualBounds::new(&styles);
            let xml = format!("{columns}{row}<c r=\"Z40\" s=\"0\"/>");
            let mut reader = Reader::<32>::new(xml.as_bytes())?;
            while let Some(tag) = reader.next()? {
                bounds.observe(tag)?;
            }
            let fills = if solid {
                BTreeSet::from([2])
            } else {
                BTreeSet::new()
            };
            bounds.finish_columns(
                &fills,
                Rectangle {
                    top: 1,
                    left: 1,
                    bottom: 10,
                    right: 6,
                },
                allow,
            );
            let extent = bounds.bounds.unwrap();
            if finite_expected {
                assert_eq!(
                    extent.address(),
                    "A1:Z40",
                    "explicit no-fill cells remain visible evidence"
                );
            } else {
                assert_eq!(extent.bottom, 1_048_576);
                assert_eq!(extent.right, 16_384);
            }
        }
        let styles = [Xf {
            has_visible_border: true,
            ..base
        }];
        let mut bounds = VisualBounds::new(&styles);
        let mut reader = Reader::<32>::new(br#"<col min="1" max="16384" style="0"/>"#)?;
        bounds.observe(reader.next()?.unwrap())?;
        bounds.finish_columns(
            &BTreeSet::from([2]),
            Rectangle {
                top: 1,
                left: 1,
                bottom: 10,
                right: 6,
            },
            true,
        );
        assert_eq!(bounds.bounds.unwrap().bottom, 1_048_576);
        Ok(())
    }

    #[test]
    fn centered_text_extends_the_envelope_without_retaining_unanchored_formats() -> Result<()> {
        let styles = [
            Xf::default(),
            Xf {
                centers_across_selection: true,
                ..Default::default()
            },
        ];
        let mut bounds = VisualBounds::new(&styles);
        let mut reader = Reader::<32>::new(br#"<row r="2"><c r="D2" s="1"><v>1</v></c><c r="E2" s="1"/><c r="F2" s="1"/><c r="G2" s="1"/><c r="I2" s="1"/></row><row r="3"><c r="XFD3" s="1"/></row>"#)?;
        while let Some(tag) = reader.next()? {
            bounds.observe(tag)?;
        }
        assert_eq!(bounds.bounds.unwrap().address(), "D2:G2");
        Ok(())
    }

    #[test]
    fn fill_border_and_inherited_formats_extend_bounds_but_font_only_cells_do_not() -> Result<()> {
        let styles = [
            Xf::default(),
            Xf {
                has_visible_fill: true,
                ..Default::default()
            },
            Xf {
                has_visible_border: true,
                ..Default::default()
            },
        ];
        let mut bounds = VisualBounds::new(&styles);
        let mut reader =
            Reader::<32>::new(br#"<c r="C10" s="1"/><c r="E20" s="2"/><c r="XFD999999" s="0"/>"#)?;
        while let Some(tag) = reader.next()? {
            bounds.observe(tag)?;
        }
        assert_eq!(bounds.bounds.unwrap().address(), "C10:E20");
        let mut reader = Reader::<32>::new(br#"<col min="8" max="9" style="1"/>"#)?;
        bounds.observe(reader.next()?.unwrap())?;
        bounds.finish_columns(
            &BTreeSet::new(),
            Rectangle {
                top: 1,
                left: 1,
                bottom: 20,
                right: 9,
            },
            false,
        );
        assert_eq!(bounds.bounds.unwrap().address(), "C1:I1048576");
        Ok(())
    }
}

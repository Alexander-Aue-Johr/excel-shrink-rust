//! Sparse witnesses for fonts used only by explicit empty cells.
use crate::models::ProtectedWorkbookRefs;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct OriginalFontUsage {
    default_font: Option<u32>,
    first_empty_cell: HashMap<u32, (String, u32, u32)>,
    content_fonts: HashSet<u32>,
}

impl OriginalFontUsage {
    /// The workbook's unchanged default cell XF already references this font,
    /// including when no explicit cell carries a style attribute.
    pub fn with_default_font(font: u32) -> Self {
        Self {
            default_font: Some(font),
            ..Self::default()
        }
    }

    pub(crate) fn record_empty(&mut self, font: u32, sheet: &str, column: u32, row: u32) {
        self.first_empty_cell
            .entry(font)
            .or_insert_with(|| (sheet.to_owned(), column, row));
    }

    pub(crate) fn record_content(&mut self, font: u32) {
        self.content_fonts.insert(font);
    }

    /// Call sheets in a stable order before parallel cleanup. Raw font IDs remain
    /// distinct even when two font records happen to have identical properties.
    pub fn anchors_without_content_witnesses(&self) -> ProtectedWorkbookRefs {
        self.anchors(|font| !self.content_fonts.contains(&font))
    }

    /// Content-removing cleanup cannot rely on an original valued cell surviving.
    pub fn all_empty_anchors(&self) -> ProtectedWorkbookRefs {
        self.anchors(|_| true)
    }

    fn anchors(&self, include: impl Fn(u32) -> bool) -> ProtectedWorkbookRefs {
        let mut anchors = ProtectedWorkbookRefs::default();
        for (&font, (sheet, column, row)) in &self.first_empty_cell {
            if self.default_font != Some(font) && include(font) {
                anchors.refs_for_sheet_mut(sheet).insert_cell(*column, *row);
            }
        }
        anchors
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn patterns() -> crate::models::WorkbookSpecificPatterns {
        crate::models::WorkbookSpecificPatterns::new(
            vec![
                crate::models::Xf {
                    font_id: Some(0),
                    ..Default::default()
                },
                crate::models::Xf {
                    font_id: Some(37),
                    ..Default::default()
                },
                crate::models::Xf {
                    font_id: Some(37),
                    ..Default::default()
                },
            ],
            None,
        )
    }

    #[test]
    fn scans_real_cells_without_decoding_text_or_counting_comment_markup() {
        let xml = br#"<worksheet><!-- <sheetData><c r="Z9" s="1"/></sheetData> -->
            <sheetData><row r="7"><!-- <c r="A7" s="1"/> -->
            <c r="B7" s="1"/><c s='2' r='C7'/>
            <c r="D7" s="0" t="inlineStr"><is><t>&lt;c s="1"/&gt;</t></is></c>
            </row></sheetData></worksheet>"#;
        let mut usage = OriginalFontUsage::default();
        crate::sheet::rows::record_original_font_usage(xml, "sheet", &patterns(), &mut usage)
            .unwrap();
        let anchors = usage.anchors_without_content_witnesses();
        assert!(anchors.contains("sheet", 2, 7));
        assert_eq!(anchors.by_sheet["sheet"].cells.len(), 1);
        assert!(usage.content_fonts.contains(&0));
        assert!(!usage.content_fonts.contains(&37));
    }

    #[test]
    fn only_explicit_content_fonts_discharge_an_empty_witness() {
        let mut usage = OriginalFontUsage::default();
        let empty =
            br#"<worksheet><sheetData><row r="7"><c r="B7" s="1"/></row></sheetData></worksheet>"#;
        let inherited = br#"<worksheet><sheetData><row r="1" s="1"><c r="A1"><v>1</v></c></row></sheetData></worksheet>"#;
        let explicit = br#"<worksheet><sheetData><row r="1"><c r="A1" s="2"><f>1+1</f><v>2</v></c></row></sheetData></worksheet>"#;
        for (sheet, xml) in [
            ("empty", empty.as_slice()),
            ("inherited", inherited.as_slice()),
        ] {
            crate::sheet::rows::record_original_font_usage(xml, sheet, &patterns(), &mut usage)
                .unwrap();
        }
        assert!(usage
            .anchors_without_content_witnesses()
            .contains("empty", 2, 7));
        crate::sheet::rows::record_original_font_usage(
            explicit,
            "explicit",
            &patterns(),
            &mut usage,
        )
        .unwrap();
        assert!(usage
            .anchors_without_content_witnesses()
            .by_sheet
            .is_empty());
        assert!(usage.all_empty_anchors().contains("empty", 2, 7));
    }

    #[test]
    fn implicit_unstyled_cells_do_not_discharge_explicit_empty_font_witnesses() {
        let mut usage = OriginalFontUsage::with_default_font(0);
        let xml = br#"<worksheet><sheetData><row r="1"><c t="s"><v>0</v></c><c/><c t="inlineStr"><is><t>text</t></is></c><c r="D1" s="1"/></row></sheetData></worksheet>"#;
        crate::sheet::rows::record_original_font_usage(
            xml,
            "sheet",
            &patterns(),
            &mut usage,
        )
        .unwrap();
        assert!(usage
            .anchors_without_content_witnesses()
            .contains("sheet", 4, 1));
        assert!(usage.content_fonts.is_empty());
    }

    #[test]
    fn implicit_styled_content_can_supply_a_font_reference_without_an_anchor() {
        let mut usage = OriginalFontUsage::default();
        usage.record_empty(37, "empty", 2, 7);
        let xml = br#"<worksheet><sheetData><row><c s="2"><v>42309</v></c></row></sheetData></worksheet>"#;
        crate::sheet::rows::record_original_font_usage(
            xml,
            "content",
            &patterns(),
            &mut usage,
        )
        .unwrap();
        assert!(usage.anchors_without_content_witnesses().by_sheet.is_empty());
        assert!(usage.all_empty_anchors().contains("empty", 2, 7));
    }

    #[test]
    fn malformed_or_unsupported_input_does_not_produce_a_successful_scan() {
        for xml in [
            br#"<sheetData><c r="A1" s="bad"/></sheetData>"#.as_slice(),
            br#"<sheetData><c r="ABCDEFGHI1" s="1"/></sheetData>"#.as_slice(),
            br#"<sheetData><c r="A0" s="1"/></sheetData>"#.as_slice(),
            br#"<sheetData><c s="1"/></sheetData>"#.as_slice(),
            br#"<sheetData><c s="bad"><v>1</v></c></sheetData>"#.as_slice(),
            br#"<sheetData><c r="A1" s="1"/>"#.as_slice(),
            b"<sheetData><![CDATA[<c r='A1' s='1'/>]]></sheetData>".as_slice(),
        ] {
            let mut usage = OriginalFontUsage::default();
            assert!(crate::sheet::rows::record_original_font_usage(
                xml,
                "sheet",
                &patterns(),
                &mut usage
            )
            .is_err());
        }
    }

    #[test]
    fn sparse_font_anchor_survives_preprocessing_row_cleanup_and_tail_pruning() {
        use crate::models::{CleanSheetParameters, SheetPreprocessConfig};
        let xml = br#"<worksheet><sheetData><row r="1"><c r="A1" s="0"><v>1</v></c></row><row r="7" ht="20" customHeight="1"><c r="B7" s="1"/><c r="C7" s="2"/></row></sheetData></worksheet>"#;
        let mut usage = OriginalFontUsage::default();
        crate::sheet::rows::record_original_font_usage(xml, "sheet", &patterns(), &mut usage)
            .unwrap();
        let mut params = CleanSheetParameters {
            xlsx_file_path: "fixture.xlsx".into(),
            zip_info_filename: "sheet".into(),
            compress_method: zip::CompressionMethod::Deflated,
            patterns: patterns(),
            advanced_cleanup: None,
            format_source_anchors: Default::default(),
            preprocess: SheetPreprocessConfig::default(),
            cleanup: Default::default(),
            collect_cleanup_stats: false,
        };
        params.cleanup.preprocess_empty_self_closing_cells = true;
        let ordinary =
            crate::sheet::clean_sheet_data_streamwise(xml.as_slice(), &params, 4096, false)
                .unwrap();
        assert!(!String::from_utf8(ordinary.xml).unwrap().contains("B7"));
        params.format_source_anchors =
            std::sync::Arc::new(usage.anchors_without_content_witnesses());
        for chunk_bytes in [17, 4096] {
            let cleaned = crate::sheet::clean_sheet_data_streamwise(
                xml.as_slice(),
                &params,
                chunk_bytes,
                false,
            )
            .unwrap();
            let output = String::from_utf8(cleaned.xml).unwrap();
            assert!(output.contains(r#"<c r="B7" s="1"/>"#), "{output}");
            assert!(!output.contains("C7"), "{output}");
        }
    }

    #[test]
    fn retains_one_empty_reference_per_raw_font_across_sheets() {
        let mut usage = OriginalFontUsage::default();
        usage.record_empty(37, "first", 2, 7);
        usage.record_empty(37, "second", 9, 20);
        usage.record_empty(36, "second", 1, 1);
        let anchors = usage.anchors_without_content_witnesses();
        assert!(anchors.contains("first", 2, 7));
        assert!(!anchors.contains("second", 9, 20));
        assert!(anchors.contains("second", 1, 1));
    }

    #[test]
    fn sparse_font_source_does_not_keep_intervening_wide_empty_rows() {
        use crate::models::{CleanSheetParameters, SheetPreprocessConfig};
        let mut xml = String::from(
            r#"<worksheet><sheetData><row r="1"><c r="A1" s="0"><v>1</v></c></row>"#,
        );
        for row in 2..=9 {
            xml.push_str(&format!(r#"<row r="{row}" ht="20" customHeight="1">"#));
            for column in ['A', 'B', 'C', 'D'] {
                let style = if row == 9 && column == 'B' { 1 } else { 0 };
                xml.push_str(&format!(r#"<c r="{column}{row}" s="{style}"/>"#));
            }
            xml.push_str("</row>");
        }
        xml.push_str("</sheetData></worksheet>");
        let mut usage = OriginalFontUsage::with_default_font(0);
        crate::sheet::rows::record_original_font_usage(
            xml.as_bytes(), "sheet", &patterns(), &mut usage,
        ).unwrap();
        let mut params = CleanSheetParameters {
            xlsx_file_path: "wide-tail.xlsx".into(),
            zip_info_filename: "sheet".into(),
            compress_method: zip::CompressionMethod::Deflated,
            patterns: patterns(),
            advanced_cleanup: None,
            format_source_anchors: std::sync::Arc::new(usage.all_empty_anchors()),
            preprocess: SheetPreprocessConfig::default(),
            cleanup: Default::default(),
            collect_cleanup_stats: true,
        };
        params.cleanup.preprocess_empty_self_closing_cells = true;
        for chunk_bytes in [17, 4096] {
            let cleaned = crate::sheet::clean_sheet_data_streamwise(
                xml.as_bytes(), &params, chunk_bytes, false,
            ).unwrap();
            let output = String::from_utf8(cleaned.xml).unwrap();
            assert!(output.contains(r#"<c r="B9" s="1"/>"#), "{output}");
            assert!(output.contains(r#"<row r="9" ht="20" customHeight="1">"#), "{output}");
            assert_eq!(output.matches("<row ").count(), 2, "{output}");
            assert_eq!(output.matches("<c ").count(), 2, "{output}");
        }
    }

    #[test]
    fn later_content_witness_avoids_retaining_an_unnecessary_empty_cell() {
        let mut usage = OriginalFontUsage::default();
        usage.record_empty(2, "first", 1, 1);
        usage.record_content(2);
        assert!(!usage
            .anchors_without_content_witnesses()
            .contains("first", 1, 1));
        assert!(usage.all_empty_anchors().contains("first", 1, 1));
    }

    #[test]
    fn content_witness_for_another_font_does_not_clear_the_empty_reference() {
        let mut usage = OriginalFontUsage::default();
        usage.record_content(1);
        usage.record_empty(2, "sheet", 2, 7);
        assert!(usage
            .anchors_without_content_witnesses()
            .contains("sheet", 2, 7));
    }

    #[test]
    fn unchanged_default_xf_is_a_witness_even_when_content_may_be_removed() {
        let mut usage = OriginalFontUsage::with_default_font(5);
        usage.record_empty(5, "sheet", 1, 1);
        usage.record_empty(37, "sheet", 2, 7);
        for anchors in [
            usage.all_empty_anchors(),
            usage.anchors_without_content_witnesses(),
        ] {
            assert!(!anchors.contains("sheet", 1, 1));
            assert!(anchors.contains("sheet", 2, 7));
        }
    }
}

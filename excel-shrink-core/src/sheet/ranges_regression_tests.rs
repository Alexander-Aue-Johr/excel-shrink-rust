use super::*;
use crate::models::{CleanSheetParameters, SheetPreprocessConfig, WorkbookSpecificPatterns, Xf};
use std::collections::HashMap;
use zip::CompressionMethod;

fn relevant_style() -> Xf {
    Xf::builder()
        .font_id(Some(0))
        .fill_id(Some(2))
        .border_id(Some(1))
        .apply_border(true)
        .apply_fill(true)
        .has_visible_fill(true)
        .has_visible_border(true)
        .has_fill_or_border(true)
        .has_apply_fill_or_border(true)
        .build_xf()
}

fn params_with_relevant_style(style_id: u32) -> CleanSheetParameters {
    let mut xfs_by_index = HashMap::new();
    xfs_by_index.insert(style_id, relevant_style());

    CleanSheetParameters {
        xlsx_file_path: "test.xlsx".to_string(),
        zip_info_filename: "xl/worksheets/sheet1.xml".to_string(),
        compress_method: CompressionMethod::Deflated,
        patterns: WorkbookSpecificPatterns {
            xfs_by_index,
            no_empty_cell_visible_style_ids: Vec::new(),
            fill_or_border_or_protection_ids: vec![style_id],
            whitespace_indices: None,
        },
        advanced_cleanup: None,
        format_source_anchors: Default::default(),
        preprocess: SheetPreprocessConfig::default(),
        cleanup: Default::default(),
        collect_cleanup_stats: false,
    }
}

#[test]
fn column_borders_keep_empty_tail_height_before_range_splitting() {
    let params = params_with_relevant_style(1);
    let columns = crate::sheet::cols::process_cols_node(
        br#"<col min="1" max="16384" style="1"/>"#,
        &params,
    );
    for (tail, retained) in [
        (r#"<row r="1190" ht="22.5" customHeight="1"/>"#, true),
        (r#"<row r="1190" ht="22.5"/>"#, true),
        (r#"<row r="1190" hidden="1" ht="22.5"/>"#, true),
        (r#"<row r="1190"/>"#, false),
    ] {
        let xml = format!(r#"<row r="1"><c r="A1"><v>1</v></c></row>{tail}"#);
        let ranges = retrieve_sheet_data_range_containing_cells(
            xml.as_bytes(), &params, false, None, &columns,
        );
        assert_eq!(!ranges.rows_range.is_empty(), retained, "{tail}");
    }
    let xml = br#"<row r="1"><c r="A1"><v>1</v></c></row><row r="1190" ht="22.5"/>"#;
    let ranges = retrieve_sheet_data_range_containing_cells(
        xml, &params, false, None, &ColumnRangeMap::default(),
    );
    assert!(ranges.rows_range.is_empty());
}

#[test]
fn column_fill_keeps_empty_tail_height_before_range_splitting() {
    let fill = Xf::builder()
        .fill_id(Some(2))
        .apply_fill(true)
        .has_visible_fill(true)
        .has_fill_or_border(true)
        .has_apply_fill_or_border(true)
        .build_xf();
    let mut params = params_with_relevant_style(1);
    params.patterns.xfs_by_index.insert(1, fill);
    let columns = crate::sheet::cols::process_cols_node(
        br#"<col min="2" max="2" style="1"/>"#,
        &params,
    );
    assert!(!columns.has_visible_column_borders());
    for (tail, retained) in [
        (r#"<row r="277" ht="15" customHeight="1"/>"#, true),
        (r#"<row r="277" ht="15"/>"#, true),
        (r#"<row r="277"/>"#, false),
    ] {
        let xml = format!(r#"<row r="1"><c r="A1"><v>1</v></c></row>{tail}"#);
        let ranges = retrieve_sheet_data_range_containing_cells(
            xml.as_bytes(), &params, false, None, &columns,
        );
        assert_eq!(!ranges.rows_range.is_empty(), retained, "{tail}");
    }
}

#[test]
fn does_not_treat_spans_as_style_attribute() {
    let params = params_with_relevant_style(8);

    let sheet_data = br#"<row r="99" spans="1:8"/>"#;

    let pos = find_last_fill_or_border_or_protection_style_or_hidden_attribute(
        sheet_data,
        &params,
        None,
        false,
        &ColumnRangeMap::default(),
    );

    assert_eq!(pos, None);
}

#[test]
fn finds_real_row_style_attribute_after_cell_range() {
    let params = params_with_relevant_style(8);

    let sheet_data = br#"<row r="99" s="8"/>"#;

    let pos = find_last_fill_or_border_or_protection_style_or_hidden_attribute(
        sheet_data,
        &params,
        None,
        false,
        &ColumnRangeMap::default(),
    );

    assert!(pos.is_some());
}

#[test]
fn last_visible_row_end_reports_row_at_boundary() {
    let sheet_data = br#"<row r="110"><c r="I110"><v>27</v></c></row><row r="111" spans="1:9"/>"#;
    let last_cell_row_end = find_last_row_with_cell_end_pos(sheet_data);

    let row_end = find_last_visible_row_end_position(sheet_data, last_cell_row_end).unwrap();

    assert_eq!(row_end.row, 110);
    assert_eq!(row_end.end, last_cell_row_end.unwrap());
}

#[test]
fn preserve_through_row_extends_range_after_last_visible_row() {
    let params = params_with_relevant_style(8);
    let sheet_data = br#"<row r="110"><c r="I110"><v>27</v></c></row><row r="111" spans="1:9"/><row r="112" spans="1:9"/>"#;

    let ranges_without_preserve = retrieve_sheet_data_range_containing_cells(
        sheet_data,
        &params,
        false,
        None,
        &ColumnRangeMap::default(),
    );
    let rows_without_preserve = String::from_utf8_lossy(ranges_without_preserve.rows_range);
    assert!(!rows_without_preserve.contains(r#"r="111""#));

    let ranges_with_preserve = retrieve_sheet_data_range_containing_cells(
        sheet_data,
        &params,
        false,
        Some(111),
        &ColumnRangeMap::default(),
    );
    let rows_with_preserve = String::from_utf8_lossy(ranges_with_preserve.rows_range);

    assert!(rows_with_preserve.contains(r#"r="111""#));
    assert!(!rows_with_preserve.contains(r#"r="112""#));
}

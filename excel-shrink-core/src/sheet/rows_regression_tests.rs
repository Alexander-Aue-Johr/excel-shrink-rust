use super::{replace_empty_row_after_cell_range, replace_row};
use crate::models::{
    CleanSheetMetrics, CleanSheetParameters, CleanupSwitches, ColumnDefinition,
    SheetPreprocessConfig, WorkbookSpecificPatterns, Xf,
};
use crate::sheet::output::trim_trailing_layout_only_rows;
use crate::sheet::sheet_data::clean_sheet_rows_and_cells_in_cell_range;
use regex::bytes::Regex;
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

fn font_only_style() -> Xf {
    Xf::builder()
        .font_id(Some(0))
        .fill_id(Some(0))
        .border_id(Some(0))
        .has_no_empty_cell_visible_style(true)
        .build_xf()
}

fn apply_font_only_style(font_id: u32) -> Xf {
    Xf::builder()
        .font_id(Some(font_id))
        .fill_id(Some(0))
        .border_id(Some(0))
        .apply_font(true)
        .has_no_empty_cell_visible_style(true)
        .build_xf()
}

fn visible_fill_style() -> Xf {
    Xf::builder()
        .font_id(Some(0))
        .fill_id(Some(4))
        .border_id(Some(0))
        .has_visible_fill(true)
        .has_fill_or_border(true)
        .build_xf()
}

fn fill_style(fill_id: u32, apply_fill: bool) -> Xf {
    Xf::builder()
        .font_id(Some(0))
        .fill_id(Some(fill_id))
        .border_id(Some(0))
        .apply_fill(apply_fill)
        .has_visible_fill(fill_id != 0)
        .has_fill_or_border(fill_id != 0)
        .has_apply_fill_or_border(apply_fill)
        .build_xf()
}

fn font_and_apply_fill_style(fill_id: u32) -> Xf {
    Xf::builder()
        .font_id(Some(0))
        .fill_id(Some(fill_id))
        .border_id(Some(0))
        .apply_fill(true)
        .has_visible_fill(fill_id != 0)
        .has_fill_or_border(fill_id != 0)
        .has_apply_fill_or_border(true)
        .build_xf()
}

/// Pruefungen Hochschulen, TAB-04: an explicit default font on an otherwise
/// blank no-fill cell changes the text baseline even with a fixed row height.
#[test]
fn fixed_height_text_row_keeps_explicit_default_font_with_no_fill() {
    let params = params_with_styles(&[
        (7, apply_font_only_style(1)),
        (9, font_and_apply_fill_style(0)),
    ]);
    let mut metrics = CleanSheetMetrics::default();
    let source = br#"<row r="134" ht="9" customHeight="1"><c r="A134" s="7"><v>7896</v></c><c r="L134" s="9"/><c r="M134" s="9"/></row>"#;
    let cleaned = replace_single_row_with_metrics(source, &params, &mut metrics);
    assert_eq!(cleaned, br#"<row r="134" ht="9" customHeight="1"><c r="A134" s="7"><v>7896</v></c><c r="L134" s="9"/></row>"#);
}

fn apply_font_and_fill_style(font_id: u32, fill_id: u32) -> Xf {
    Xf::builder()
        .font_id(Some(font_id))
        .fill_id(Some(fill_id))
        .border_id(Some(0))
        .apply_font(true)
        .apply_fill(true)
        .has_visible_fill(fill_id != 0)
        .has_fill_or_border(fill_id != 0)
        .has_apply_fill_or_border(true)
        .build_xf()
}

fn no_empty_cell_visible_style() -> Xf {
    font_only_style()
}

fn params_with_styles(styles: &[(u32, Xf)]) -> CleanSheetParameters {
    let mut xfs_by_index = HashMap::new();
    let mut no_empty_cell_visible_style_ids = Vec::new();
    let mut fill_or_border_or_protection_ids = Vec::new();

    for (id, xf) in styles {
        if xf.has_no_empty_cell_visible_style {
            no_empty_cell_visible_style_ids.push(*id);
        }

        if xf.has_fill_or_border || xf.has_apply_protection {
            fill_or_border_or_protection_ids.push(*id);
        }

        xfs_by_index.insert(*id, xf.clone());
    }

    CleanSheetParameters {
        xlsx_file_path: "test.xlsx".to_string(),
        zip_info_filename: "xl/worksheets/sheet1.xml".to_string(),
        compress_method: CompressionMethod::Deflated,
        patterns: WorkbookSpecificPatterns {
            xfs_by_index,
            no_empty_cell_visible_style_ids,
            fill_or_border_or_protection_ids,
            whitespace_indices: None,
        },
        advanced_cleanup: None,
        format_source_anchors: Default::default(),
        preprocess: SheetPreprocessConfig::default(),
        cleanup: Default::default(),
        collect_cleanup_stats: false,
    }
}

fn replace_single_row(row_xml: &[u8], params: &CleanSheetParameters) -> Vec<u8> {
    let mut metrics = CleanSheetMetrics::default();
    replace_single_row_with_metrics(row_xml, params, &mut metrics)
}

/// PnP Sector Boilers, Fig 4 - SCR: K6 is blank but masks a blue row fill.
/// Its first-in-row position must not turn this mask into a disposable font sentinel.
#[test]
fn unstyled_visual_masks_are_not_tentative_font_sentinels() {
    for inherited in [fill_style(7, true), relevant_style()] {
        for from_column in [false, true] {
            for keep_representatives in [false, true] {
                let mut params = params_with_styles(&[(12, inherited.clone())]);
                params.cleanup.keep_textless_default_font_representatives = keep_representatives;
                let mut metrics = CleanSheetMetrics::default();
                let row = if from_column {
                    metrics.column_definitions.add(ColumnDefinition {
                        min: 1,
                        max: 26,
                        cell_xf: Some(inherited.clone()),
                        hidden: false,
                    });
                    metrics.column_definitions.finalize();
                    br#"<row r="6" ht="12" customHeight="1"><c r="K6"/><c r="L6"/></row>"#.as_slice()
                } else {
                    br#"<row r="6" s="12" customFormat="1" ht="12" customHeight="1"><c r="K6"/><c r="L6"/></row>"#.as_slice()
                };
                let output = replace_single_row_with_metrics(row, &params, &mut metrics);
                let output = String::from_utf8(output).unwrap();
                assert!(
                    output.contains("<c r=\"K6\"/>"),
                    "{from_column}/{keep_representatives}: {output}"
                );
                assert!(
                    output.contains("<c r=\"L6\"/>"),
                    "{from_column}/{keep_representatives}: {output}"
                );
                assert_eq!(metrics.tail_anchor_max_row, Some(6));
            }
        }
    }

    let params = params_with_styles(&[(12, font_only_style())]);
    let output = replace_single_row(
        br#"<row r="6" s="12" customFormat="1" ht="12" customHeight="1"><c r="K6"/><c r="L6"/></row>"#,
        &params,
    );
    assert!(!String::from_utf8(output).unwrap().contains("<c "));
}

fn replace_single_row_with_metrics(
    row_xml: &[u8],
    params: &CleanSheetParameters,
    metrics: &mut CleanSheetMetrics,
) -> Vec<u8> {
    let row_re = Regex::new(
        r#"(?s)<row\b((?:[^>]*\br="([^"]+?)")?(?:[^>]*\bhidden="(1)")?(?:[^>]*\bs="([^"]+?)")?(?:[^>]*\bht="([^"]+?)")?[^/>]*?)(?:/>|>(.*?)</row>)"#,
    )
    .unwrap();

    let caps = row_re.captures(row_xml).unwrap();

    replace_row(&caps, params, metrics)
}

fn replace_single_empty_row_after_cell_range(
    row_xml: &[u8],
    params: &CleanSheetParameters,
) -> Vec<u8> {
    let row_re = Regex::new(
        r#"(?s)<row\b((?:[^>]*\br="([^"]+?)")?(?:[^>]*\bhidden="(1)")?(?:[^>]*\bs="([^"]+?)")?(?:[^>]*\bht="([^"]+?)")?[^/>]*?)(?:/>|></row>)"#,
    )
    .unwrap();

    let caps = row_re.captures(row_xml).unwrap();
    let mut metrics = CleanSheetMetrics::default();

    replace_empty_row_after_cell_range(&caps, params, &mut metrics)
}

fn metrics_with_column_style(style: Xf, hidden: bool) -> CleanSheetMetrics {
    let mut metrics = CleanSheetMetrics::default();
    metrics.column_definitions.add(ColumnDefinition {
        min: 1,
        max: 1,
        cell_xf: Some(style),
        hidden,
    });
    metrics.column_definitions.finalize();
    metrics
}

#[test]
fn keeps_empty_cell_when_cell_style_has_fill_or_border_regression_row_15() {
    let params = params_with_styles(&[(427, relevant_style()), (429, font_only_style())]);

    let row_xml =
        br#"<row r="15" spans="1:8" s="429" customFormat="1" ht="27"><c r="A15" s="427"/></row>"#;

    let cleaned = replace_single_row(row_xml, &params);

    assert_eq!(
        cleaned,
        br#"<row r="15" spans="1:8" s="429" customFormat="1" ht="27"><c r="A15" s="427"/></row>"#
    );
}

#[test]
fn keeps_empty_cell_when_cell_style_has_no_empty_cell_visible_style_and_row_has_height() {
    let params = params_with_styles(&[(427, font_only_style()), (429, font_only_style())]);

    let row_xml =
        br#"<row r="15" spans="1:8" s="429" customFormat="1" ht="27"><c r="A15" s="427"/></row>"#;

    let cleaned = replace_single_row(row_xml, &params);

    assert_eq!(
        cleaned,
        br#"<row r="15" spans="1:8" s="429" customFormat="1" ht="27"><c r="A15" s="427"/></row>"#
    );
}

#[test]
fn keeps_one_empty_no_empty_cell_visible_style_cell_per_style_when_row_has_no_custom_height() {
    let params = params_with_styles(&[(427, font_only_style()), (429, font_only_style())]);

    let row_xml = br#"<row r="15" spans="1:8" s="429" customFormat="1" ht="27"><c r="A15" s="427"/><c r="B15" s="427"/><c r="C15" s="429"/></row>"#;

    let cleaned = replace_single_row(row_xml, &params);

    assert_eq!(
        cleaned,
        br#"<row r="15" spans="1:3" s="429" customFormat="1" ht="27"><c r="A15" s="427"/><c r="C15" s="429"/></row>"#
    );
}

#[test]
fn keeps_one_empty_no_empty_cell_visible_style_footer_cell_after_content() {
    let params = params_with_styles(&[(8, font_only_style()), (13, font_only_style())]);

    let row_xml = br#"<row r="16108" spans="1:20" x14ac:dyDescent="0.2"><c r="A16108" s="8" t="s"><v>41422</v></c><c r="B16108" s="13"/><c r="C16108" s="13"/><c r="D16108" s="13"/><c r="E16108" s="13"/><c r="F16108" s="13"/></row>"#;

    let cleaned = replace_single_row(row_xml, &params);

    assert_eq!(
        cleaned,
        br#"<row r="16108" spans="1:2" x14ac:dyDescent="0.2"><c r="A16108" s="8" t="s"><v>41422</v></c><c r="B16108" s="13"/></row>"#
    );
}

#[test]
fn keeps_one_empty_default_style_footer_cell_after_content() {
    let params = params_with_styles(&[
        (8, font_only_style()),
        (18, font_only_style()),
        (87, font_only_style()),
    ]);

    let row_xml = br#"<row r="16107" spans="1:20" ht="15" x14ac:dyDescent="0.25"><c r="A16107" s="8" t="s"><v>41420</v></c><c r="B16107"/><c r="C16107"/><c r="H16107" s="87"/><c r="I16107" s="87"/><c r="M16107" s="18"/><c r="N16107"/></row>"#;

    let cleaned = replace_single_row(row_xml, &params);

    assert_eq!(
        cleaned,
        br#"<row r="16107" spans="1:13" ht="15" x14ac:dyDescent="0.25"><c r="A16107" s="8" t="s"><v>41420</v></c><c r="B16107"/><c r="H16107" s="87"/><c r="M16107" s="18"/></row>"#
    );
}

#[test]
fn disables_default_styleless_representatives_without_disabling_font_style_representatives() {
    let mut params = params_with_styles(&[(8, font_only_style()), (87, font_only_style())]);
    params.cleanup = CleanupSwitches {
        keep_textless_default_font_representatives: false,
        ..CleanupSwitches::default()
    };

    let row_xml = br#"<row r="16107" spans="1:20" ht="15" x14ac:dyDescent="0.25"><c r="A16107" s="8" t="s"><v>41420</v></c><c r="B16107"/><c r="C16107"/><c r="H16107" s="87"/><c r="I16107" s="87"/></row>"#;

    let cleaned = replace_single_row(row_xml, &params);

    assert_eq!(
        cleaned,
        br#"<row r="16107" spans="1:8" ht="15" x14ac:dyDescent="0.25"><c r="A16107" s="8" t="s"><v>41420</v></c><c r="H16107" s="87"/></row>"#
    );
}

#[test]
fn disables_font_style_representatives_without_disabling_default_styleless_representatives() {
    let mut params = params_with_styles(&[(8, font_only_style()), (87, font_only_style())]);
    params.cleanup = CleanupSwitches {
        keep_textless_style_representatives: false,
        ..CleanupSwitches::default()
    };

    let row_xml = br#"<row r="16107" spans="1:20" ht="15" x14ac:dyDescent="0.25"><c r="A16107" s="8" t="s"><v>41420</v></c><c r="B16107"/><c r="C16107"/><c r="H16107" s="87"/><c r="I16107" s="87"/></row>"#;

    let cleaned = replace_single_row(row_xml, &params);

    assert_eq!(
        cleaned,
        br#"<row r="16107" spans="1:2" ht="15" x14ac:dyDescent="0.25"><c r="A16107" s="8" t="s"><v>41420</v></c><c r="B16107"/></row>"#
    );
}

#[test]
fn removes_empty_representatives_when_both_features_are_disabled() {
    let mut params = params_with_styles(&[
        (8, font_only_style()),
        (18, font_only_style()),
        (87, font_only_style()),
    ]);
    params.cleanup = CleanupSwitches {
        keep_textless_default_font_representatives: false,
        keep_textless_style_representatives: false,
        ..CleanupSwitches::default()
    };

    let row_xml = br#"<row r="16107" spans="1:20" ht="15" x14ac:dyDescent="0.25"><c r="A16107" s="8" t="s"><v>41420</v></c><c r="B16107"/><c r="C16107"/><c r="H16107" s="87"/><c r="I16107" s="87"/><c r="M16107" s="18"/><c r="N16107"/></row>"#;

    let cleaned = replace_single_row(row_xml, &params);

    assert_eq!(
        cleaned,
        br#"<row r="16107" spans="1:1" ht="15" x14ac:dyDescent="0.25"><c r="A16107" s="8" t="s"><v>41420</v></c></row>"#
    );
}

#[test]
fn removes_empty_no_empty_cell_visible_style_cells_when_row_already_has_custom_height() {
    let params = params_with_styles(&[(427, font_only_style()), (429, font_only_style())]);

    let row_xml = br#"<row r="15" spans="1:8" s="429" customFormat="1" ht="27" customHeight="1"><c r="A15" s="427"/><c r="B15" s="429"/></row>"#;

    let cleaned = replace_single_row(row_xml, &params);

    assert_eq!(
        cleaned,
        br#"<row r="15" spans="1:8" s="429" customFormat="1" ht="27" customHeight="1"/>"#
    );
}

#[test]
fn keeps_all_empty_cells_that_reset_custom_height_row_fill() {
    let row_red_style = fill_style(5, true);
    let default_fill_style = apply_font_only_style(4);
    let number_default_fill_style = apply_font_only_style(4);
    let params = params_with_styles(&[
        (272, default_fill_style),
        (288, number_default_fill_style),
        (456, row_red_style),
    ]);

    let row_xml = br#"<row r="54" spans="1:252" s="456" customFormat="1" ht="19.149999999999999" customHeight="1"><c r="B54" s="272"/><c r="C54" s="272"/><c r="I54" s="288"/><c r="J54" s="288"/></row>"#;

    let cleaned = replace_single_row(row_xml, &params);

    assert_eq!(cleaned, row_xml);
}

#[test]
fn keeps_one_font_sentinel_with_explicit_default_fill_and_border() {
    let style = Xf::builder()
        .font_id(Some(7))
        .fill_id(Some(0))
        .border_id(Some(0))
        .apply_font(true)
        .apply_fill(true)
        .apply_border(true)
        .build_xf();
    let params = params_with_styles(&[(0, font_only_style()), (1, style)]);
    let row = br#"<row r="16" s="0" customFormat="1"><c r="B16" s="1"/><c r="C16" s="1"/></row>"#;
    let cleaned = replace_single_row(row, &params);
    assert_eq!(cleaned, br#"<row r="16" s="0" customFormat="1"><c r="B16" s="1"/></row>"#);
}

/// Destatis personengesellschaften-gemeinschaften-5731101187005.xlsx,
/// Informationen zur Statistik, A6:H6. Native controls found 43,767 changed
/// pixels after deleting B6:H6, and zero after retaining only B6 or H6.
/// Restoring the spans attribute alone did not change the 43,767-pixel result.
#[test]
fn merged_text_keeps_one_local_font_even_without_apply_font() {
    let text_style = apply_font_only_style(18);
    let blank_style = Xf::builder()
        .font_id(Some(0))
        .fill_id(Some(0))
        .border_id(Some(0))
        .apply_fill(true)
        .build_xf();
    let params = params_with_styles(&[(237, text_style), (238, blank_style)]);
    let row = br#"<row r="6" spans="1:8" ht="177" customHeight="1"><c r="A6" s="237" t="s"><v>1081</v></c><c r="B6" s="238"/><c r="C6" s="238"/><c r="H6" s="238"/></row>"#;
    let mut metrics = CleanSheetMetrics::default();
    metrics.merge_cell_ranges.push(crate::models::CellRange {
        start_row: 6, end_row: 6, start_col: 1, end_col: 8,
    });
    let cleaned = replace_single_row_with_metrics(row, &params, &mut metrics);
    let output = String::from_utf8(cleaned).unwrap();
    assert!(output.contains(r#"<c r="B6" s="238"/>"#));
    assert!(!output.contains(r#"r="C6""#));
    assert!(!output.contains(r#"r="H6""#));
    assert_eq!(
        replace_single_row_with_metrics(output.as_bytes(), &params, &mut metrics),
        output.as_bytes(),
    );
}

#[test]
fn merged_font_representatives_are_local_to_each_merge() {
    let text_style = apply_font_only_style(18);
    let blank_style = Xf::builder().font_id(Some(0)).fill_id(Some(0))
        .border_id(Some(0)).apply_fill(true).build_xf();
    let params = params_with_styles(&[(237, text_style), (238, blank_style)]);
    let row = br#"<row r="6" ht="177" customHeight="1"><c r="A6" s="237"><v>1</v></c><c r="B6" s="238"/><c r="C6" s="238"/><c r="D6" s="237"><v>2</v></c><c r="E6" s="238"/><c r="F6" s="238"/></row>"#;
    let mut metrics = CleanSheetMetrics::default();
    for (start_col, end_col) in [(1, 3), (4, 6)] {
        metrics.merge_cell_ranges.push(crate::models::CellRange {
            start_row: 6, end_row: 6, start_col, end_col,
        });
    }
    let output = String::from_utf8(
        replace_single_row_with_metrics(row, &params, &mut metrics),
    ).unwrap();
    assert!(output.contains(r#"<c r="B6" s="238"/>"#));
    assert!(output.contains(r#"<c r="E6" s="238"/>"#));
    assert!(!output.contains(r#"r="C6""#));
    assert!(!output.contains(r#"r="F6""#));
}

#[test]
fn keeps_empty_default_font_cell_in_auto_height_row_to_preserve_spacing() {
    let text_style = apply_font_and_fill_style(109, 5);
    let column_style = apply_font_and_fill_style(114, 5);
    let default_font_fill_style = font_and_apply_fill_style(5);
    let params = params_with_styles(&[
        (1045, default_font_fill_style),
        (1760, column_style.clone()),
        (1766, text_style),
    ]);
    let mut metrics = CleanSheetMetrics::default();
    metrics.column_definitions.add(ColumnDefinition {
        min: 2,
        max: 3,
        cell_xf: Some(column_style),
        hidden: false,
    });
    metrics.column_definitions.finalize();

    let row_xml = br#"<row r="8" spans="1:3" ht="12.75" x14ac:dyDescent="0.2"><c r="A8" s="1766"><v>2</v></c><c r="C8" s="1045"/></row>"#;

    let cleaned = replace_single_row_with_metrics(row_xml, &params, &mut metrics);

    assert_eq!(cleaned, row_xml);
}

#[test]
fn keeps_empty_cell_that_activates_column_font_in_auto_height_row() {
    let row_style = apply_font_and_fill_style(8, 2);
    let column_style = apply_font_and_fill_style(14, 2);
    let cell_style = apply_font_and_fill_style(14, 2);
    let params = params_with_styles(&[
        (161, row_style),
        (241, column_style.clone()),
        (1186, cell_style),
    ]);
    let mut metrics = CleanSheetMetrics::default();
    metrics.column_definitions.add(ColumnDefinition {
        min: 12,
        max: 12,
        cell_xf: Some(column_style),
        hidden: false,
    });
    metrics.column_definitions.finalize();

    let row_xml = br#"<row r="91" spans="1:13" s="161" customFormat="1" ht="9.75" x14ac:dyDescent="0.2"><c r="L91" s="1186"/></row>"#;

    let cleaned = replace_single_row_with_metrics(row_xml, &params, &mut metrics);

    assert_eq!(cleaned, row_xml);
}

#[test]
fn keeps_empty_row_even_without_height_when_cells_are_removed() {
    let mut params = params_with_styles(&[]);
    params.cleanup = CleanupSwitches {
        keep_textless_default_font_representatives: false,
        ..CleanupSwitches::default()
    };

    let row_xml = br#"<row r="15"><c r="A15"/></row>"#;

    let cleaned = replace_single_row(row_xml, &params);

    assert_eq!(cleaned, br#"<row r="15"/>"#);
}

#[test]
fn keeps_empty_row_after_cell_range_even_without_height() {
    let params = params_with_styles(&[]);

    let row_xml = br#"<row r="16"></row>"#;

    let cleaned = replace_single_empty_row_after_cell_range(row_xml, &params);

    assert_eq!(cleaned, br#"<row r="16"/>"#);
}

#[test]
fn fixed_height_preserves_each_vertically_aligned_blank_cell() {
    let styles = crate::styles::parse_xfs(
        br#"<cellXfs><xf fontId="1"/><xf fontId="0" applyAlignment="1"><alignment vertical="center"/></xf></cellXfs>"#,
    ).unwrap();
    let params = params_with_styles(&[(0, styles[0].clone()), (1, styles[1].clone())]);
    // Destatis Z2 / A2 uses another font. Keeping only F2 changes its baseline.
    let row = br#"<row r="2" ht="20.1" customHeight="1"><c r="A2" s="0" t="inlineStr"><is><t>Millionen EUR</t></is></c><c r="F2" s="1"/><c r="G2" s="1"/><c r="H2" s="1"/><c r="I2" s="1"/><c r="J2" s="1"/><c r="K2" s="1"/></row>"#;
    assert_eq!(replace_single_row(row, &params), row);
}

#[test]
fn fixed_height_preserves_repeated_local_fonts_on_text_rows() {
    let params = params_with_styles(&[
        (0, apply_font_only_style(0)),
        (93, apply_font_only_style(8)),
    ]);
    // Hydropower row 508 shifts text when the second and third Arial blanks
    // disappear, despite a fixed height and the first Arial blank remaining.
    let row = br#"<row r="508" ht="14.25" customHeight="1"><c r="C508" t="inlineStr"><is><t>Hydropower</t></is></c><c r="BI508" s="93"/><c r="BQ508" s="93"/><c r="CI508" s="93"/></row>"#;
    assert_eq!(replace_single_row(row, &params), row);
}

#[test]
fn fixed_height_vertical_alignment_does_not_preserve_contentless_rows() {
    let styles = crate::styles::parse_xfs(
        br#"<cellXfs><xf fontId="0" applyAlignment="1"><alignment vertical="center"/></xf></cellXfs>"#,
    ).unwrap();
    let params = params_with_styles(&[(0, styles[0].clone())]);
    let row = br#"<row r="2" ht="20.1" customHeight="1"><c r="F2" s="0"/><c r="G2" s="0"/></row>"#;
    let cleaned = replace_single_row(row, &params);
    assert!(!cleaned.windows(2).any(|bytes| bytes == b"<c"));
}

#[test]
fn preserves_font_representatives_even_at_fixed_height() {
    let params = params_with_styles(&[(427, font_only_style()), (429, font_only_style())]);

    let row_xml = br#"<row r="15" spans="1:8" s="429" customFormat="1" ht="27" customHeight="1"><c r="A15" s="8" t="s"><v>1</v></c><c r="B15" s="427"/><c r="C15" s="429"/><c r="D15" s="429"/></row>"#;

    let cleaned = replace_single_row(row_xml, &params);

    assert_eq!(
        cleaned,
        br#"<row r="15" spans="1:3" s="429" customFormat="1" ht="27" customHeight="1"><c r="A15" s="8" t="s"><v>1</v></c><c r="B15" s="427"/><c r="C15" s="429"/></row>"#
    );
}

#[test]
fn keeps_structural_empty_style_anchor_when_custom_height_row_would_lose_style() {
    let params = params_with_styles(&[
        (6, relevant_style()),
        (12, font_only_style()),
        (47, font_only_style()),
    ]);

    let row_xml = br#"<row r="29" spans="1:13" s="12" customFormat="1" ht="13.2" customHeight="1"><c r="A29" s="12" t="s"><v>1</v></c><c r="C29" s="6"/><c r="D29" s="47" t="s"><v>2</v></c></row>"#;

    let cleaned = replace_single_row(row_xml, &params);

    assert_eq!(
        cleaned,
        br#"<row r="29" spans="1:13" s="12" customFormat="1" ht="13.2" customHeight="1"><c r="A29" s="12" t="s"><v>1</v></c><c r="C29" s="6"/><c r="D29" s="47" t="s"><v>2</v></c></row>"#
    );
}

#[test]
fn preserves_distinct_font_only_cell_at_fixed_height() {
    let params = params_with_styles(&[
        (6, no_empty_cell_visible_style()),
        (12, font_only_style()),
        (47, font_only_style()),
    ]);

    let row_xml = br#"<row r="29" spans="1:13" s="12" customFormat="1" ht="13.2" customHeight="1"><c r="A29" s="12" t="s"><v>1</v></c><c r="C29" s="6"/><c r="D29" s="47" t="s"><v>2</v></c></row>"#;

    let cleaned = replace_single_row(row_xml, &params);

    assert_eq!(cleaned, row_xml);
}

#[test]
fn preserves_font_representative_in_hidden_fixed_height_row() {
    let params = params_with_styles(&[(8, font_only_style()), (427, font_only_style())]);

    let row_xml = br#"<row r="15" hidden="1" spans="1:8" ht="27" customHeight="1"><c r="A15" s="8" t="s"><v>1</v></c><c r="B15" s="427"/></row>"#;

    let cleaned = replace_single_row(row_xml, &params);

    assert_eq!(cleaned, row_xml);
}

#[test]
fn keeps_column_font_style_representative_without_tail_anchor_when_row_has_no_custom_height() {
    let column_style = apply_font_only_style(4);
    let cell_style = apply_font_only_style(8);
    let params = params_with_styles(&[(4, column_style.clone()), (8, cell_style)]);
    let mut metrics = metrics_with_column_style(column_style, false);

    let row_xml = br#"<row r="3"><c r="A3" s="8"/></row>"#;

    let cleaned = replace_single_row_with_metrics(row_xml, &params, &mut metrics);

    assert_eq!(cleaned, row_xml);
    assert_eq!(metrics.kept_cell_states.len(), 1);
    assert!((metrics.deleted_cell_count == 0));
    assert_eq!(metrics.tail_anchor_max_row, None);
}

/// Kulturfinanzbericht, Impressum!B16 supplies Arial MT 12 without applyFont.
/// Removing it changes Excel's automatic height from 15 to 12.75 points.
#[test]
fn automatic_height_keeps_font_without_apply_font_or_row_style() {
    let styles = crate::styles::parse_xfs(
        br#"<cellXfs><xf fontId="0"/><xf numFmtId="0" fontId="3" fillId="0" borderId="0" xfId="1" applyAlignment="1" applyProtection="1"/><xf fontId="83" applyFont="1"/></cellXfs>"#,
    )
    .unwrap();
    let params = params_with_styles(&[
        (0, styles[0].clone()),
        (1, styles[1].clone()),
        (2, styles[2].clone()),
    ]);
    let source = br#"<row r="16" spans="1:3" ht="15"><c r="A16" s="2" t="s"><v>85</v></c><c r="B16" s="1"/><c r="C16" s="1"/></row>"#;
    let expected = br#"<row r="16" spans="1:2" ht="15"><c r="A16" s="2" t="s"><v>85</v></c><c r="B16" s="1"/></row>"#;
    assert_eq!(replace_single_row(source, &params), expected);
}

#[test]
fn keeps_hidden_column_font_style_representative_without_tail_anchor_when_row_has_no_custom_height()
{
    let column_style = apply_font_only_style(4);
    let cell_style = apply_font_only_style(8);
    let params = params_with_styles(&[(4, column_style.clone()), (8, cell_style)]);
    let mut metrics = metrics_with_column_style(column_style, true);

    let row_xml = br#"<row r="3"><c r="A3" s="8"/></row>"#;

    let cleaned = replace_single_row_with_metrics(row_xml, &params, &mut metrics);

    assert_eq!(cleaned, row_xml);
    assert_eq!(metrics.kept_cell_states.len(), 1);
    assert!((metrics.deleted_cell_count == 0));
    assert_eq!(metrics.tail_anchor_max_row, None);
}

#[test]
fn keeps_column_font_style_representative_when_row_has_content_cell() {
    let column_style = apply_font_only_style(4);
    let cell_style = apply_font_only_style(8);
    let params = params_with_styles(&[(4, column_style.clone()), (8, cell_style)]);
    let mut metrics = metrics_with_column_style(column_style, false);

    let row_xml = br#"<row r="3"><c r="A3" s="8"/><c r="B3"><v>1</v></c></row>"#;

    let cleaned = replace_single_row_with_metrics(row_xml, &params, &mut metrics);

    assert_eq!(cleaned, row_xml);
    assert_eq!(metrics.kept_cell_states.len(), 2);
    assert!((metrics.deleted_cell_count == 0));
    assert_eq!(metrics.tail_anchor_max_row, Some(3));
}

#[test]
fn keeps_column_font_style_representative_when_only_other_content_cell_is_hidden() {
    let column_style = apply_font_only_style(4);
    let cell_style = apply_font_only_style(8);
    let params = params_with_styles(&[(4, column_style.clone()), (8, cell_style)]);
    let mut metrics = CleanSheetMetrics::default();
    metrics.column_definitions.add(ColumnDefinition {
        min: 1,
        max: 1,
        cell_xf: Some(column_style),
        hidden: false,
    });
    metrics.column_definitions.add(ColumnDefinition {
        min: 2,
        max: 2,
        cell_xf: None,
        hidden: true,
    });
    metrics.column_definitions.finalize();

    let row_xml = br#"<row r="3"><c r="A3" s="8"/><c r="B3"><v>1</v></c></row>"#;

    let cleaned = replace_single_row_with_metrics(row_xml, &params, &mut metrics);

    assert_eq!(cleaned, row_xml);
    assert_eq!(metrics.kept_cell_states.len(), 2);
    assert!((metrics.deleted_cell_count == 0));
}

#[test]
fn keeps_column_font_style_representative_when_row_has_visible_fill_cell() {
    let column_style = apply_font_only_style(4);
    let font_cell_style = apply_font_only_style(8);
    let fill_cell_style = visible_fill_style();
    let params = params_with_styles(&[
        (4, column_style.clone()),
        (8, font_cell_style),
        (9, fill_cell_style),
    ]);
    let mut metrics = metrics_with_column_style(column_style, false);

    let row_xml = br#"<row r="3"><c r="A3" s="8"/><c r="B3" s="9"/></row>"#;

    let cleaned = replace_single_row_with_metrics(row_xml, &params, &mut metrics);

    assert_eq!(cleaned, row_xml);
    assert_eq!(metrics.kept_cell_states.len(), 2);
    assert!((metrics.deleted_cell_count == 0));
    assert_eq!(metrics.tail_anchor_max_row, Some(3));
}

#[test]
fn visible_row_style_keeps_column_font_style_representative_as_tail_part() {
    let column_style = apply_font_only_style(4);
    let font_cell_style = apply_font_only_style(8);
    let row_style = visible_fill_style();
    let params = params_with_styles(&[
        (4, column_style.clone()),
        (8, font_cell_style),
        (9, row_style),
    ]);
    let mut metrics = metrics_with_column_style(column_style, false);

    let row_xml = br#"<row r="3" s="9"><c r="A3" s="8"/></row>"#;

    let cleaned = replace_single_row_with_metrics(row_xml, &params, &mut metrics);

    assert_eq!(cleaned, row_xml);
    assert_eq!(metrics.kept_cell_states.len(), 1);
    assert!((metrics.deleted_cell_count == 0));
    assert_eq!(metrics.tail_anchor_max_row, Some(3));
}

#[test]
fn removing_later_custom_height_representative_recomputes_tail_anchor() {
    let params = params_with_styles(&[]);
    let sheet_data = br#"<row r="10"><c r="A10"><v>keep</v></c></row><row r="20" customFormat="1" ht="12.75" customHeight="1"><c r="A20"/></row>"#;
    let mut metrics = CleanSheetMetrics::default();

    let cleaned = clean_sheet_rows_and_cells_in_cell_range(sheet_data, &params, &mut metrics)
        .expect("row cleanup should succeed");

    assert_eq!(metrics.tail_anchor_max_row, Some(10));
    assert!(!String::from_utf8_lossy(&cleaned).contains(r#"r="A20""#));
    let trimmed = trim_trailing_layout_only_rows(&cleaned, &params, &mut metrics);
    let trimmed = String::from_utf8_lossy(&trimmed);

    assert!(trimmed.contains(r#"r="10""#));
    assert!(trimmed.contains(r#"<v>keep</v>"#));
    assert!(!trimmed.contains(r#"r="20""#));
}

#[test]
fn does_not_add_custom_height_to_already_empty_row_with_height() {
    let params = params_with_styles(&[(429, font_only_style())]);

    let row_xml = br#"<row r="16" customFormat="1" ht="27"/>"#;

    let cleaned = replace_single_row(row_xml, &params);

    assert_eq!(cleaned, br#"<row r="16" customFormat="1" ht="27"/>"#);
}

#[test]
fn does_not_add_custom_height_to_empty_row_after_cell_range_with_height() {
    let params = params_with_styles(&[(429, font_only_style())]);

    let row_xml = br#"<row r="16" customFormat="1" ht="27"/>"#;

    let cleaned = replace_single_empty_row_after_cell_range(row_xml, &params);

    assert_eq!(cleaned, br#"<row r="16" customFormat="1" ht="27"/>"#);
}

#[test]
fn postprocess_preserves_hidden_empty_rows_but_cleans_attributes() {
    let params = params_with_styles(&[]);
    let sheet_data = br#"<row r="307905" spans="1:117" hidden="1" x14ac:dyDescent="0.25"></row><row r="307906" spans="1:117" hidden="1" x14ac:dyDescent="0.25"></row><row r="307907" spans="1:117" hidden="1" x14ac:dyDescent="0.25"></row><row r="307908" spans="1:117" hidden="1" x14ac:dyDescent="0.25"></row>"#;
    let mut metrics = CleanSheetMetrics::default();

    let cleaned = clean_sheet_rows_and_cells_in_cell_range(sheet_data, &params, &mut metrics)
        .expect("hidden empty rows should clean");
    let cleaned = String::from_utf8(cleaned).unwrap();

    assert!(
        cleaned.contains(r#"<row r="307905" spans="1:117" hidden="1" x14ac:dyDescent="0.25"/>"#)
    );
    assert!(
        cleaned.contains(r#"<row r="307906" spans="1:117" hidden="1" x14ac:dyDescent="0.25"/>"#)
    );
    assert!(
        cleaned.contains(r#"<row r="307907" spans="1:117" hidden="1" x14ac:dyDescent="0.25"/>"#)
    );
    assert!(
        cleaned.contains(r#"<row r="307908" spans="1:117" hidden="1" x14ac:dyDescent="0.25"/>"#)
    );
    assert!(cleaned.contains("dyDescent"));
}

#[test]
fn row_view_borrows_header_and_style_in_arbitrary_attribute_order() {
    use crate::sheet::row_view::RowView;
    let params = params_with_styles(&[(7, relevant_style())]);
    let attributes = br#" customHeight='1' data-note='hidden="1" r="999"' ht = "12" s='7' r='42' spans='1:8' hidden='0'"#;
    let row = RowView::parse(attributes, &params).unwrap();
    assert_eq!(row.reference, b"42");
    assert_eq!(row.number, Some(42));
    assert!(!row.hidden);
    assert!(row.has_height && row.has_custom_height);
    assert!(std::ptr::eq(
        row.raw_attributes.as_ptr(),
        attributes.as_ptr()
    ));
    assert!(std::ptr::eq(
        row.style.unwrap(),
        &params.patterns.xfs_by_index[&7]
    ));
    let (start, end) = row.spans.unwrap();
    assert_eq!(&attributes[start..end], b"1:8");
}

#[test]
fn invalid_row_header_is_preserved_without_partial_cleanup() {
    use super::replace_row_bytes;
    let params = params_with_styles(&[]);
    let raw = br#"<row r="7" hidden="1><c r="A7"/></row>"#;
    let mut metrics = CleanSheetMetrics::default();
    let result = replace_row_bytes(
        raw,
        br#" r="7" hidden="1"#,
        Some(br#"<c r="A7"/>"#),
        &params,
        &mut metrics,
    );
    assert!(matches!(result, std::borrow::Cow::Borrowed(_)));
    assert_eq!(result.as_ref(), raw);
    assert!(metrics.kept_cell_states.is_empty() && (metrics.deleted_cell_count == 0));
}

#[test]
fn self_closing_row_stays_borrowed_and_still_records_visible_style() {
    let params = params_with_styles(&[(7, relevant_style())]);
    let raw = br#"<row r="42" s="7"/>"#;
    let attr = br#" r="42" s="7""#;
    for after_range in [false, true] {
        let mut metrics = CleanSheetMetrics::default();
        let result = if after_range {
            super::replace_empty_row_after_cell_range_bytes(raw, attr, &params, &mut metrics)
        } else {
            super::replace_row_bytes(raw, attr, None, &params, &mut metrics)
        };
        assert!(matches!(result, std::borrow::Cow::Borrowed(_)));
        assert_eq!(result.as_ref(), raw);
        assert_eq!(metrics.visible_content_bounds.max_row, Some(42));
        assert_eq!(metrics.tail_anchor_max_row, Some(42));
    }
}

#[test]
fn recleaned_row_does_not_reuse_old_content_or_remove_old_cell_records() {
    let params = params_with_styles(&[(9, font_only_style())]);
    let mut metrics = CleanSheetMetrics::default();
    let original =
        br#"<row r="3" customHeight="1"><c r="A3"><v>keep</v></c><c r="B3" s="9"/></row>"#;
    let first = replace_single_row_with_metrics(original, &params, &mut metrics);
    assert_eq!(first, original);
    let previous_cells = metrics.kept_cell_states.len();
    // The reference pass removed the content cell. The remaining representative
    // must be judged against the current row, even with older metrics present.
    let changed = br#"<row r="3" customHeight="1"><c r="B3" s="9"/></row>"#;
    let second = replace_single_row_with_metrics(changed, &params, &mut metrics);
    assert_eq!(second, br#"<row r="3" customHeight="1"/>"#);
    assert_eq!(metrics.kept_cell_states.len(), previous_cells);
    assert_eq!(metrics.kept_cell_states[0].col, 1);
}

#[test]
fn spans_use_only_current_row_cells_after_recleaning() {
    let mut params = params_with_styles(&[]);
    params.cleanup.keep_textless_default_font_representatives = false;
    let mut metrics = CleanSheetMetrics::default();
    let previous = br#"<row r="3" spans="1:26"><c r="Z3"><v>old</v></c></row>"#;
    replace_single_row_with_metrics(previous, &params, &mut metrics);
    let current = br#"<row r="3" spans="1:26"><c r="A3"><v>keep</v></c><c r="Z3"/></row>"#;
    let cleaned = replace_single_row_with_metrics(current, &params, &mut metrics);
    assert_eq!(
        cleaned,
        br#"<row r="3" spans="1:1"><c r="A3"><v>keep</v></c></row>"#
    );
}

#[test]
fn spans_exclude_pruned_representatives_but_include_retained_visible_cells() {
    let params = params_with_styles(&[(7, relevant_style()), (9, font_only_style())]);
    let original =
        br#"<row r="3" spans="1:26" customHeight="1"><c r="A3" s="7"/><c r="Z3" s="9"/></row>"#;
    assert_eq!(
        replace_single_row(original, &params),
        br#"<row r="3" spans="1:1" customHeight="1"><c r="A3" s="7"/></row>"#
    );
}

#[test]
fn cell_attributes_are_scanned_once_in_any_order_and_quoted_values_are_skipped() {
    let params = params_with_styles(&[(7, relevant_style())]);
    let original = br#"<row r="3"><c s = '7' data-note='r="Z99" s="0"' r='A3'/></row>"#;
    let mut metrics = CleanSheetMetrics::default();
    let cleaned =
        clean_sheet_rows_and_cells_in_cell_range(original, &params, &mut metrics).unwrap();
    assert_eq!(cleaned, original);
    assert_eq!(metrics.kept_cell_states.len(), 1);
    assert_eq!(metrics.kept_cell_states[0].col, 1);
    assert_eq!(metrics.kept_cell_states[0].row, 3);
}

#[test]
fn spans_match_numeric_row_references_with_leading_zeroes() {
    let mut params = params_with_styles(&[]);
    params.cleanup.keep_textless_default_font_representatives = false;
    let original = br#"<row r="03" spans="1:26"><c r="A3"><v>keep</v></c><c r="Z3"/></row>"#;
    assert_eq!(
        replace_single_row(original, &params),
        br#"<row r="03" spans="1:1"><c r="A3"><v>keep</v></c></row>"#
    );
}

fn reference_cell_block(bytes: &[u8]) -> Option<(usize, bool)> {
    let tag_end = crate::xml::find_byte_from(bytes, b'>', 0)?;
    let end = if tag_end > 0 && bytes[tag_end - 1] == b'/' {
        tag_end + 1
    } else {
        tag_end + 1 + crate::xml::find_bytes(&bytes[tag_end + 1..], b"</c>")? + 4
    };
    Some((end, crate::sheet::cells::has_content(&bytes[..end])))
}

#[test]
fn fused_cell_scan_preserves_content_and_boundary_semantics() {
    let headers = ["<c r=\"A1\">", "<c a=\"<v>\">", "<c>"];
    let contents = [
        "",
        "<v>1</v>",
        "<f/>",
        "<f x=\"1\">A1</f>",
        "<is><t>text</t></is>",
        "<foo/>",
        "<f\tx=\"1\"/>",
        "<!-- <v> -->",
        "<extension/>",
        "<is >x</is>",
    ];
    for header in headers {
        for content in contents {
            let xml = format!("{header}{content}</c><c><v>next</v></c>");
            for end in 0..=xml.len() {
                let bytes = &xml.as_bytes()[..end];
                assert_eq!(
                    super::parse_cell_block(bytes, 0).map(|c| (c.end, c.has_content)),
                    reference_cell_block(bytes)
                );
            }
        }
    }
    for bytes in [
        b"<c/>".as_slice(),
        b"<c a=\"<v>\"/>",
        b"<c/><c><v>next</v></c>",
    ] {
        assert_eq!(
            super::parse_cell_block(bytes, 0).map(|c| (c.end, c.has_content)),
            reference_cell_block(bytes)
        );
    }
}

#[test]
#[ignore = "manual timing with CELL_SCAN_FIXTURE; no timing assertion"]
fn benchmark_fused_cell_scan() {
    let bytes =
        std::fs::read(std::env::var("CELL_SCAN_FIXTURE").expect("set CELL_SCAN_FIXTURE")).unwrap();
    let mut cells = Vec::new();
    let mut position = 0;
    while let Some(relative) = crate::xml::find_bytes(&bytes[position..], b"<c ") {
        let start = position + relative;
        let (length, _) = reference_cell_block(&bytes[start..]).unwrap();
        cells.push(&bytes[start..start + length]);
        position = start + length;
    }
    assert!(!cells.is_empty());
    for candidate in [false, true, true, false, true, false, false, true] {
        let start = std::time::Instant::now();
        let mut checksum = 0;
        for _ in 0..100 {
            for &cell in &cells {
                let cell = std::hint::black_box(cell);
                let (end, content) = if candidate {
                    let block = super::parse_cell_block(cell, 0).unwrap();
                    (block.end, block.has_content)
                } else {
                    reference_cell_block(cell).unwrap()
                };
                checksum += end + usize::from(content);
            }
        }
        std::hint::black_box(checksum);
        eprintln!(
            "candidate={candidate} cells={} elapsed_us={} checksum={checksum}",
            cells.len(),
            start.elapsed().as_micros()
        );
    }
}

fn promotion_params() -> CleanSheetParameters {
    let xml = br#"<styleSheet><cellXfs count="4">
      <xf fontId="8" fillId="0" borderId="0" numFmtId="0" xfId="0"/>
      <xf fontId="8" fillId="0" borderId="0" numFmtId="0" xfId="0" applyFont="1"/>
      <xf fontId="8" fillId="0" borderId="0" numFmtId="0" xfId="0" applyFont="1"><alignment vertical="center"/></xf>
      <xf fontId="4" fillId="0" borderId="0" numFmtId="0" xfId="0" applyFont="1"/>
    </cellXfs></styleSheet>"#;
    let mut params = params_with_styles(&[]);
    params.patterns = WorkbookSpecificPatterns::new(crate::styles::parse_xfs(xml).unwrap(), None);
    params
}

fn promotion_columns(
    params: &CleanSheetParameters,
    trailing_font_matches: bool,
) -> CleanSheetMetrics {
    let mut metrics = CleanSheetMetrics::default();
    for (min, max, style) in [
        (1, 4, 3),
        (5, 16384, if trailing_font_matches { 1 } else { 3 }),
    ] {
        metrics.column_definitions.add(ColumnDefinition {
            min,
            max,
            cell_xf: Some(params.patterns.xfs_by_index[&style].clone()),
            hidden: false,
        });
    }
    metrics.column_definitions.finalize();
    metrics
}

const PROMOTION_ROW: &[u8] = br#"<row r="1" ht="9" customHeight="1"><c r="A1" s="2"><v>unchanged text</v></c><c r="B1" s="2"/><c r="C1" s="2"/><c r="D1" s="2"/></row>"#;

#[test]
fn fixed_height_row_promotion_preserves_the_original_default_font() {
    let mut params = promotion_params();
    params.patterns.xfs_by_index.get_mut(&0).unwrap().font_id = Some(0);
    let result = replace_single_row_with_metrics(
        PROMOTION_ROW,
        &params,
        &mut promotion_columns(&params, true),
    );
    assert_eq!(result, PROMOTION_ROW);
}

#[test]
fn explicit_row_font_keeps_cell_overrides_even_without_content_or_automatic_height() {
    let params = promotion_params();
    for height in ["", " ht=\"9\" customHeight=\"1\""] {
        for content in ["", "<c r=\"C1\" s=\"3\"><v>keep</v></c>"] {
            let input = format!("<row r=\"1\" s=\"2\" customFormat=\"1\"{height}><c r=\"A1\" s=\"3\"/><c r=\"B1\" s=\"3\"/>{content}</row>");
            let cleaned = replace_single_row_with_metrics(
                input.as_bytes(), &params, &mut promotion_columns(&params, false));
            assert_eq!(cleaned, input.as_bytes());
        }
    }
}

#[test]
fn row_font_promotion_preserves_text_and_local_vertical_alignment() {
    let params = promotion_params();
    assert_eq!(params.patterns.xfs_by_index[&2].row_font_style_id, Some(1));
    let mut metrics = promotion_columns(&params, true);
    let result = replace_single_row_with_metrics(PROMOTION_ROW, &params, &mut metrics);
    // A font-only row XF cannot replace the blank cells' vertical alignment.
    assert_eq!(result, br#"<row r="1" ht="9" customHeight="1" s="1" customFormat="1"><c r="A1" s="2"><v>unchanged text</v></c><c r="B1" s="2"/><c r="C1" s="2"/><c r="D1" s="2"/></row>"#);
    assert_eq!(metrics.deleted_cell_count, 0);
    let second =
        replace_single_row_with_metrics(&result, &params, &mut promotion_columns(&params, true));
    assert_eq!(result, second);
}

#[test]
fn row_font_promotion_requires_a_font_target_but_accepts_a_separate_representative() {
    let mut params = promotion_params();
    params.patterns.xfs_by_index.get_mut(&2).unwrap().apply_font = false;
    let result = replace_single_row_with_metrics(
        PROMOTION_ROW,
        &params,
        &mut promotion_columns(&params, true),
    );
    assert!(String::from_utf8(result).unwrap().contains("s=\"1\" customFormat=\"1\""));

    params.patterns.xfs_by_index.get_mut(&2).unwrap().row_font_style_id = None;
    let result = replace_single_row_with_metrics(
        PROMOTION_ROW,
        &params,
        &mut promotion_columns(&params, true),
    );
    assert!(!String::from_utf8(result).unwrap().contains("customFormat"));
}

#[test]
fn row_font_promotion_rejects_different_implicit_font_or_unstyled_value() {
    let params = promotion_params();
    let a = replace_single_row_with_metrics(
        PROMOTION_ROW,
        &params,
        &mut promotion_columns(&params, false),
    );
    assert!(!String::from_utf8(a).unwrap().contains("customFormat"));
    let unstyled = String::from_utf8(PROMOTION_ROW.to_vec())
        .unwrap()
        .replace("r=\"A1\" s=\"2\"", "r=\"A1\"");
    let b = replace_single_row_with_metrics(
        unstyled.as_bytes(),
        &params,
        &mut promotion_columns(&params, true),
    );
    assert!(!String::from_utf8(b).unwrap().contains("customFormat"));
}

#[test]
fn row_font_promotion_keeps_existing_row_formats_and_merged_rows() {
    let params = promotion_params();
    let mut metrics = promotion_columns(&params, true);
    metrics.merge_cell_ranges.push(crate::models::CellRange {
        start_row: 1,
        end_row: 1,
        start_col: 1,
        end_col: 2,
    });
    let a = replace_single_row_with_metrics(PROMOTION_ROW, &params, &mut metrics);
    assert!(!String::from_utf8(a).unwrap().contains("customFormat"));
    let existing = String::from_utf8(PROMOTION_ROW.to_vec())
        .unwrap()
        .replace("<row ", "<row s=\"3\" customFormat=\"1\" ");
    let b = replace_single_row_with_metrics(
        existing.as_bytes(),
        &params,
        &mut promotion_columns(&params, true),
    );
    assert!(String::from_utf8(b)
        .unwrap()
        .starts_with("<row s=\"3\" customFormat=\"1\""));
}

#[test]
fn dense_full_width_row_compacts_identical_empty_styles_into_row_header() {
    let params = promotion_params();
    let mut input = String::from("<row r=\"1\" ht=\"9\" customHeight=\"1\">");
    for col in 1..=16384 {
        let mut n = col;
        let mut name = Vec::new();
        while n > 0 {
            n -= 1;
            name.push(b'A' + (n % 26) as u8);
            n /= 26;
        }
        name.reverse();
        let name = String::from_utf8(name).unwrap();
        if col == 1 {
            input.push_str("<c r=\"A1\" s=\"3\"><v>keep</v></c>");
        } else {
            input.push_str(&format!("<c r=\"{name}1\" s=\"2\"/>"));
        }
    }
    input.push_str("</row>");
    let mut metrics = promotion_columns(&params, false);
    let result = replace_single_row_with_metrics(input.as_bytes(), &params, &mut metrics);
    assert_eq!(result, br#"<row r="1" ht="9" customHeight="1" s="2" customFormat="1"><c r="A1" s="3"><v>keep</v></c></row>"#);
    assert_eq!(metrics.deleted_cell_count, 16383);
    let mut merged = promotion_columns(&params, false);
    merged.merge_cell_ranges.push(crate::models::CellRange {
        start_col: 3,
        end_col: 4,
        start_row: 1,
        end_row: 1,
    });
    let with_merge = replace_single_row_with_metrics(input.as_bytes(), &params, &mut merged);
    let text = String::from_utf8(with_merge).unwrap();
    assert!(text.contains("s=\"2\" customFormat=\"1\""));
    assert!(text.contains("<c r=\"C1\" s=\"2\"/>"));
    assert!(text.contains("<c r=\"D1\" s=\"2\"/>"));
    assert_eq!(merged.deleted_cell_count, 16381);
}

fn dense_row_with_missing_cells(missing: &[u32], has_content: bool) -> Vec<u8> {
    let mut row = String::from("<row r=\"1\" ht=\"9\" customHeight=\"1\">");
    for column in 1..=16384 {
        if missing.contains(&column) {
            continue;
        }
        let mut n = column;
        let mut name = Vec::new();
        while n > 0 {
            n -= 1;
            name.push(b'A' + (n % 26) as u8);
            n /= 26;
        }
        name.reverse();
        let name = String::from_utf8(name).unwrap();
        if column == 1 && has_content {
            row.push_str("<c r=\"A1\" s=\"3\"><v>keep</v></c>");
        } else {
            row.push_str(&format!("<c r=\"{name}1\" s=\"2\"/>"));
        }
    }
    row.push_str("</row>");
    row.into_bytes()
}

#[test]
fn dense_row_preserves_internal_and_trailing_column_styles_on_repeat_cleanup() {
    let params = promotion_params();
    let input = dense_row_with_missing_cells(&[5, 30, 16383, 16384], true);
    let mut metrics = promotion_columns(&params, false);
    let cleaned = replace_single_row_with_metrics(&input, &params, &mut metrics);
    assert_eq!(cleaned, br#"<row r="1" ht="9" customHeight="1" s="2" customFormat="1"><c r="A1" s="3"><v>keep</v></c><c r="E1" s="3"/><c r="AD1" s="3"/><c r="XFC1" s="3"/><c r="XFD1" s="3"/></row>"#);
    assert_eq!(metrics.deleted_cell_count, 16379);
    let second = replace_single_row_with_metrics(
        &cleaned, &params, &mut promotion_columns(&params, false));
    assert_eq!(cleaned, second);
}

#[test]
fn dense_empty_row_does_not_promote_a_different_default_font() {
    let mut params = promotion_params();
    params.patterns.xfs_by_index.get_mut(&0).unwrap().font_id = Some(0);
    let input = dense_row_with_missing_cells(&[16384], false);
    let cleaned = replace_single_row_with_metrics(
        &input, &params, &mut CleanSheetMetrics::default());
    // Keep the original row default instead of promoting a different font.
    assert_eq!(cleaned, br#"<row r="1" ht="9" customHeight="1"/>"#);
    let second = replace_single_row_with_metrics(
        &cleaned, &params, &mut CleanSheetMetrics::default());
    assert_eq!(cleaned, second);
}

#[test]
fn dense_row_restores_full_column_format_including_fill_and_alignment() {
    let mut params = promotion_params();
    let xml = br#"<styleSheet><cellXfs>
      <xf fontId="8" fillId="0" borderId="0"/>
      <xf fontId="8" fillId="0" borderId="0" applyFont="1"/>
      <xf fontId="8" fillId="0" borderId="0" applyFont="1"><alignment vertical="center"/></xf>
      <xf fontId="4" fillId="4" borderId="0" numFmtId="49" applyFill="1" applyFont="1"><alignment horizontal="right"/></xf>
    </cellXfs></styleSheet>"#;
    params.patterns = WorkbookSpecificPatterns::new(crate::styles::parse_xfs(xml).unwrap(), None);
    let input = dense_row_with_missing_cells(&[16384], true);
    let cleaned = replace_single_row_with_metrics(
        &input, &params, &mut promotion_columns(&params, false));
    assert_eq!(cleaned, br#"<row r="1" ht="9" customHeight="1" s="2" customFormat="1"><c r="A1" s="3"><v>keep</v></c><c r="XFD1" s="3"/></row>"#);
    let second = replace_single_row_with_metrics(
        &cleaned, &params, &mut promotion_columns(&params, false));
    assert_eq!(cleaned, second);
}

#[test]
fn dense_row_does_not_restore_unknown_or_ambiguous_column_formats() {
    let params = promotion_params();
    let input = dense_row_with_missing_cells(&[16384], true);
    let mut unknown = params.patterns.xfs_by_index[&3].clone();
    unknown.non_font_style_id = Some(999);
    let mut same_font = params.patterns.xfs_by_index[&1].clone();
    same_font.non_font_style_id = Some(999);
    for (style, hidden) in [
        (None, false), (Some(unknown), false), (Some(same_font), false),
        (Some(params.patterns.xfs_by_index[&3].clone()), true),
    ] {
        let mut metrics = promotion_columns(&params, false);
        metrics.column_definitions.add(ColumnDefinition {
            min: 16384, max: 16384, cell_xf: style, hidden,
        });
        metrics.column_definitions.finalize();
        let cleaned = replace_single_row_with_metrics(&input, &params, &mut metrics);
        let text = String::from_utf8(cleaned).unwrap();
        let header = text.split_once('>').unwrap().0;
        // The identical default font may promote alone. Unknown column
        // components must never acquire the dominant cell's full style.
        if header.contains("customFormat") {
            assert!(header.contains(" s=\"1\""));
        }
    }
}

#[test]
fn dense_row_limits_added_cells_and_respects_disabled_font_protection() {
    let mut params = promotion_params();
    let gaps: Vec<_> = (16320..=16384).collect();
    let input = dense_row_with_missing_cells(&gaps, true);
    let cleaned = replace_single_row_with_metrics(
        &input, &params, &mut promotion_columns(&params, false));
    assert!(!String::from_utf8(cleaned).unwrap().contains("customFormat"));

    params.cleanup.keep_textless_column_style_representatives = false;
    let input = dense_row_with_missing_cells(&[16384], true);
    let cleaned = replace_single_row_with_metrics(
        &input, &params, &mut promotion_columns(&params, false));
    assert!(!String::from_utf8(cleaned).unwrap().contains("customFormat"));
}

#[test]
fn column_font_coverage_checks_exact_overrides_inside_ranges() {
    let params = promotion_params();
    let mut metrics = promotion_columns(&params, true);
    metrics.column_definitions.add(ColumnDefinition {
        min: 50,
        max: 50,
        cell_xf: Some(params.patterns.xfs_by_index[&3].clone()),
        hidden: true,
    });
    metrics.column_definitions.finalize();
    assert!(!metrics.column_definitions.has_uniform_font(5, 16384, 8));
    assert!(metrics.column_definitions.has_uniform_font(51, 16384, 8));
}

#[test]
fn row_font_promotion_does_not_replace_a_different_inherited_fill() {
    let params = promotion_params();
    let mut metrics = promotion_columns(&params, true);
    let mut colored = params.patterns.xfs_by_index[&1].clone();
    colored.fill_id = Some(4);
    colored.has_visible_fill = true;
    colored.has_fill_or_border = true;
    colored.non_font_style_id = Some(999);
    metrics.column_definitions.add(ColumnDefinition {
        min: 50,
        max: 50,
        cell_xf: Some(colored),
        hidden: false,
    });
    metrics.column_definitions.finalize();
    let result = replace_single_row_with_metrics(PROMOTION_ROW, &params, &mut metrics);
    assert!(!String::from_utf8(result).unwrap().contains("customFormat"));
}

#[test]
fn row_font_promotion_reuses_full_style_when_other_inherited_components_match() {
    let params = promotion_params();
    let mut metrics = promotion_columns(&params, true);
    metrics.column_definitions.add(ColumnDefinition {
        min: 5,
        max: 16384,
        cell_xf: Some(params.patterns.xfs_by_index[&2].clone()),
        hidden: false,
    });
    metrics.column_definitions.finalize();
    let result = replace_single_row_with_metrics(PROMOTION_ROW, &params, &mut metrics);
    assert_eq!(result, br#"<row r="1" ht="9" customHeight="1" s="2" customFormat="1"><c r="A1" s="2"><v>unchanged text</v></c></row>"#);
}

#[test]
fn hidden_font_representatives_are_deduplicated_across_style_ids() {
    for aggressive in [false, true] {
        let mut params = params_with_styles(&[(1, apply_font_only_style(3)),
            (2, apply_font_only_style(3)), (3, apply_font_only_style(4))]);
        params.cleanup.keep_textless_style_representatives = !aggressive;
        params.cleanup.keep_textless_column_style_representatives = !aggressive;
        let mut metrics = CleanSheetMetrics::default();
        metrics.column_definitions.add(ColumnDefinition {
            min: 1, max: 3, cell_xf: Some(apply_font_only_style(4)), hidden: true,
        });
        metrics.column_definitions.finalize();
        let cleaned = replace_single_row_with_metrics(
            br#"<row r="3"><c r="A3" s="1"/><c r="B3" s="2"/><c r="C3" s="1"/><c r="D3" s="3"><v>1</v></c></row>"#,
            &params, &mut metrics);
        let text = String::from_utf8(cleaned).unwrap();
        assert!(text.contains("r=\"A3\""));
        assert!(!text.contains("r=\"B3\""));
        assert!(!text.contains("r=\"C3\""));
    }
}

#[test]
fn preceding_visible_content_represents_hidden_font() {
    let params = params_with_styles(&[(1, apply_font_only_style(3)), (2, apply_font_only_style(3))]);
    let mut metrics = CleanSheetMetrics::default();
    metrics.column_definitions.add(ColumnDefinition {
        min: 2, max: 3, cell_xf: Some(apply_font_only_style(4)), hidden: true,
    });
    metrics.column_definitions.finalize();
    let cleaned = replace_single_row_with_metrics(
        br#"<row r="3"><c r="A3" s="1"><v>1</v></c><c r="B3" s="2"/><c r="C3" s="1"/></row>"#,
        &params, &mut metrics);
    let text = String::from_utf8(cleaned).unwrap();
    assert!(text.contains("r=\"A3\""));
    assert!(!text.contains("r=\"B3\""));
    assert!(!text.contains("r=\"C3\""));
}

#[test]
fn automatic_height_removes_repeated_cells_with_identical_column_fonts() {
    let params = duplicate_column_font_params(false);
    for height in ["", " ht=\"12.75\""] {
        let mut metrics = duplicate_column_font_metrics(&params);
        let row = format!("<row r=\"1\"{height}><c r=\"A1\" s=\"1\"><v>7</v></c><c r=\"B1\" s=\"1\"/><c r=\"C1\" s=\"1\"/></row>");
        let cleaned = replace_single_row_with_metrics(row.as_bytes(), &params, &mut metrics);
        let expected = format!("<row r=\"1\"{height}><c r=\"A1\" s=\"1\"><v>7</v></c><c r=\"B1\" s=\"1\"/></row>");
        assert_eq!(cleaned, expected.as_bytes());
        assert_eq!(metrics.deleted_cell_count, 1);
    }
}

#[test]
fn keeps_empty_column_font_overrides_when_font_records_differ() {
    let params = duplicate_column_font_params(true);
    for height in ["", " ht=\"12.75\"", " ht=\"12.75\" customHeight=\"1\""] {
        let mut metrics = duplicate_column_font_metrics(&params);
        let row = format!("<row r=\"1\"{height}><c r=\"A1\" s=\"1\"><v>7</v></c><c r=\"B1\" s=\"1\"/><c r=\"C1\" s=\"1\"/></row>");
        let cleaned = replace_single_row_with_metrics(row.as_bytes(), &params, &mut metrics);
        assert_eq!(cleaned, row.as_bytes());
        assert_eq!(metrics.deleted_cell_count, 0);
    }
}

fn duplicate_column_font_params(different_font: bool) -> CleanSheetParameters {
    let font_size = if different_font { 12 } else { 10 };
    let styles = format!(
        r#"<styleSheet><fonts count="3">
      <font><sz val="11"/><name val="Calibri"/></font>
      <font><sz val="10"/><color theme="1"/><name val="Arial"/><family val="2"/></font>
      <font><sz val="{font_size}"/><color theme="1"/><name val="Arial"/><family val="2"/></font>
    </fonts><cellXfs count="3">
      <xf fontId="0" fillId="0" borderId="0" numFmtId="0" xfId="0"/>
      <xf fontId="1" fillId="0" borderId="0" numFmtId="0" xfId="11" applyFont="1"/>
      <xf fontId="2" fillId="0" borderId="0" numFmtId="0" xfId="11"/>
    </cellXfs></styleSheet>"#
    );
    let mut params = params_with_styles(&[]);
    params.patterns = WorkbookSpecificPatterns::new(
        crate::styles::parse_xfs(styles.as_bytes()).unwrap(),
        None,
    );
    params
}

fn duplicate_column_font_metrics(params: &CleanSheetParameters) -> CleanSheetMetrics {
    let mut metrics = CleanSheetMetrics::default();
    metrics.column_definitions.add(ColumnDefinition {
        min: 2,
        max: 3,
        cell_xf: Some(params.patterns.xfs_by_index[&2].clone()),
        hidden: false,
    });
    metrics.column_definitions.finalize();
    metrics
}

fn uniform_fill_promotion_params() -> CleanSheetParameters {
    let styles = br#"<styleSheet>
      <fills count="4"><fill><patternFill patternType="none"/></fill>
        <fill><patternFill patternType="gray125"/></fill>
        <fill><patternFill patternType="solid"><fgColor rgb="FFFFFFFF"/></patternFill></fill>
        <fill><patternFill patternType="solid"><fgColor rgb="FFFFFF00"/></patternFill></fill>
      </fills>
      <borders count="2"><border/><border><bottom style="thin"/></border></borders>
      <cellXfs count="5">
        <xf fontId="8" fillId="0" borderId="0"/>
        <xf fontId="8" fillId="2" borderId="0" applyFont="1" applyFill="1"/>
        <xf fontId="4" fillId="2" borderId="0" applyFont="1" applyFill="1"/>
        <xf fontId="4" fillId="3" borderId="0" applyFont="1" applyFill="1"/>
        <xf fontId="4" fillId="2" borderId="0" applyFont="1"/>
      </cellXfs>
    </styleSheet>"#;
    let mut params = params_with_styles(&[]);
    params.patterns =
        WorkbookSpecificPatterns::new(crate::styles::parse_xfs(styles).unwrap(), None);
    params
}

fn full_width_filled_row(content_style: u32) -> Vec<u8> {
    let mut input = format!(
        "<row r=\"1\" ht=\"20.25\" customHeight=\"1\"><c r=\"A1\" s=\"{content_style}\"><v>keep</v></c>"
    );
    for col in 2..=16384 {
        let mut value = col;
        let mut name = Vec::new();
        while value > 0 {
            value -= 1;
            name.push(b'A' + (value % 26) as u8);
            value /= 26;
        }
        name.reverse();
        input.push_str(&format!(
            "<c r=\"{}1\" s=\"1\"/>",
            String::from_utf8(name).unwrap()
        ));
    }
    input.push_str("</row>");
    input.into_bytes()
}

fn filled_row_metrics() -> CleanSheetMetrics {
    let mut metrics = CleanSheetMetrics::default();
    metrics.merge_cell_ranges.push(crate::models::CellRange {
        start_col: 3,
        end_col: 4,
        start_row: 1,
        end_row: 1,
    });
    metrics
}

#[test]
fn full_width_row_promotes_uniform_fill_and_preserves_merged_cells() {
    let params = uniform_fill_promotion_params();
    let mut metrics = filled_row_metrics();
    let result = replace_single_row_with_metrics(&full_width_filled_row(2), &params, &mut metrics);
    assert_eq!(result, br#"<row r="1" ht="20.25" customHeight="1" s="1" customFormat="1"><c r="A1" s="2"><v>keep</v></c><c r="C1" s="1"/><c r="D1" s="1"/></row>"#);
    assert_eq!(metrics.deleted_cell_count, 16381);
    assert_eq!(metrics.visible_content_bounds.max_row, Some(1));
    assert_eq!(metrics.tail_anchor_max_row, Some(1));
    let second = replace_single_row_with_metrics(&result, &params, &mut filled_row_metrics());
    assert_eq!(second, result);
}

#[test]
fn full_width_fill_promotion_requires_the_same_explicit_fill_on_content_cells() {
    let params = uniform_fill_promotion_params();
    for content_style in [3, 4] {
        let result = replace_single_row_with_metrics(
            &full_width_filled_row(content_style),
            &params,
            &mut filled_row_metrics(),
        );
        assert!(!String::from_utf8(result).unwrap().contains("customFormat"));
    }
}

#[test]
fn full_width_fill_promotion_keeps_border_and_protection_guards() {
    let original = uniform_fill_promotion_params();
    for guard in ["visible border", "border override", "protection"] {
        let mut params = original.clone();
        let dominant = params.patterns.xfs_by_index.get_mut(&1).unwrap();
        match guard {
            "visible border" => {
                dominant.border_id = Some(1);
                dominant.has_visible_border = true;
            }
            "border override" => dominant.apply_border = true,
            "protection" => dominant.has_apply_protection = true,
            _ => unreachable!(),
        }
        let result = replace_single_row_with_metrics(
            &full_width_filled_row(2),
            &params,
            &mut filled_row_metrics(),
        );
        assert!(
            !String::from_utf8(result).unwrap().contains("customFormat"),
            "{guard}"
        );
    }
}

#[test]
fn preserves_value_and_inline_string_elements_with_attributes() {
    let params = params_with_styles(&[]);
    for row in [
        br#"<row r="1"><c r="A1" t="str"><v xml:space="preserve">Visible heading</v></c></row>"#.as_slice(),
        br#"<row r="1"><c r="A1" t="inlineStr"><is xml:space="preserve"><t>Visible heading</t></is></c></row>"#.as_slice(),
    ] {
        assert_eq!(replace_single_row(row, &params), row);
    }
}

#[test]
fn content_scan_accepts_xml_whitespace_and_rejects_longer_tag_names() {
    for marker in [b"<v\tfoo=\"bar\">text</v>".as_slice(), b"<is\nfoo=\"bar\"><t>text</t></is>", b"<f\rfoo=\"bar\">A1</f>"] {
        let mut cell = marker.to_vec();
        cell.extend_from_slice(b"</c>");
        assert!(super::scan_cell_content(&cell, 0).unwrap().1);
        assert!(crate::sheet::cells::has_content(&cell));
    }
    assert!(!crate::sheet::cells::has_content(b"<value>text</value><formula/><issue/>"));
}

#[test]
fn chart_format_anchor_survives_empty_row_representative_pruning() {
    let mut params = params_with_styles(&[(427, font_only_style())]);
    let anchors = std::sync::Arc::make_mut(&mut params.format_source_anchors);
    anchors
        .refs_for_sheet_mut(&params.zip_info_filename)
        .insert_cell(3, 7);
    let row = br#"<row r="7" ht="20" customHeight="1"><c r="C7" s="427"/><c r="D7" s="427"/></row>"#;
    let cleaned = String::from_utf8(replace_single_row(row, &params)).unwrap();
    assert!(cleaned.contains(r#"<c r="C7" s="427"/>"#));
    assert!(!cleaned.contains("D7"));
}

/// Automatic-height rows may mask an implicit default-font gap locally.
#[test]
fn automatic_row_preserves_masks_without_retaining_redundant_font_bloat() {
    let mut params = promotion_params();
    params.patterns.xfs_by_index.get_mut(&0).unwrap().font_id = Some(0);
    let mut metrics = promotion_columns(&params, false);
    // A:B and E:XFD inherit font 8. C:D are the only default-font columns,
    // and their explicit font-8 cells mask that larger implicit font.
    metrics.column_definitions = Default::default();
    for (min, max) in [(1, 2), (5, 16384)] {
        metrics.column_definitions.add(crate::models::ColumnDefinition {
            min, max, cell_xf: params.patterns.xfs_by_index.get(&2).cloned(), hidden: false,
        });
    }
    metrics.column_definitions.finalize();
    let source = br#"<row r="1" ht="12.75"><c r="A1" s="2"><v>1</v></c><c r="C1" s="2"/><c r="D1" s="2"/></row>"#;
    let cleaned = replace_single_row_with_metrics(source, &params, &mut metrics);
    let text = String::from_utf8(cleaned).unwrap();
    assert!(text.contains("<c r=\"C1\" s=\"2\"/>"));
    assert!(text.contains("<c r=\"D1\" s=\"2\"/>"));
    // With no column definitions, default-font gaps already exist. Retain a
    // font representative, rather than every blank carrying that font.
    let cleaned = replace_single_row_with_metrics(source, &params, &mut CleanSheetMetrics::default());
    assert!(cleaned.len() < source.len());
}

/// Destatis traffic, 3.8_(1), row 105: promoting a dense row font reduced
/// Excel's inherited 12.75-point height to 9 points and moved the footer.
#[test]
fn dense_row_promotion_requires_an_explicit_fixed_height() {
    let params = promotion_params();
    for missing in [vec![], vec![16384]] {
        let fixed = String::from_utf8(dense_row_with_missing_cells(&missing, false)).unwrap();
        for height in ["", " ht=\"9\"", " customHeight=\"1\"", " ht=\"9\" customHeight=\"0\""] {
            let source = fixed.replace(" ht=\"9\" customHeight=\"1\"", height);
            // The ordinary cell cleanup may still compact redundant cells.
            let cleaned = replace_single_row_with_metrics(
                source.as_bytes(), &params, &mut CleanSheetMetrics::default());
            let text = String::from_utf8(cleaned.clone()).unwrap();
            assert!(text.starts_with(&format!("<row r=\"1\"{height}")));
            assert!(!text.contains("customFormat"));
            let repeated = replace_single_row_with_metrics(
                &cleaned, &params, &mut CleanSheetMetrics::default());
            assert_eq!(repeated, cleaned);
        }
    }
}

/// An XF can explicitly restore the default font without applyFont. PAH's
/// Reaction Products row 5 needs one such cell above its Arial row font.
#[test]
fn automatic_row_keeps_one_default_font_override_without_apply_font() {
    let row_style = Xf::builder().font_id(Some(5)).build_xf();
    let default_mask = Xf::builder().font_id(Some(0)).border_id(Some(0))
        .apply_border(true).build_xf();
    let params = params_with_styles(&[(0, row_style), (1, default_mask)]);
    let source = br#"<row r="1" s="0" customFormat="1"><c r="A1" s="1"/><c r="B1" s="1"/></row>"#;
    let cleaned = replace_single_row(source, &params);
    assert_eq!(cleaned, br#"<row r="1" s="0" customFormat="1"><c r="A1" s="1"/></row>"#);
}

/// Carbon/timber sheets clear gray column fills with empty no-fill row headers.
#[test]
fn empty_no_fill_row_masks_inherited_column_fill() {
    let no_fill = Xf::builder().font_id(Some(0)).fill_id(Some(0))
        .apply_fill(true).build_xf();
    let gray = Xf::builder().fill_id(Some(2)).apply_fill(true)
        .has_visible_fill(true).has_fill_or_border(true).build_xf();
    let params = params_with_styles(&[(0, no_fill.clone()), (1, gray.clone())]);
    let mut metrics = CleanSheetMetrics::default();
    metrics.column_definitions.add(crate::models::ColumnDefinition {
        min: 10, max: 12, cell_xf: Some(gray), hidden: false,
    });
    metrics.column_definitions.finalize();
    assert!(metrics.column_definitions.row_style_has_tail_visual_effect(&no_fill, b""));
    let source = br#"<row r="390" s="0" customFormat="1"/>"#;
    assert_eq!(replace_single_row_with_metrics(source, &params, &mut metrics), source);
    // An exact override can cover the entire gray interval. Stale declarations
    // must not protect unrelated empty rows when no column still displays gray.
    for column in 10..=12 {
        metrics.column_definitions.add(crate::models::ColumnDefinition {
            min: column, max: column, cell_xf: Some(no_fill.clone()), hidden: false,
        });
    }
    metrics.column_definitions.finalize();
    assert!(!metrics.column_definitions.row_style_has_tail_visual_effect(&no_fill, b""));
}

/// Visible font representatives cannot mask a larger hidden-column font.
#[test]
fn automatic_row_keeps_each_mask_of_an_unrepresented_hidden_column_font() {
    let params = promotion_params();
    for (style, source) in [
        (2, br#"<row r="1"><c r="A1" s="2"><v>1</v></c><c r="B1" s="2"/><c r="C1" s="2"/></row>"#.as_slice()),
        (0, br#"<row r="1"><c r="A1"><v>1</v></c><c r="B1"/><c r="C1"/></row>"#.as_slice()),
    ] {
        let mut metrics = CleanSheetMetrics::default();
        let larger = Xf::builder().font_id(Some(13)).apply_font(true).build_xf();
        let ordinary = params.patterns.xfs_by_index[&style].clone();
        for (min, max, inherited, hidden) in [
            (1, 1, ordinary.clone(), false),
            (2, 3, larger, true),
            (4, 16384, ordinary, false),
        ] {
            metrics.column_definitions.add(crate::models::ColumnDefinition {
                min, max, cell_xf: Some(inherited), hidden,
            });
        }
        metrics.column_definitions.finalize();
        let cleaned = replace_single_row_with_metrics(source, &params, &mut metrics);
        assert_eq!(cleaned, source);
    }
}

#[test]
fn row_font_promotion_accepts_standard_attributes_in_any_order() {
    let params = promotion_params();
    for first_cell in [
        r#"<c r="A1" s="2" t="n"><v>7</v></c>"#,
        r#"<c t='n' s='2' r='A1'><v>7</v></c>"#,
        "<c\n s = '2'\t r = 'A1'\r\n t = 'n'><v>7</v></c>",
    ] {
        let input = format!(
            "<row r=\"1\" ht=\"9\" customHeight=\"1\">{first_cell}\
             <c r=\"B1\" s=\"2\"/><c r=\"C1\" s=\"2\"/><c r=\"D1\" s=\"2\"/></row>"
        );
        let expected = format!(
            "<row r=\"1\" ht=\"9\" customHeight=\"1\" s=\"1\" customFormat=\"1\">\
             {first_cell}<c r=\"B1\" s=\"2\"/><c r=\"C1\" s=\"2\"/><c r=\"D1\" s=\"2\"/></row>"
        );
        let mut metrics = promotion_columns(&params, true);
        let cleaned = replace_single_row_with_metrics(input.as_bytes(), &params, &mut metrics);
        assert_eq!(cleaned, expected.as_bytes());
        assert_eq!(metrics.deleted_cell_count, 0);
    }
}

#[test]
fn row_font_promotion_leaves_nonstandard_cell_metadata_on_the_normal_path() {
    let params = promotion_params();
    for extra_attribute in [
        r#"cm="3""#,
        r#"vm="4""#,
        r#"custom="preserve""#,
        r#"xmlns:q="urn:test" q:flag="preserve""#,
    ] {
        let first_cell = format!(
            "<c r=\"A1\" s=\"2\" {extra_attribute}><f>1+6</f><v>7</v></c>"
        );
        let input = format!(
            "<row r=\"1\" ht=\"9\" customHeight=\"1\">{first_cell}\
             <c r=\"B1\" s=\"2\"/><c r=\"C1\" s=\"2\"/><c r=\"D1\" s=\"2\"/></row>"
        );
        let mut metrics = promotion_columns(&params, true);
        let cleaned = replace_single_row_with_metrics(input.as_bytes(), &params, &mut metrics);
        let cleaned = String::from_utf8(cleaned).unwrap();
        assert!(cleaned.starts_with(r#"<row r="1" ht="9" customHeight="1">"#));
        assert!(cleaned.contains(first_cell.as_str()));
        assert!(!cleaned.contains("customFormat"));
    }
}

#[test]
fn row_font_promotion_preserves_fallback_for_malformed_cells_and_unknown_styles() {
    let params = promotion_params();
    for first_cell in [
        r#"<c r="A1" s=2><v>7</v></c>"#,
        r#"<c r="A1" s="2" broken><v>7</v></c>"#,
        r#"<c r="A0A1" s="2"><v>7</v></c>"#,
        r#"<c s="2"><v>7</v></c>"#,
        r#"<c r="A1" s="999"><v>7</v></c>"#,
    ] {
        let input = format!(
            "<row r=\"1\" ht=\"9\" customHeight=\"1\">{first_cell}\
             <c r=\"B1\" s=\"2\"/><c r=\"C1\" s=\"2\"/><c r=\"D1\" s=\"2\"/></row>"
        );
        let mut metrics = promotion_columns(&params, true);
        let cleaned = replace_single_row_with_metrics(input.as_bytes(), &params, &mut metrics);
        let cleaned = String::from_utf8(cleaned).unwrap();
        assert!(cleaned.contains(first_cell));
        assert!(!cleaned.contains("customFormat"));
    }
}

fn sparse_promotion_style_for_test(
    content: &[u8],
    params: &CleanSheetParameters,
    metrics: &CleanSheetMetrics,
) -> Option<u32> {
    let row = crate::sheet::row_view::RowView::parse(
        br#" r="1" ht="9" customHeight="1""#,
        params,
    )
    .unwrap();
    super::choose_promoted_row_style(&row, content, params, metrics)
        .map(|promotion| promotion.style_id)
}

#[test]
fn row_font_promotion_does_not_substitute_a_promotable_minority_style() {
    let mut params = promotion_params();
    params.patterns.xfs_by_index.insert(4, params.patterns.xfs_by_index[&1].clone());
    let metrics = promotion_columns(&params, true);
    // Style 3 changes the default font; eligible style 4 loses the count 3:2.
    let content = br#"<c r="A1" s="3"/><c r="B1" s="3"/><c r="C1" s="3"/><c r="D1" s="4"/><c r="E1" s="4"/>"#;
    assert_eq!(sparse_promotion_style_for_test(content, &params, &metrics), None);
    // Removing the competing majority changes the answer: the fixture contains
    // a real promotable alternative, rather than a row that fails every guard.
    let eligible = br#"<c r="A1" s="4"/><c r="B1" s="4"/><c r="C1" s="4"/><c r="D1" s="4"/><c r="E1" s="4"/>"#;
    assert_eq!(sparse_promotion_style_for_test(eligible, &params, &metrics), Some(1));
}

#[test]
fn row_font_promotion_ties_keep_the_lower_style_id_even_when_unsuitable() {
    let mut params = promotion_params();
    params.patterns.xfs_by_index.insert(4, params.patterns.xfs_by_index[&1].clone());
    let metrics = promotion_columns(&params, true);
    // The lower ID wins, irrespective of encounter order or target suitability.
    for content in [
        br#"<c r="A1" s="4"/><c r="B1" s="3"/><c r="C1" s="4"/><c r="D1" s="3"/>"#.as_slice(),
        br#"<c r="A1" s="3"/><c r="B1" s="4"/><c r="C1" s="3"/><c r="D1" s="4"/>"#.as_slice(),
    ] {
        assert_eq!(sparse_promotion_style_for_test(content, &params, &metrics), None);
    }
    let eligible = br#"<c r="A1" s="3"/><c r="B1" s="1"/><c r="C1" s="3"/><c r="D1" s="1"/>"#;
    assert_eq!(sparse_promotion_style_for_test(eligible, &params, &metrics), Some(1));
}

#[test]
fn row_font_promotion_can_use_a_font_target_when_the_dominant_xf_does_not_apply_font() {
    let mut params = promotion_params();
    let dominant = params.patterns.xfs_by_index.get_mut(&2).unwrap();
    dominant.apply_font = false;
    assert_eq!(dominant.row_font_style_id, Some(1));
    let metrics = promotion_columns(&params, true);
    let content = br#"<c r="A1" s="2"><v>7</v></c><c r="B1" s="2"/><c r="C1" s="2"/><c r="D1" s="2"/>"#;
    assert_eq!(
        sparse_promotion_style_for_test(content, &params, &metrics),
        Some(1)
    );
}

#[test]
fn one_style_representative_is_selected_again_in_each_row() {
    let params = params_with_styles(&[(0, font_only_style()), (7, font_only_style())]);
    let source = br#"<row r="1" spans="1:3"><c r="A1" s="7"/><c r="B1" s="7"/><c r="C1" s="7"/></row><row r="2" spans="1:3"><c r="A2" s="7"/><c r="B2" s="7"/><c r="C2" s="7"/></row>"#;
    let expected = br#"<row r="1" spans="1:1"><c r="A1" s="7"/></row><row r="2" spans="1:1"><c r="A2" s="7"/></row>"#;
    let mut metrics = CleanSheetMetrics::default();

    let cleaned =
        clean_sheet_rows_and_cells_in_cell_range(source, &params, &mut metrics).unwrap();

    assert_eq!(cleaned, expected);
    assert_eq!(metrics.deleted_cell_count, 4);
    assert_eq!(metrics.kept_cell_states.len(), 2);
    assert_eq!(metrics.kept_cell_states[0].row, 1);
    assert_eq!(metrics.kept_cell_states[1].row, 2);
}

#[test]
fn first_style_stays_represented_after_two_other_styles() {
    let params = params_with_styles(&[
        (0, font_only_style()),
        (7, font_only_style()),
        (9, font_only_style()),
        (11, font_only_style()),
    ]);
    let source = br#"<row r="3" spans="1:6"><c r="A3" s="7"/><c r="B3" s="9"/><c r="C3" s="11"/><c r="D3" s="7"/><c r="E3" s="9"/><c r="F3" s="11"/></row>"#;
    let expected = br#"<row r="3" spans="1:3"><c r="A3" s="7"/><c r="B3" s="9"/><c r="C3" s="11"/></row>"#;
    let mut metrics = CleanSheetMetrics::default();

    let cleaned = replace_single_row_with_metrics(source, &params, &mut metrics);

    assert_eq!(cleaned, expected);
    assert_eq!(metrics.deleted_cell_count, 3);
    assert_eq!(metrics.kept_cell_states.len(), 3);
}

#[test]
fn explicit_zero_style_and_styleless_cells_keep_separate_representatives() {
    let params = params_with_styles(&[(0, font_only_style()), (7, font_only_style())]);
    let source = br#"<row r="3" spans="1:9"><c r="A3" s="0"/><c r="B3"/><c r="C3" s="65000"/><c r="D3" s="65000"/><c r="E3" s="0"/><c r="F3"/><c r="G3" s="7"/><c r="H3" s="7"/><c r="I3" s="65000"/></row>"#;
    let expected = br#"<row r="3" spans="1:7"><c r="A3" s="0"/><c r="B3"/><c r="C3" s="65000"/><c r="D3" s="65000"/><c r="G3" s="7"/></row>"#;
    let mut metrics = CleanSheetMetrics::default();
    metrics.merge_cell_ranges.push(crate::models::CellRange {
        start_col: 3,
        end_col: 4,
        start_row: 3,
        end_row: 3,
    });

    let cleaned = replace_single_row_with_metrics(source, &params, &mut metrics);

    assert_eq!(cleaned, expected);
    assert_eq!(metrics.deleted_cell_count, 4);
    assert_eq!(metrics.kept_cell_states.len(), 5);
    assert_eq!(metrics.tail_anchor_max_row, Some(3));
}

#[test]
fn multi_style_fixed_height_pruning_keeps_previous_row_metrics() {
    let params = params_with_styles(&[
        (0, font_only_style()),
        (7, font_only_style()),
        (9, font_only_style()),
    ]);
    let previous = br#"<row r="1"><c r="A1"><v>42</v></c></row>"#;
    let source = br#"<row r="2" ht="12.75" customHeight="1"><c r="A2" s="7"/><c r="B2" s="9"/><c r="C2" s="7"/><c r="D2" s="9"/></row>"#;
    let expected = br#"<row r="2" ht="12.75" customHeight="1"/>"#;
    let mut metrics = CleanSheetMetrics::default();
    assert_eq!(
        replace_single_row_with_metrics(previous, &params, &mut metrics),
        previous
    );

    let cleaned = replace_single_row_with_metrics(source, &params, &mut metrics);

    assert_eq!(cleaned, expected);
    assert_eq!(metrics.deleted_cell_count, 4);
    assert_eq!(metrics.kept_cell_states.len(), 1);
    assert_eq!(metrics.kept_cell_states[0].row, 1);
    assert_eq!(metrics.kept_cell_states[0].col, 1);
    assert_eq!(metrics.tail_anchor_max_row, Some(1));
}

// These expectations concern the chosen row style, not the counter layout.
fn performance_count_promotion(styles: &[u32], blocked: Option<u32>) -> Option<u32> {
    let mut definitions = Vec::new();
    for id in [0, 3, 7, 11, 19, 23] {
        definitions.push((
            id,
            Xf::builder()
                .font_id(Some(0))
                .non_font_style_id(Some(1))
                .fill_id(Some(0))
                .border_id(Some(0))
                .apply_font(id != 0 && blocked != Some(id))
                .has_no_empty_cell_visible_style(true)
                .build_xf(),
        ));
    }
    let params = params_with_styles(&definitions);
    let metrics = CleanSheetMetrics::default();
    let row = super::RowView::parse(br#" r="1" ht="12" customHeight="1""#, &params)
        .unwrap();
    let mut content = String::new();
    for (index, style_id) in styles.iter().enumerate() {
        let column = char::from(b'A' + u8::try_from(index).unwrap());
        content.push_str(&format!("<c r=\"{column}1\" s=\"{style_id}\"/>"));
    }
    super::choose_promoted_row_style(&row, content.as_bytes(), &params, &metrics)
        .map(|promotion| promotion.style_id)
}

#[test]
fn performance_counts_four_styles_choose_lowest_id_on_ties() {
    for styles in [
        [3, 19, 11, 7, 3, 19, 11, 7],
        [19, 11, 7, 3, 19, 11, 7, 3],
    ] {
        assert_eq!(performance_count_promotion(&styles, None), Some(3));
    }
}

#[test]
fn performance_counts_fifth_style_can_win_a_tie() {
    assert_eq!(
        performance_count_promotion(&[19, 11, 7, 23, 3, 23, 19, 11, 7, 3], None),
        Some(3)
    );
}

#[test]
fn performance_counts_preserve_earlier_occurrences_after_fifth_style() {
    assert_eq!(
        performance_count_promotion(&[11, 11, 11, 11, 19, 7, 23, 3, 19, 19], None),
        Some(11)
    );
}

#[test]
fn performance_counts_do_not_ignore_an_ineligible_dominant_style() {
    assert_eq!(
        performance_count_promotion(&[7, 7, 7, 7, 3, 3, 11, 19, 23], Some(7)),
        None
    );
}

#[test]
fn performance_counts_style_zero_remains_a_real_counted_candidate() {
    assert_eq!(
        performance_count_promotion(&[11, 11, 0, 0, 19, 7, 23], None),
        None
    );
}

/// Enron 005d034f: an exterior protection style also supplied Arial row height.
#[test]
fn exterior_protection_style_can_still_supply_a_required_font_sentinel() {
    let mut protected_font = apply_font_only_style(13);
    protected_font.has_no_empty_cell_visible_style = false;
    protected_font.has_apply_protection = true;
    let params = params_with_styles(&[
        (0, font_only_style()),
        (1, apply_font_only_style(0)),
        (35, protected_font),
    ]);
    for protected in [false, true] {
        let mut metrics = CleanSheetMetrics::default();
        metrics.sheet_protection_enabled = protected;
        metrics.visible_data_range_bounds.include_cell(1, 1);
        metrics.visible_data_range_bounds.include_cell(18, 150);
        let input = br#"<row r="103" ht="24"><c r="A103" s="1"><v>7</v></c><c r="S103" s="35"/><c r="T103" s="35"/></row>"#;
        let output = replace_single_row_with_metrics(input, &params, &mut metrics);
        let expected = br#"<row r="103" ht="24"><c r="A103" s="1"><v>7</v></c><c r="S103" s="35"/></row>"#;
        assert_eq!(output, expected);
        assert_eq!(metrics.deleted_cell_count, 1);
    }
}

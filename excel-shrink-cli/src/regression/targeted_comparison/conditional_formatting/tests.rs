use super::*;
use std::{
    fs::{self, File},
    io::Write,
    path::Path,
};

const NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";

#[test]
fn blank_tail_extent_proof_accepts_only_nonempty_strings_or_true_equality() -> Result<()> {
    for (formula, operator, expected) in [
        (r#"".""#, "equal", true),
        ("&quot;.&quot;", "equal", true),
        (r#""0""#, "equal", true),
        (r#""*""#, "equal", true),
        (r#""?""#, "equal", true),
        (r#"" ""#, "equal", true),
        (r#""~*""#, "equal", true),
        (r#""a""b""#, "equal", true),
        (r#""""#, "equal", false),
        ("0", "equal", false),
        ("TRUE", "equal", true),
        (" true ", "equal", true),
        ("FALSE", "equal", false),
        ("TRUE()", "equal", false),
        ("TRUE+A1", "equal", false),
        ("TRUE", "notEqual", false),
        (r#"".""#, "notEqual", false),
        (r#""."&amp;A1"#, "equal", false),
        ("NOW()", "equal", false),
    ] {
        let input = format!(
            r#"<worksheet><conditionalFormatting sqref="A1:XFD1048576"><cfRule type="cellIs" operator="{operator}" priority="1"><formula>{formula}</formula></cfRule></conditionalFormatting></worksheet>"#
        );
        let mut blocks = Vec::new();
        crate::regression::cf_inventory::scan::scan(input.as_bytes(), &mut blocks, 128, 16)?;
        let mut catalogue = xml::Catalogue {
            blocks,
            namespace_supported: vec![true],
            ..Default::default()
        };
        assert_eq!(
            blank_tail_inactive(&catalogue),
            expected,
            "{formula}, {operator}"
        );
        catalogue.namespace_supported[0] = false;
        assert!(!blank_tail_inactive(&catalogue));
        catalogue.namespace_supported[0] = true;
        catalogue.blocks[0].rules[0]
            .attributes
            .insert("future".into(), "1".into());
        assert!(!blank_tail_inactive(&catalogue));
    }
    Ok(())
}

#[test]
fn inactive_error_tail_keeps_finite_rules_real_changes_and_unknown_rules() -> Result<()> {
    let root = crate::regression::artifact_cache::unique_path(
        &std::env::temp_dir(),
        "cf-inactive-error-tail",
    )?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    let values = r#"<row r="1"><c r="A1"><v>1</v></c></row>"#;
    let layout = r#"<sheetViews><sheetView workbookViewId="0"/></sheetViews><sheetFormatPr defaultRowHeight="15"/>"#;
    let error = r#"<conditionalFormatting sqref="A1:B1048576"><cfRule type="expression" priority="1" stopIfTrue="1"><formula>#DIV/0!</formula></cfRule></conditionalFormatting>"#;
    let finite = r#"<conditionalFormatting sqref="C1:C10"><cfRule type="cellIs" operator="greaterThan" priority="2"><formula>4</formula></cfRule></conditionalFormatting>"#;
    let rules = format!("{error}{finite}");
    write_book(&a, values, &rules, "", layout, "")?;
    write_book(
        &b,
        &values.replace(">1</v>", ">9</v>"),
        &rules,
        "",
        layout,
        "",
    )?;
    let before = Snapshot::read(&a)?;
    let after = Snapshot::read(&b)?;
    assert!(before.sheets["Data"].bottom >= 10);
    assert!(before.sheets["Data"].bottom < 1_048_576);
    assert!(before.sheets["Data"].cf_blank_tail_excluded);
    let changes = before.content_changes(&after)?.0;
    let mut candidates = super::super::xml_changes::cell_candidates(&changes);
    assert!(candidates.iter().any(|candidate| candidate.cell == "A1"));
    let decisions = select(&before, &after, &changes, &mut candidates)?;
    assert_eq!(
        decisions[0].reason,
        "constant-error-expression-never-applies"
    );
    assert!(candidates.iter().any(|candidate| candidate.cell == "A1"));

    // Both genuine activation and unrecognized error-containing expressions
    // retain the million-row extent. A changed rule catalogue also keeps captures.
    for replacement in ["1", "ISERROR(#DIV/0!)", "#DIV/0!+A1"] {
        let changed = rules.replace("#DIV/0!", replacement);
        write_book(&b, values, &changed, "", layout, "")?;
        let changed = Snapshot::read(&b)?;
        assert_eq!(changed.sheets["Data"].bottom, 1_048_576);
        let (decisions, _) = check(&a, &b)?;
        assert_eq!(decisions[0].outcome, "capture");
    }
    let unknown = rules.replace("stopIfTrue=\"1\"", "stopIfTrue=\"1\" unknown=\"1\"");
    write_book(&b, values, &unknown, "", layout, "")?;
    assert_eq!(Snapshot::read(&b)?.sheets["Data"].bottom, 1_048_576);
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn later_columns_do_not_expand_an_unchanged_conditional_area() -> Result<()> {
    let root = crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "cf-column-prefix")?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    let values = r#"<row r="2"><c r="E2"><v>7</v></c></row>"#;
    let rule = r#"<conditionalFormatting sqref="E2:K1048576"><cfRule type="containsErrors" priority="1"><formula>ISERROR(E2)</formula></cfRule></conditionalFormatting>"#;
    let original = r#"<cols><col min="1" max="62" width="12"/><col min="63" max="71" width="15"/></cols>"#;
    let changed = original.replace("width=\"15\"", "width=\"10\"");
    write_book(&a, values, rule, "", original, "")?;
    write_book(&b, values, rule, "", &changed, "")?;
    assert_eq!(check(&a, &b)?.0[0].outcome, "excluded");
    for layout in [
        changed.replace("width=\"12\"", "width=\"13\""),
        changed.replace("min=\"1\" max=\"62\"", "min=\"1\" max=\"62\" hidden=\"1\""),
        changed.replace("min=\"63\"", "unknown=\"1\" min=\"63\""),
        format!("{changed}<sheetFormatPr defaultRowHeight=\"20\"/>"),
    ] {
        write_book(&b, values, rule, "", &layout, "")?;
        assert_eq!(check(&a, &b)?.0[0].outcome, "capture");
    }
    write_book(&b, &values.replace(">7<", ">8<"), rule, "", &changed, "")?;
    let (decisions, candidates) = check(&a, &b)?;
    assert_eq!(decisions[0].outcome, "partial");
    assert!(!candidates.is_empty());
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn value_reference_rules_ignore_unused_fonts_but_keep_changed_inputs_and_rendering() -> Result<()> {
    let root = crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "cf-component-links")?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    let values = r#"<row r="1"><c r="A1"><v>7</v></c></row>"#;
    let rule = r#"<conditionalFormatting sqref="A1:A1048576"><cfRule type="containsBlanks" dxfId="0" priority="1"><formula>LEN(TRIM(A1))=0</formula></cfRule></conditionalFormatting>"#;
    let before = concat!(
        r#"<fonts><font><sz val="11"/></font><font><sz val="12"/></font></fonts>"#,
        r#"<cellXfs><xf fontId="0"/><xf fontId="1"/></cellXfs>"#,
        r#"<dxfs><dxf><fill><patternFill patternType="solid"/></fill></dxf></dxfs>"#,
    );
    let after = before
        .replace(r#"<font><sz val="12"/></font>"#, "")
        .replace(r#"<xf fontId="1"/>"#, "");
    write_book(&a, values, rule, "", "", before)?;
    write_book(&b, values, rule, "", "", &after)?;
    assert_eq!(check(&a, &b)?.0[0].outcome, "excluded");
    write_book(&b, &values.replace(">7<", ">8<"), rule, "", "", &after)?;
    let (decisions, candidates) = check(&a, &b)?;
    assert_ne!(decisions[0].outcome, "excluded");
    assert!(!candidates.is_empty());
    for changed in [after.replace("11", "20"), after.replace("solid", "none")] {
        write_book(&b, values, rule, "", "", &changed)?;
        assert_eq!(check(&a, &b)?.0[0].outcome, "capture");
    }
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn constant_rules_ignore_unapplied_templates_but_keep_changed_inputs_and_formats() -> Result<()> {
    let root = crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "cf-style-template")?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    let values = r#"<row r="1"><c r="A1" t="inlineStr"><is><t>Yes</t></is></c></row>"#;
    let rule = r#"<conditionalFormatting sqref="A1:B20"><cfRule type="cellIs" operator="equal" dxfId="0" priority="1"><formula>"Yes"</formula></cfRule></conditionalFormatting>"#;
    let left_style = concat!(
        r#"<cellStyleXfs count="2"><xf fontId="0"/><xf fontId="1"/></cellStyleXfs>"#,
        r#"<cellXfs count="2"><xf xfId="0"/><xf xfId="1"/></cellXfs>"#,
        r#"<cellStyles count="2"><cellStyle name="Normal" xfId="0"/><cellStyle name="Percent" xfId="1"/></cellStyles>"#,
        r#"<dxfs count="1"><dxf><font><b/></font></dxf></dxfs>"#,
    );
    let right_style = concat!(
        r#"<cellStyleXfs count="1"><xf fontId="0"/></cellStyleXfs>"#,
        r#"<cellXfs count="1"><xf xfId="0"/></cellXfs>"#,
        r#"<cellStyles count="1"><cellStyle name="Normal" xfId="0"/></cellStyles>"#,
        r#"<dxfs count="1"><dxf><font><b/></font></dxf></dxfs>"#,
    );
    write_book(&a, values, rule, "", "", left_style)?;
    write_book(&b, values, rule, "", "", right_style)?;
    assert_eq!(check(&a, &b)?.0[0].outcome, "excluded");
    write_book(&b, &values.replace("Yes", "No"), rule, "", "", right_style)?;
    let (_, candidates) = check(&a, &b)?;
    assert!(candidates.iter().any(|candidate| application_areas(&candidate.cell)
        .is_some_and(|areas| areas.iter().any(|area| area.contains(1, 1)))));
    write_book(&b, values, rule, "", "", &right_style.replace("<b/>", "<i/>"))?;
    assert_eq!(check(&a, &b)?.0[0].outcome, "capture");
    write_book(&b, values, rule, "", "", &right_style.replace("fontId=\"0\"", "fontId=\"2\""))?;
    assert_eq!(check(&a, &b)?.0[0].outcome, "capture");

    // Whole-area rules also use the formats of their actual inputs.
    let aggregate = r#"<conditionalFormatting sqref="A1:B20"><cfRule type="duplicateValues" priority="1"/></conditionalFormatting>"#;
    write_book(&a, values, aggregate, "", "", left_style)?;
    write_book(&b, values, aggregate, "", "", right_style)?;
    assert_eq!(check(&a, &b)?.0[0].outcome, "excluded");
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn aggregate_rules_keep_changed_applied_formats_and_inherited_row_formats() -> Result<()> {
    let root = crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "cf-aggregate-formats")?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    let values = r#"<row r="1"><c r="A1" s="1"><v>7</v></c></row>"#;
    let rule = r#"<conditionalFormatting sqref="A1:A1048576"><cfRule type="duplicateValues" dxfId="0" priority="1"/></conditionalFormatting>"#;
    let styles = concat!(
        r#"<fonts><font><sz val="11"/></font><font><sz val="12"/></font></fonts>"#,
        r#"<cellXfs><xf fontId="0"/><xf fontId="1" numFmtId="1"/></cellXfs>"#,
        r#"<dxfs><dxf><font><b/></font></dxf></dxfs>"#,
    );
    write_book(&a, values, rule, "", "", styles)?;
    for changed in [
        styles.replace("12", "20"),
        styles.replace("numFmtId=\"1\"", "numFmtId=\"2\""),
        styles.replace("11", "20"),
        styles.replace("<b/>", "<i/>"),
    ] {
        write_book(&b, values, rule, "", "", &changed)?;
        assert_eq!(check(&a, &b)?.0[0].outcome, "capture");
    }
    for changed in [
        values.replace(">7<", ">8<"),
        values.replace("<v>7</v>", "<f>RAND()</f><v>7</v>"),
        values.replace("<row r=\"1\">", "<row r=\"1\" s=\"1\" customFormat=\"1\">"),
    ] {
        write_book(&b, &changed, rule, "", "", styles)?;
        assert_eq!(check(&a, &b)?.0[0].outcome, "capture");
    }
    let blank_row = format!("{values}<row r=\"2\" s=\"1\" customFormat=\"1\"/>");
    write_book(&b, &blank_row, rule, "", "", styles)?;
    let (decisions, candidates) = check(&a, &b)?;
    assert_eq!(decisions[0].outcome, "partial");
    assert_eq!(candidates, [Candidate { sheet: "Data".into(), cell: "A2:A2".into() }].into());
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn removing_untyped_blank_styles_does_not_change_duplicate_rule_inputs() -> Result<()> {
    let root =
        crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "cf-blank-style")?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    let rule = "<conditionalFormatting sqref=\"B1:B1048576\"><cfRule type=\"duplicateValues\" priority=\"1\"/></conditionalFormatting>";
    let before =
        "<row r=\"1\"><c r=\"B1\"><v>7</v></c></row><row r=\"3\"><c r=\"B3\" s=\"1\"/></row>";
    let after = "<row r=\"1\"><c r=\"B1\"><v>7</v></c></row><row r=\"3\"/>";
    write_book(&a, before, rule, "", "", "")?;
    write_book(&b, after, rule, "", "", "")?;
    let (decisions, candidates) = check(&a, &b)?;
    assert_eq!(decisions[0].changed_inputs, 0);
    assert!(candidates.is_empty());

    let descent = before.replace("<row r=\"3\">", "<row r=\"3\" x14ac:dyDescent=\"0.25\">");
    write_book(&a, &descent, rule, "", "", "")?;
    let (decisions, candidates) = check(&a, &b)?;
    assert_eq!(decisions[0].changed_inputs, 0);
    assert_eq!(decisions[0].layout_rows, 1);
    assert!(candidates.iter().all(|candidate| candidate.cell == "B3:B3"));

    // PFAS acquires descent metadata during Excel's save. The specification also
    // gives dyDescent a custom-height side effect, even with customHeight=false.
    // Equal CF inputs cannot suppress the affected row's layout comparison.
    for descent in ["0.25", "0.3", "1.5"] {
        let layout = before.replace(
            "<row r=\"3\">",
            &format!("<row r=\"3\" customHeight=\"false\" x14ac:dyDescent=\"{descent}\">"),
        );
        write_book(&a, &layout, rule, "", "", "")?;
        let (decisions, candidates) = check(&a, &b)?;
        assert_eq!(decisions[0].changed_inputs, 0);
        assert_eq!(decisions[0].layout_rows, 1);
        assert!(!candidates.is_empty());
        assert!(candidates.iter().all(|candidate| candidate.cell == "B3:B3"));
    }

    // Explicit types, strings and real deleted values remain uncertain inputs.
    let short_rule = rule.replace("1048576", "10");
    for cell in [
        "<c r=\"B3\" t=\"s\"/>",
        "<c r=\"B3\"><v>7</v></c>",
        "<c r=\"B3\" t=\"inlineStr\"><is><t> </t></is></c>",
    ] {
        let before =
            format!("<row r=\"1\"><c r=\"B1\"><v>7</v></c></row><row r=\"3\">{cell}</row>");
        write_book(&a, &before, &short_rule, "", "", "")?;
        write_book(&b, after, &short_rule, "", "", "")?;
        let (decisions, candidates) = check(&a, &b)?;
        assert_eq!(decisions[0].changed_inputs, 1);
        assert!(!candidates.is_empty());
    }
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn equal_native_height_removes_only_the_height_metadata_capture() -> Result<()> {
    use super::super::heights::{HeightCheck, HeightRun};
    let root = crate::regression::artifact_cache::unique_path(
        &std::env::temp_dir(),
        "cf-native-equal-height",
    )?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    let rule = r#"<conditionalFormatting sqref="B1:B1048576"><cfRule type="cellIs" operator="equal" priority="1"><formula>"match"</formula></cfRule></conditionalFormatting>"#;
    let before = r#"<row r="3" ht="15" customHeight="1"><c r="B3"><v>7</v></c></row>"#;
    let after = r#"<row r="3"><c r="B3"><v>7</v></c></row>"#;
    write_book(&a, before, rule, "", "", "")?;
    write_book(&b, after, rule, "", "", "")?;
    let before = Snapshot::read(&a)?;
    let mut after = Snapshot::read(&b)?;
    let (changes, _) = before.content_changes(&after)?;
    let mut candidates = BTreeSet::new();
    let decisions = select(&before, &after, &changes, &mut candidates)?;
    assert_eq!(decisions[0].layout_rows, 1);
    assert!(!candidates.is_empty());

    let mut check = HeightCheck {
        left: "OR".into(),
        right: "SDR".into(),
        sheet: "Data".into(),
        checked_spans: vec![(3, 3)],
        unchanged_fixed_rows: 0,
        differences: Vec::new(),
        complete: false,
        height_only_row_metadata_exclusions: Vec::new(),
    };
    let native = [HeightRun {
        start_row: 3,
        end_row: 3,
        height: 15.0,
    }];
    check.compare(&native, &native)?;
    check.normalize_equal_height_metadata(
        &before.sheets["Data"],
        after.sheets.get_mut("Data").unwrap(),
    );
    candidates.clear();
    let decisions = select(&before, &after, &changes, &mut candidates)?;
    assert_eq!(decisions[0].outcome, "excluded");
    assert_eq!(decisions[0].layout_rows, 0);
    assert_eq!(check.height_only_row_metadata_exclusions, vec![3]);
    assert!(candidates.is_empty());
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn unused_number_format_table_removal_keeps_duplicate_rule_bounded() -> Result<()> {
    let root = crate::regression::artifact_cache::unique_path(
        &std::env::temp_dir(),
        "cf-unused-number-format-table",
    )?;
    fs::create_dir_all(&root)?;
    let before = root.join("before.xlsx");
    let after = root.join("after.xlsx");
    let cells = r#"<row r="1"><c r="A1"><v>7</v></c></row>"#;
    let rule = r#"<conditionalFormatting sqref="A1:A1048576"><cfRule type="duplicateValues" dxfId="0" priority="1"/></conditionalFormatting>"#;
    let styles = concat!(
        r#"<numFmts count="1"><numFmt numFmtId="164" formatCode="0.00"/></numFmts>"#,
        r#"<cellXfs><xf numFmtId="0"/><xf numFmtId="164"/></cellXfs>"#,
        r#"<dxfs><dxf><font><b/></font></dxf></dxfs>"#,
    );
    let cleaned = concat!(
        r#"<cellXfs><xf numFmtId="0"/></cellXfs>"#,
        r#"<dxfs><dxf><font><b/></font></dxf></dxfs>"#,
    );
    write_book(&before, cells, rule, "", "", styles)?;
    write_book(&after, cells, rule, "", "", cleaned)?;
    let (decisions, candidates) = check(&before, &after)?;
    assert_eq!(decisions[0].changed_inputs, 0);
    assert_ne!(decisions[0].outcome, "capture");
    assert!(candidates.is_empty());

    let changed_cells = cells.replace("<c r=\"A1\">", "<c r=\"A1\" s=\"1\">");
    write_book(&before, &changed_cells, rule, "", "", styles)?;
    assert_eq!(check(&before, &after)?.0[0].outcome, "capture");
    fs::remove_dir_all(root)?;
    Ok(())
}

/// liste-extrahaushalte-2023-stand-30-juni-2023-xlsx.xlsx, Abgang.
/// The old shared-context fallback extended capture to row 1,048,576.
#[test]
#[ignore = "Requires XML_DIAG_LEFT and XML_DIAG_RIGHT retained Extrahaushalte rebuilds"]
fn retained_extrahaushalte_unused_number_format_avoids_tail() -> Result<()> {
    let before = Snapshot::read(Path::new(&std::env::var("XML_DIAG_LEFT")?))?;
    let after = Snapshot::read(Path::new(&std::env::var("XML_DIAG_RIGHT")?))?;
    assert_eq!(before.cf_context, after.cf_context);
    let (changes, _) = before.content_changes(&after)?;
    let mut candidates = std::collections::BTreeSet::new();
    let decisions = select(&before, &after, &changes, &mut candidates)?;
    let abgang: Vec<_> = decisions.iter().filter(|decision| decision.sheet == "Abgang").collect();
    assert_eq!(abgang.len(), 15);
    assert!(abgang.iter().all(|decision| decision.outcome != "capture"));
    assert!(candidates.iter().all(|candidate| candidate.sheet != "Abgang"));
    Ok(())
}

/// Bushland Texas maize c793517044b8, "2018 W Maize Lys 5-m".
/// Equal explicit widths acquired customWidth flags during the resident saves.
#[test]
#[ignore = "Requires XML_DIAG_LEFT and XML_DIAG_RIGHT retained maize rebuilds"]
fn retained_maize_fixed_width_flags_avoid_conditional_tail() -> Result<()> {
    let before = Snapshot::read(Path::new(&std::env::var("XML_DIAG_LEFT")?))?;
    let after = Snapshot::read(Path::new(&std::env::var("XML_DIAG_RIGHT")?))?;
    let (changes, _) = before.content_changes(&after)?;
    let mut candidates = std::collections::BTreeSet::new();
    let decisions = select(&before, &after, &changes, &mut candidates)?;
    let maize: Vec<_> = decisions
        .iter()
        .filter(|decision| decision.sheet == "2018 W Maize Lys 5-m")
        .collect();
    assert_eq!(maize.len(), 2);
    assert!(maize.iter().all(|decision| decision.outcome == "excluded"));
    assert!(candidates.iter().all(|candidate| candidate.sheet != "2018 W Maize Lys 5-m"));
    Ok(())
}

/// Explain capture causes for one explicitly supplied retained pair without Excel.
#[test]
#[ignore = "Requires hash-bound XML_DIAG_LEFT/RIGHT and XML_DIAG_OUTPUT"]
fn retained_pair_capture_causes() -> Result<()> {
    let before_path = std::env::var("XML_DIAG_LEFT")?;
    let after_path = std::env::var("XML_DIAG_RIGHT")?;
    let paths = (Path::new(&before_path), Path::new(&after_path));
    let hashes = (
        crate::regression::artifact_cache::hash_file(paths.0)?,
        crate::regression::artifact_cache::hash_file(paths.1)?,
    );
    assert_eq!(hashes.0, std::env::var("XML_DIAG_LEFT_SHA256")?);
    assert_eq!(hashes.1, std::env::var("XML_DIAG_RIGHT_SHA256")?);
    let before = Snapshot::read(paths.0)?;
    let after = Snapshot::read(paths.1)?;
    let (changes, _) = before.content_changes(&after)?;
    let mut conditional_candidates = BTreeSet::new();
    let decisions = select(&before, &after, &changes, &mut conditional_candidates)?;
    let mut bounds = super::super::content_bounds::ContentBounds::default();
    bounds.include(&before);
    bounds.include(&after);
    let mut layout_candidates = BTreeSet::new();
    super::super::layout_candidates::select(
        &before,
        &after,
        &bounds,
        &mut layout_candidates,
    )?;
    let sheets: Vec<_> = before.sheets.iter().map(|(name, left)| {
        let right = &after.sheets[name];
        serde_json::json!({
            "sheet": name,
            "defaults_equal": left.defaults == right.defaults,
            "conditional_layout_equal": left.cf_layout == right.cf_layout,
            "object_dependencies_equal": left.object_dependencies == right.object_dependencies,
            "external_graphics": left.object_dependencies.external_graphics
                || right.object_dependencies.external_graphics,
        })
    }).collect();
    let result = serde_json::json!({
        "before_sha256": hashes.0,
        "after_sha256": hashes.1,
        "complete_context_equal": before.context == after.context,
        "layout_context_equal": before.layout_context == after.layout_context,
        "conditional_context_equal": before.cf_context == after.cf_context,
        "content_changes": changes.len(),
        "conditional_decisions": decisions,
        "conditional_candidates": conditional_candidates,
        "layout_candidates": layout_candidates,
        "sheets": sheets,
        "scope": "Saved-state XML planning diagnostics only; no native height checks, visual verdict or capture exclusion.",
    });
    assert_eq!(crate::regression::artifact_cache::hash_file(paths.0)?, hashes.0);
    assert_eq!(crate::regression::artifact_cache::hash_file(paths.1)?, hashes.1);
    let mut output = fs::OpenOptions::new().write(true).create_new(true)
        .open(std::env::var("XML_DIAG_OUTPUT")?)?;
    serde_json::to_writer_pretty(&mut output, &result)?;
    Ok(())
}

#[test]
fn closed_independent_and_mixed_rules_ignore_unused_formats_but_keep_dependencies() -> Result<()> {
    let root = crate::regression::artifact_cache::unique_path(
        &std::env::temp_dir(), "cf-closed-unused-formats",
    )?;
    fs::create_dir_all(&root)?;
    let before_path = root.join("before.xlsx");
    let after_path = root.join("after.xlsx");
    let values = r#"<row r="1"><c r="A1"><v>7</v></c></row>"#;
    let unused = concat!(
        r#"<numFmts count="1"><numFmt numFmtId="164" formatCode="0.00"/></numFmts>"#,
        r#"<cellXfs><xf numFmtId="0"/><xf numFmtId="164"/></cellXfs>"#,
        r#"<dxfs><dxf><font><b/></font></dxf></dxfs>"#,
    );
    let cleaned = concat!(
        r#"<cellXfs><xf numFmtId="0"/></cellXfs>"#,
        r#"<dxfs><dxf><font><b/></font></dxf></dxfs>"#,
    );
    for (formula, additional_rule) in [
        ("MOD(ROW(),2)=0", ""),
        ("isblank", ""),
        ("&quot;isblank&quot;", ""),
        ("&quot;isblank&quot;", concat!(
            r#"<cfRule type="colorScale" priority="2"><colorScale>"#,
            r#"<cfvo type="min"/><cfvo type="max"/>"#,
            r#"<color rgb="FFFF0000"/><color rgb="FF00FF00"/>"#,
            r#"</colorScale></cfRule>"#,
        )),
    ] {
        let rule = format!(
            r#"<conditionalFormatting sqref="A1:A1048576"><cfRule type="expression" dxfId="0" priority="1"><formula>{formula}</formula></cfRule>{additional_rule}</conditionalFormatting>"#,
        );
        write_book(&before_path, values, &rule, "", "", unused)?;
        write_book(&after_path, values, &rule, "", "", cleaned)?;
        let before = Snapshot::read(&before_path)?;
        let after = Snapshot::read(&after_path)?;
        assert_ne!(before.context, after.context);
        assert_eq!(before.cf_context, after.cf_context);
        let (decisions, candidates) = check(&before_path, &after_path)?;
        assert!(decisions.iter().all(|decision| decision.outcome == "excluded"), "{formula}");
        assert!(candidates.is_empty());

        // A changed dxf remains an actual rendering dependency for every rule.
        let changed_dxf = cleaned.replace("<b/>", "<i/>");
        write_book(&after_path, values, &rule, "", "", &changed_dxf)?;
        assert!(check(&before_path, &after_path)?.0.iter()
            .all(|decision| decision.outcome == "capture"));

        // Input-independent CF can stay equal while ordinary cell values differ.
        // Such cell changes must still enter the independent capture path.
        write_book(&after_path, &values.replace("<v>7", "<v>8"), &rule, "", "", cleaned)?;
        let after = Snapshot::read(&after_path)?;
        let (changes, _) = before.content_changes(&after)?;
        assert!(super::super::xml_changes::cell_candidates(&changes).iter()
            .any(|candidate| candidate.sheet == "Data" && candidate.cell == "A1"));
        if !additional_rule.is_empty() {
            assert!(check(&before_path, &after_path)?.0.iter()
                .any(|decision| decision.outcome == "capture"));
        }
    }
    let unknown = r#"<conditionalFormatting sqref="A1:A1048576"><cfRule type="expression" dxfId="0" priority="1"><formula>CELL(&quot;format&quot;,A1)=&quot;F2&quot;</formula></cfRule></conditionalFormatting>"#;
    write_book(&before_path, values, unknown, "", "", unused)?;
    write_book(&after_path, values, unknown, "", "", cleaned)?;
    assert!(check(&before_path, &after_path)?.0.iter()
        .all(|decision| decision.outcome == "capture"));
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn x14_expression_adapter_requires_known_namespaces_and_static_format_content() -> Result<()> {
    let root =
        crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "cf-x14-expression")?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    let rule = concat!(
        "<extLst><ext xmlns:x14=\"http://schemas.microsoft.com/office/spreadsheetml/2009/9/main\">",
        "<x14:conditionalFormattings><x14:conditionalFormatting xmlns:xm=\"http://schemas.microsoft.com/office/excel/2006/main\">",
        "<x14:cfRule type=\"expression\" priority=\"1\" id=\"stable-id\"><xm:f>A1=1</xm:f>",
        "<x14:dxf><fill><patternFill patternType=\"solid\"><fgColor rgb=\"FFFF0000\"/></patternFill></fill></x14:dxf>",
        "</x14:cfRule><xm:sqref>B2:D5</xm:sqref></x14:conditionalFormatting></x14:conditionalFormattings></ext></extLst>"
    );
    let values =
        "<row r=\"1\"><c r=\"A1\"><v>1</v></c></row><row r=\"5\"><c r=\"D5\"><v>1</v></c></row>";
    write_book(&a, values, rule, "", "", "")?;
    fs::copy(&a, &b)?;
    assert_eq!(check(&a, &b)?.0[0].outcome, "excluded");
    write_book(&b, &values.replacen("<v>1", "<v>2", 1), rule, "", "", "")?;
    assert!(check(&a, &b)?.1.iter().any(|c| c.cell == "B2:B2"));
    for unknown in [
        rule.replace("2009/9/main", "unknown"),
        rule.replace("excel/2006/main", "excel/unknown"),
        rule.replace("<fill>", "<fill><x14:unknown/>"),
        rule.replace("<fill>", "<fill unexpected=\"1\">"),
        rule.replace("<xm:f>", "<xm:f unexpected=\"1\">"),
        rule.replace("type=\"expression\"", "type=\"dataBar\""),
    ] {
        write_book(&a, values, &unknown, "", "", "")?;
        fs::copy(&a, &b)?;
        assert_eq!(check(&a, &b)?.0[0].outcome, "capture");
    }
    write_book(&a, values, rule, "", "", "")?;
    write_book(
        &b,
        values,
        &rule.replace("FFFF0000", "FF0000FF"),
        "",
        "",
        "",
    )?;
    assert!(check(&a, &b)?.0.iter().all(|d| d.outcome == "capture"));
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn cross_sheet_changes_and_uncertain_formulas_select_the_target_sheet() -> Result<()> {
    let root =
        crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "cf-cross-sheet")?;
    fs::create_dir_all(&root)?;
    let target = root.join("target.xlsx");
    let source = root.join("source.xlsx");
    for (formula, expected) in [
        ("other!A1=1", "B2:B2"),
        ("'O''Brien data'!$A$1=1", "B2:D5"),
        ("SUM(Other!$A$1:$A$2)&gt;0", "B2:D5"),
    ] {
        let block = format!("<conditionalFormatting sqref=\"B2:D5\"><cfRule type=\"expression\" priority=\"1\"><formula>{formula}</formula></cfRule></conditionalFormatting>");
        write_book(
            &target,
            "<row r=\"5\"><c r=\"D5\"><v>1</v></c></row>",
            &block,
            "",
            "",
            "",
        )?;
        let values = "<row r=\"1\"><c r=\"A1\"><v>1</v></c></row>";
        write_book(&source, values, "", "", "", "")?;
        let mut a = Snapshot::read(&target)?;
        let name = if formula.contains("Brien") {
            "O'Brien data"
        } else {
            "Other"
        };
        let source_sheet = Snapshot::read(&source)?.sheets.remove("Data").unwrap();
        a.sheets.insert(name.into(), source_sheet);
        let mut b = a.clone();
        let mut selected = BTreeSet::new();
        assert_eq!(
            select(&a, &b, &a.changes(&b)?, &mut selected)?[0].outcome,
            "excluded"
        );
        for changed in [
            values.replace("<v>1", "<v>2"),
            values.replace("<v>1", "<f>NOW()</f><v>1"),
        ] {
            write_book(&source, &changed, "", "", "", "")?;
            b.sheets.insert(
                name.into(),
                Snapshot::read(&source)?.sheets.remove("Data").unwrap(),
            );
            selected.clear();
            let decisions = select(&a, &b, &a.changes(&b)?, &mut selected)?;
            assert_eq!(decisions[0].outcome, "partial");
            assert!(selected
                .iter()
                .any(|c| c.sheet == "Data" && c.cell == expected));
        }
        b.sheets.get_mut(name).unwrap().value_namespace_supported = false;
        selected.clear();
        assert_eq!(
            select(&a, &b, &a.changes(&b)?, &mut selected)?[0].outcome,
            "capture"
        );
        b.sheets.remove(name);
        selected.clear();
        assert_eq!(
            select(&a, &b, &a.changes(&b)?, &mut selected)?[0].outcome,
            "capture"
        );
    }
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn namespace_uncertainty_is_local_to_its_cf_block_and_scopes_are_restored() -> Result<()> {
    let root =
        crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "cf-namespaces")?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    let extension = "<extLst><ext xmlns=\"foreign\"><x14:conditionalFormatting xmlns:x14=\"foreign\" sqref=\"A1\"><x14:cfRule type=\"expression\"><x14:formula>A1</x14:formula></x14:cfRule></x14:conditionalFormatting></ext></extLst>";
    let values = "<row r=\"1\"><c r=\"A1\"><v>1</v></c></row>";
    for rules in [
        format!("{}{extension}", literal_rule()),
        format!("{extension}{}", literal_rule()),
    ] {
        write_book(&a, values, &rules, "", "", "")?;
        fs::copy(&a, &b)?;
        let (decisions, _) = check(&a, &b)?;
        assert_eq!(
            decisions.iter().filter(|d| d.outcome == "excluded").count(),
            1
        );
        assert_eq!(
            decisions.iter().filter(|d| d.outcome == "capture").count(),
            1
        );
    }
    let foreign_child = literal_rule().replace("<cfRule ", "<cfRule xmlns=\"foreign\" ");
    write_book(&a, values, &foreign_child, "", "", "")?;
    fs::copy(&a, &b)?;
    assert_eq!(check(&a, &b)?.0[0].outcome, "capture");
    // Changing only the inherited namespace must invalidate identical raw CF bytes.
    write_book(&a, values, &literal_rule(), "", "", "")?;
    write_book(&b, values, &literal_rule(), "", "", "")?;
    let file = fs::OpenOptions::new().read(true).write(true).open(&b)?;
    let mut zip = zip::ZipWriter::new_append(file)?;
    zip.start_file(
        "xl/worksheets/sheet1.xml",
        zip::write::FileOptions::default(),
    )?;
    write!(
        zip,
        "<worksheet xmlns=\"foreign\"><sheetData>{values}</sheetData>{}</worksheet>",
        literal_rule()
    )?;
    zip.finish()?;
    assert!(check(&a, &b)?.0.iter().all(|d| d.outcome == "capture"));
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn mixed_blocks_union_known_dependencies_and_keep_unknown_members_conservative() -> Result<()> {
    let root = crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "cf-mixed")?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    let values = concat!(
        "<row r=\"1\"><c r=\"A1\"><v>1</v></c></row>",
        "<row r=\"3\"><c r=\"B3\"><v>1</v></c></row>",
        "<row r=\"5\"><c r=\"D5\"><v>2</v></c></row>"
    );
    let expression =
        "<cfRule type=\"expression\" priority=\"1\"><formula>LEN(TRIM(A1))=0</formula></cfRule>";
    let duplicate = "<cfRule type=\"duplicateValues\" priority=\"2\"/>";
    let scale = "<cfRule type=\"colorScale\" priority=\"2\"><colorScale><cfvo type=\"min\"/><cfvo type=\"max\"/><color rgb=\"FFFF0000\"/><color rgb=\"FF00FF00\"/></colorScale></cfRule>";
    let dummy = "<cfRule type=\"cellIs\" operator=\"notEqual\" priority=\"3\"><formula>INDIRECT(&quot;Dummy_for_Comparison1!&quot;&amp;ADDRESS(ROW(),COLUMN()))</formula></cfRule>";
    let bar = "<cfRule type=\"dataBar\" priority=\"2\"><dataBar><cfvo type=\"min\"/><cfvo type=\"max\"/><color rgb=\"FF638EC6\"/></dataBar></cfRule>";
    let top = "<cfRule type=\"top10\" priority=\"2\" rank=\"2\"/>";
    for group in [duplicate, scale, bar, top] {
        let block = format!("<conditionalFormatting sqref=\"B2:D5\">{expression}{group}{dummy}<cfRule type=\"expression\" priority=\"4\"><formula>#REF!</formula></cfRule><cfRule type=\"expression\" priority=\"5\"><formula>MOD(ROW(),2)=0</formula></cfRule></conditionalFormatting>");
        write_book(&a, values, &block, "", "", "")?;
        fs::copy(&a, &b)?;
        assert_eq!(check(&a, &b)?.0[0].outcome, "excluded");
        write_book(&b, &values.replacen("<v>1", "<v>3", 1), &block, "", "", "")?;
        let (decisions, candidates) = check(&a, &b)?;
        assert_eq!(decisions[0].outcome, "partial");
        assert!(candidates.iter().any(|candidate| candidate.cell == "B2:B2"));
        assert!(!candidates.iter().any(|candidate| candidate.cell == "B2:D5"));
        write_book(
            &b,
            &values.replace("r=\"B3\"><v>1", "r=\"B3\"><v>3"),
            &block,
            "",
            "",
            "",
        )?;
        let (decisions, candidates) = check(&a, &b)?;
        assert_eq!(decisions[0].outcome, "capture");
        assert!(candidates.iter().any(|candidate| candidate.cell == "B2:D5"));
        let names = "<sheet name=\"Dummy_for_Comparison1\" state=\"hidden\" r:id=\"unused\"/>";
        write_book(&a, values, &block, names, "", "")?;
        fs::copy(&a, &b)?;
        assert_eq!(check(&a, &b)?.0[0].outcome, "capture");
        let unknown = block.replace("LEN(TRIM(A1))=0", "INDIRECT(&quot;A1&quot;)=0");
        write_book(&a, values, &unknown, "", "", "")?;
        fs::copy(&a, &b)?;
        assert_eq!(check(&a, &b)?.0[0].outcome, "capture");
    }
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn simple_formulas_select_every_reference_and_reject_unknown_dependencies() -> Result<()> {
    let root =
        crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "cf-expression")?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    let values = concat!(
        "<row r=\"1\"><c r=\"A1\"><v>1</v></c><c r=\"F1\"><v>0</v></c></row>",
        "<row r=\"5\"><c r=\"D5\"><v>1</v></c></row>"
    );
    let formula = "IF(A1&gt;0,$F$1=1,FALSE)";
    let block = format!("<conditionalFormatting sqref=\"B2:D5\"><cfRule type=\"expression\" priority=\"1\"><formula>{formula}</formula></cfRule></conditionalFormatting>");
    write_book(&a, values, &block, "", "", "")?;
    fs::copy(&a, &b)?;
    assert_eq!(check(&a, &b)?.0[0].outcome, "excluded");
    for (changed, target) in [
        (values.replacen("<v>1", "<v>2", 1), "B2:B2"),
        (values.replace("<v>0", "<v>1"), "B2:D5"),
    ] {
        write_book(&b, &changed, &block, "", "", "")?;
        assert!(check(&a, &b)?
            .1
            .iter()
            .any(|candidate| candidate.cell == target));
    }
    for unsupported in [
        "Other!A1=1",
        "INDIRECT(&quot;A1&quot;)=1",
        "NamedRange=1",
        "SUBTOTAL(109,A1:B2)&gt;0",
    ] {
        let unknown = block.replace(formula, unsupported);
        write_book(&a, values, &unknown, "", "", "")?;
        fs::copy(&a, &b)?;
        assert_eq!(check(&a, &b)?.0[0].outcome, "capture");
    }
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn len_trim_dependencies_capture_targets_outside_the_changed_input() -> Result<()> {
    let root =
        crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "cf-references")?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    for (reference, target) in [
        ("A1", "B2:B2"),
        ("$A1", "B2:D2"),
        ("A$1", "B2:B5"),
        ("$A$1", "B2:D5"),
    ] {
        let block = format!("<conditionalFormatting sqref=\"B2:D5\"><cfRule type=\"expression\" priority=\"1\"><formula>LEN(TRIM({reference}))=0</formula></cfRule></conditionalFormatting>");
        let before = "<row r=\"1\"><c r=\"A1\"><v>1</v></c></row><row r=\"5\"><c r=\"D5\"><v>1</v></c></row>";
        write_book(&a, before, &block, "", "", "")?;
        fs::copy(&a, &b)?;
        assert_eq!(check(&a, &b)?.0[0].outcome, "excluded");
        write_book(&b, &before.replacen("<v>1", "<v>2", 1), &block, "", "", "")?;
        let (decisions, candidates) = check(&a, &b)?;
        assert_eq!(decisions[0].outcome, "partial");
        assert_eq!(decisions[0].referenced_input_changes, 1);
        assert!(
            candidates.iter().any(|c| c.cell == target),
            "{reference}: {candidates:?}"
        );
        write_book(
            &b,
            &before.replace("<c r=\"A1\"><v>1</v></c>", ""),
            &block,
            "",
            "",
            "",
        )?;
        assert!(check(&a, &b)?.1.iter().any(|c| c.cell == target));
        let formula = before.replacen("<v>1", "<f>NOW()</f><v>1", 1);
        write_book(&a, &formula, &block, "", "", "")?;
        fs::copy(&a, &b)?;
        let (decisions, candidates) = check(&a, &b)?;
        assert_eq!(decisions[0].referenced_formula_observations, 2);
        assert!(candidates.iter().any(|c| c.cell == target));
    }
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn whole_area_rules_exclude_equal_inputs_but_capture_every_dependent_cell() -> Result<()> {
    let root = crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "cf-group")?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    let duplicate = "<cfRule type=\"duplicateValues\" priority=\"1\"/>";
    let scale = "<cfRule type=\"colorScale\" priority=\"1\"><colorScale><cfvo type=\"min\"/><cfvo type=\"max\"/><color rgb=\"FFFF0000\"/><color rgb=\"FF00FF00\"/></colorScale></cfRule>";
    let bar = "<cfRule type=\"dataBar\" priority=\"1\"><dataBar><cfvo type=\"min\"/><cfvo type=\"max\"/><color rgb=\"FF638EC6\"/></dataBar></cfRule>";
    let fixed_bar = bar
        .replace("type=\"min\"", "type=\"num\" val=\"0\"")
        .replace("type=\"max\"", "type=\"percentile\" val=\"90\"");
    let top = "<cfRule type=\"top10\" priority=\"1\" rank=\"1\"/>";
    let bottom = "<cfRule type=\"top10\" priority=\"1\" rank=\"1\" bottom=\"1\"/>";
    let percent = "<cfRule type=\"top10\" priority=\"1\" rank=\"20\" percent=\"1\"/>";
    let bottom_percent =
        "<cfRule type=\"top10\" priority=\"1\" rank=\"20\" percent=\"true\" bottom=\"true\"/>";
    for rule in [
        duplicate,
        scale,
        bar,
        fixed_bar.as_str(),
        top,
        bottom,
        percent,
        bottom_percent,
    ] {
        let block =
            format!("<conditionalFormatting sqref=\"A1:B5\">{rule}</conditionalFormatting>");
        let values = concat!(
            "<row r=\"1\"><c r=\"A1\"><v>1</v></c></row>",
            "<row r=\"5\"><c r=\"B5\"><v>3</v></c></row>"
        );
        write_book(&a, values, &block, "", "", "")?;
        fs::copy(&a, &b)?;
        assert_eq!(check(&a, &b)?.0[0].outcome, "excluded");
        // Even a change that preserves the rule's result must trigger the full area.
        write_book(&b, &values.replace("<v>1", "<v>2"), &block, "", "", "")?;
        let (decisions, candidates) = check(&a, &b)?;
        assert_eq!(decisions[0].outcome, "capture");
        assert!(candidates.iter().any(|candidate| candidate.cell == "A1:B5"));
        let outside = format!("{values}<row r=\"6\"><c r=\"C6\"><v>9</v></c></row>");
        write_book(&b, &outside, &block, "", "", "")?;
        assert_eq!(check(&a, &b)?.0[0].outcome, "excluded");
        let deleted = values.replace("<c r=\"A1\"><v>1</v></c>", "");
        write_book(&b, &deleted, &block, "", "", "")?;
        assert_eq!(check(&a, &b)?.0[0].outcome, "capture");
        // Unchanged formula caches do not establish unchanged live inputs.
        let formula = values.replace("<v>1", "<f>NOW()</f><v>1");
        write_book(&a, &formula, &block, "", "", "")?;
        fs::copy(&a, &b)?;
        assert_eq!(check(&a, &b)?.0[0].outcome, "capture");
        // A formula threshold cannot be treated as a local value-set dependency.
        if rule == scale || rule == bar {
            let dependent = block.replace("type=\"min\"", "type=\"formula\" val=\"Other!A1\"");
            write_book(&a, values, &dependent, "", "", "")?;
            fs::copy(&a, &b)?;
            assert_eq!(check(&a, &b)?.0[0].outcome, "capture");
        }
    }
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn color_scale_display_extent_keeps_formula_inputs_and_deleted_values() -> Result<()> {
    let root = crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "cf-scale-extent")?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    let scale = r#"<conditionalFormatting sqref="B1:B1048576"><cfRule type="colorScale" priority="1"><colorScale><cfvo type="min"/><cfvo type="max"/><color rgb="FFFF0000"/><color rgb="FF00FF00"/></colorScale></cfRule></conditionalFormatting>"#;
    let formula = r#"<row r="2"><c r="B2"><f>1+1</f><v>2</v></c></row>"#;
    write_book(&a, formula, scale, "", "", "")?;
    fs::copy(&a, &b)?;
    let (decisions, candidates) = check(&a, &b)?;
    assert_eq!(decisions[0].formula_input_observations, 2);
    assert_eq!(decisions[0].color_scale_display_extent.unwrap().bottom, 3);
    assert!(candidates.iter().all(|candidate| {
        ranges::areas(&candidate.cell).unwrap().iter().all(|area| area.bottom <= 3)
    }));
    assert!(candidates.iter().any(|candidate| candidate.cell == "B2"));
    let with_value = format!("{formula}<row r=\"100\"><c r=\"B100\"><v>99</v></c></row>");
    write_book(&a, &with_value, scale, "", "", "")?;
    let (decisions, candidates) = check(&a, &b)?;
    assert_eq!(decisions[0].color_scale_display_extent.unwrap().bottom, 101);
    assert!(candidates.iter().any(|candidate| {
        ranges::areas(&candidate.cell).unwrap().iter().any(|area| area.contains(100, 2))
    }));
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn color_scale_display_extent_rejects_unmodeled_formula_outputs() -> Result<()> {
    let root = crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "cf-scale-output")?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    let scale = r#"<conditionalFormatting sqref="B1:B1000"><cfRule type="colorScale" priority="1"><colorScale><cfvo type="min"/><cfvo type="max"/><color rgb="FFFF0000"/><color rgb="FF00FF00"/></colorScale></cfRule></conditionalFormatting>"#;
    for cell in [
        r#"<c r="B2"><f t="array" ref="B2:B900">SEQUENCE(899)</f><v>1</v></c>"#,
        r#"<c r="B2"><f t="dataTable" ref="B2:B900"/><v>1</v></c>"#,
        r#"<c r="B2"><f ca="1">1+1</f><v>2</v></c>"#,
        r#"<c r="B2"><f ref="B2:B900">1+1</f><v>2</v></c>"#,
        r#"<c r="B2" cm="1"><f>1+1</f><v>2</v></c>"#,
        r#"<c r="B2" vm="1"><f>1+1</f><v>2</v></c>"#,
    ] {
        write_book(&a, &format!("<row r=\"2\">{cell}</row>"), scale, "", "", "")?;
        fs::copy(&a, &b)?;
        let (decisions, candidates) = check(&a, &b)?;
        assert!(decisions[0].color_scale_display_extent.is_none(), "{cell}");
        assert!(candidates.iter().any(|candidate| {
            ranges::areas(&candidate.cell).unwrap().iter().any(|area| area.bottom == 1000)
        }), "{cell}");
    }
    let merged = r#"<row r="2"><c r="B2"><f>1+1</f><v>2</v></c></row>"#;
    let with_merge = format!("<mergeCells count=\"1\"><mergeCell ref=\"B2:B900\"/></mergeCells>{scale}");
    write_book(&a, merged, &with_merge, "", "", "")?;
    fs::copy(&a, &b)?;
    let (decisions, _) = check(&a, &b)?;
    assert!(decisions[0].color_scale_display_extent.is_none());
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn color_scale_display_extent_does_not_clip_other_rule_families_or_changed_catalogues() -> Result<()> {
    let root = crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "cf-scale-guards")?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    let scale = r#"<cfRule type="colorScale" priority="1"><colorScale><cfvo type="min"/><cfvo type="max"/><color rgb="FFFF0000"/><color rgb="FF00FF00"/></colorScale></cfRule>"#;
    let values = r#"<row r="2"><c r="B2"><f>1+1</f><v>2</v></c></row>"#;
    for rule in [
        r#"<cfRule type="duplicateValues" priority="1"/>"#.to_owned(),
        format!("{scale}<cfRule type=\"duplicateValues\" priority=\"2\"/>"),
        scale.replace("priority=\"1\"", "priority=\"1\" dxfId=\"0\""),
        scale.replace("type=\"min\"", "type=\"formula\" val=\"Other!A1\""),
        scale.replace("<colorScale>", "<colorScale xmlns=\"urn:unknown\">"),
        scale.replace("<colorScale>", "<colorScale unknown=\"1\">"),
        scale.replace("<color rgb=", "<color unknown=\"1\" rgb="),
        scale.replace("<cfvo type=\"max\"/>", ""),
    ] {
        let block = format!("<conditionalFormatting sqref=\"B1:B1000\">{rule}</conditionalFormatting>");
        write_book(&a, values, &block, "", "", "")?;
        fs::copy(&a, &b)?;
        let (decisions, _) = check(&a, &b)?;
        assert!(decisions[0].color_scale_display_extent.is_none(), "{rule}");
    }
    let block = format!("<conditionalFormatting sqref=\"B1:B1000\">{scale}</conditionalFormatting>");
    write_book(&a, values, &block, "", "", "")?;
    write_book(&b, values, &block.replace("B1:B1000", "B1:B500"), "", "", "")?;
    assert!(check(&a, &b)?.0.iter().all(|decision| decision.color_scale_display_extent.is_none()));
    // An opaque neighboring rule must retain its full fallback independently.
    let blank = r#"<conditionalFormatting sqref="B1:B1000"><cfRule type="expression" priority="2"><formula>INDIRECT(&quot;B&quot;&amp;ROW())=&quot;&quot;</formula></cfRule></conditionalFormatting>"#;
    write_book(&a, values, &format!("{block}{blank}"), "", "", "")?;
    fs::copy(&a, &b)?;
    let (decisions, candidates) = check(&a, &b)?;
    assert!(decisions[0].color_scale_display_extent.is_some());
    assert!(decisions[1].color_scale_display_extent.is_none());
    assert!(candidates.iter().any(|candidate| {
        ranges::areas(&candidate.cell).unwrap().iter().any(|area| area.bottom == 1000)
    }));
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn color_scale_display_extent_rejects_external_data_packages() -> Result<()> {
    let root = crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "cf-scale-external")?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    let scale = r#"<conditionalFormatting sqref="B1:B1000"><cfRule type="colorScale" priority="1"><colorScale><cfvo type="min"/><cfvo type="max"/><color rgb="FFFF0000"/><color rgb="FF00FF00"/></colorScale></cfRule></conditionalFormatting>"#;
    let values = r#"<row r="2"><c r="B2"><f>1+1</f><v>2</v></c></row>"#;
    for part in ["xl/connections.xml", "xl/externalLinks/externalLink1.xml", "xl/queryTables/queryTable1.xml"] {
        write_book(&a, values, scale, "", "", "")?;
        fs::copy(&a, &b)?;
        for path in [&a, &b] {
            let file = fs::OpenOptions::new().read(true).write(true).open(path)?;
            let mut archive = zip::ZipWriter::new_append(file)?;
            archive.start_file(part, zip::write::FileOptions::default())?;
            archive.write_all(b"<unreferencedExternalDataGuardFixture/>")?;
            archive.finish()?;
        }
        let (decisions, candidates) = check(&a, &b)?;
        assert!(decisions[0].color_scale_display_extent.is_none(), "{part}");
        assert!(candidates.iter().any(|candidate| {
            ranges::areas(&candidate.cell).unwrap().iter().any(|area| area.bottom == 1000)
        }), "{part}");
    }
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn linked_and_x14_data_bars_keep_whole_area_dependencies() -> Result<()> {
    let root = crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "cf-bars")?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    let standard = concat!(
        "<conditionalFormatting sqref=\"A1:B5\"><cfRule type=\"dataBar\" priority=\"1\">",
        "<dataBar><cfvo type=\"min\"/><cfvo type=\"max\"/><color rgb=\"FF638EC6\"/></dataBar>",
        "<extLst><ext uri=\"{B025F937-C7B1-47D3-B67F-A62EFF666E3E}\" xmlns:x14=\"http://schemas.microsoft.com/office/spreadsheetml/2009/9/main\">",
        "<x14:id>stable-id</x14:id></ext></extLst></cfRule></conditionalFormatting>"
    );
    let extension = concat!(
        "<extLst><ext xmlns:x14=\"http://schemas.microsoft.com/office/spreadsheetml/2009/9/main\">",
        "<x14:conditionalFormattings><x14:conditionalFormatting xmlns:xm=\"http://schemas.microsoft.com/office/excel/2006/main\">",
        "<x14:cfRule type=\"dataBar\" id=\"stable-id\"><x14:dataBar minLength=\"0\" maxLength=\"100\" gradient=\"0\">",
        "<x14:cfvo type=\"autoMin\"/><x14:cfvo type=\"autoMax\"/>",
        "<x14:negativeFillColor rgb=\"FFFF0000\"/><x14:axisColor rgb=\"FF000000\"/>",
        "</x14:dataBar></x14:cfRule><xm:sqref>A1:B5</xm:sqref>",
        "</x14:conditionalFormatting></x14:conditionalFormattings></ext></extLst>"
    );
    let values =
        "<row r=\"1\"><c r=\"A1\"><v>1</v></c></row><row r=\"5\"><c r=\"B5\"><v>3</v></c></row>";
    let paired = format!("{standard}{extension}");
    let mixed = paired.replace("</cfRule></conditionalFormatting>", "</cfRule><cfRule type=\"colorScale\" priority=\"2\"><colorScale><cfvo type=\"min\"/><cfvo type=\"max\"/><color rgb=\"FFFF0000\"/><color rgb=\"FF00FF00\"/></colorScale></cfRule></conditionalFormatting>");
    for block in [paired.clone(), mixed] {
        write_book(&a, values, &block, "", "", "")?;
        fs::copy(&a, &b)?;
        assert!(check(&a, &b)?.0.iter().all(|d| d.outcome == "excluded"));
        write_book(&b, &values.replace("<v>3", "<v>9"), &block, "", "", "")?;
        let (decisions, candidates) = check(&a, &b)?;
        assert!(decisions.iter().all(|d| d.outcome == "capture"));
        assert!(candidates.iter().any(|c| c.cell == "A1:B5"));
        write_book(
            &b,
            values,
            &block
                .replace("FF638EC6", "FF123456")
                .replace("FFFF0000", "FF00FF00"),
            "",
            "",
            "",
        )?;
        assert!(check(&a, &b)?.0.iter().all(|d| d.outcome == "capture"));
        write_book(&b, values, &block, "", "", "<dxfs/>")?;
        assert!(check(&a, &b)?.0.iter().all(|d| d.outcome == "capture"));
    }
    for unknown in [
        standard.to_owned(),
        extension.to_owned(),
        paired.replace("<xm:sqref>A1:B5", "<xm:sqref>A1:C5"),
        paired.replace("<x14:id>stable-id", "<x14:id>missing-id"),
        format!("{standard}{paired}"),
        standard.replace(
            "{B025F937-C7B1-47D3-B67F-A62EFF666E3E}",
            "unknown-extension",
        ),
        standard.replace("<dataBar>", "<dataBar unknown=\"1\">"),
        extension.replace("gradient=\"0\"", "unknown=\"1\""),
        extension.replace(
            "type=\"autoMin\"/>",
            "type=\"formula\"><xm:f>Other!A1</xm:f></x14:cfvo>",
        ),
        extension.replace(
            "http://schemas.microsoft.com/office/spreadsheetml/2009/9/main",
            "foreign",
        ),
    ] {
        write_book(&a, values, &unknown, "", "", "")?;
        fs::copy(&a, &b)?;
        assert!(check(&a, &b)?.0.iter().all(|d| d.outcome == "capture"));
    }
    fs::remove_dir_all(root)?;
    Ok(())
}

fn write_book(
    path: &Path,
    values: &str,
    rule: &str,
    extra_names: &str,
    layout: &str,
    style: &str,
) -> Result<()> {
    let mut zip = zip::ZipWriter::new(File::create(path)?);
    let workbook = format!(
        "<workbook><sheets><sheet name=\"Data\" r:id=\"one\"/>{extra_names}</sheets></workbook>"
    );
    let relationships = concat!(
        "<Relationships><Relationship Id=\"one\" ",
        "Type=\"office/worksheet\" Target=\"worksheets/sheet1.xml\"/></Relationships>"
    );
    let styles = format!("<styleSheet xmlns=\"{NS}\">{style}</styleSheet>");
    let worksheet = format!(
        "<worksheet xmlns=\"{NS}\">{layout}<sheetData>{values}</sheetData>{rule}</worksheet>"
    );
    for (name, body) in [
        ("[Content_Types].xml", "<Types/>"),
        ("xl/workbook.xml", workbook.as_str()),
        ("xl/_rels/workbook.xml.rels", relationships),
        ("xl/styles.xml", styles.as_str()),
        ("xl/worksheets/sheet1.xml", worksheet.as_str()),
    ] {
        zip.start_file(name, zip::write::FileOptions::default())?;
        zip.write_all(body.as_bytes())?;
    }
    zip.finish()?;
    Ok(())
}

fn literal_rule() -> String {
    "<conditionalFormatting sqref=\"A1:B1048576\"><cfRule type=\"cellIs\" operator=\"greaterThan\" priority=\"1\"><formula>0</formula></cfRule></conditionalFormatting>".into()
}

fn check(left: &Path, right: &Path) -> Result<(Vec<Decision>, BTreeSet<Candidate>)> {
    let a = Snapshot::read(left)?;
    let b = Snapshot::read(right)?;
    let changes = a.changes(&b)?;
    let mut candidates = BTreeSet::new();
    let decisions = select(&a, &b, &changes, &mut candidates)?;
    Ok((decisions, candidates))
}

#[test]
fn bare_isblank_requires_proven_name_absence_in_both_states() -> Result<()> {
    let root =
        crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "cf-missing-name")?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    let values =
        "<row r=\"1\"><c r=\"A1\"><v>1</v></c></row><row r=\"5\"><c r=\"B5\"><v>3</v></c></row>";
    let block = "<conditionalFormatting sqref=\"A1:B5\"><cfRule type=\"expression\" dxfId=\"0\" priority=\"1\" stopIfTrue=\"1\"><formula>isblank</formula></cfRule></conditionalFormatting>";
    write_book(&a, values, block, "", "", "")?;
    write_book(&b, &values.replace("<v>1", "<v>2"), block, "", "", "")?;
    assert_eq!(check(&a, &b)?.0[0].outcome, "excluded");
    let before = Snapshot::read(&a)?;
    let after = Snapshot::read(&b)?;
    for (left, right) in [
        (Some(["isblank".into()].into()), Some(BTreeSet::new())),
        (Some(BTreeSet::new()), Some(["isblank".into()].into())),
        (None, Some(BTreeSet::new())),
        (Some(BTreeSet::new()), None),
    ] {
        let mut before = before.clone();
        let mut after = after.clone();
        before.defined_names = left;
        after.defined_names = right;
        let decisions = select(
            &before,
            &after,
            &before.changes(&after)?,
            &mut BTreeSet::new(),
        )?;
        assert_eq!(decisions[0].outcome, "capture");
    }
    let function = block.replace("<formula>isblank", "<formula>ISBLANK(A1)");
    write_book(&a, values, &function, "", "", "")?;
    write_book(&b, &values.replace("<v>1", "<v>2"), &function, "", "", "")?;
    assert_ne!(check(&a, &b)?.0[0].outcome, "excluded");
    for unknown in [
        "UnknownName",
        "Other!isblank",
        "INDIRECT(&quot;isblank&quot;)",
    ] {
        write_book(
            &a,
            values,
            &block.replace("<formula>isblank", &format!("<formula>{unknown}")),
            "",
            "",
            "",
        )?;
        fs::copy(&a, &b)?;
        assert_eq!(check(&a, &b)?.0[0].outcome, "capture");
    }
    for changed in [
        block.replace("dxfId=\"0\"", "dxfId=\"1\""),
        block.replace("A1:B5", "A1:B4"),
    ] {
        write_book(&a, values, block, "", "", "")?;
        write_book(&b, values, &changed, "", "", "")?;
        assert!(check(&a, &b)?.0.iter().all(|d| d.outcome == "capture"));
    }
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn defined_name_catalogue_includes_local_hidden_names_and_rejects_uncertain_encodings() -> Result<()>
{
    assert!(xml::defined_names(br#"<workbook><definedNames><definedName name="_xlnm.Print_Area">Data!A1:B5</definedName></definedNames></workbook>"#)?.is_some());
    let names = xml::defined_names(br#"<workbook><definedNames><definedName name="ISBLANK" localSheetId="2" hidden="1">TRUE</definedName></definedNames></workbook>"#)?.unwrap();
    assert!(names.contains("isblank"));
    for name in ["i&#115;blank", "_x0069_sblank", "näme"] {
        assert!(xml::defined_names(format!("<workbook><definedNames><definedName name='{name}'>TRUE</definedName></definedNames></workbook>").as_bytes())?.is_none());
    }
    Ok(())
}

#[test]
fn constant_ref_errors_have_no_value_dependency_but_keep_rule_and_context_guards() -> Result<()> {
    let root =
        crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "cf-ref-error")?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    let values =
        "<row r=\"1\"><c r=\"A1\"><v>1</v></c></row><row r=\"5\"><c r=\"B5\"><v>3</v></c></row>";
    let template = "<conditionalFormatting sqref=\"A1:B5\"><cfRule type=\"expression\" priority=\"1\" stopIfTrue=\"1\"><formula>FORMULA</formula></cfRule></conditionalFormatting>";
    for formula in [
        "#REF!",
        "#REF!=1",
        "= #REF! = 1",
        "#REF!&#61;1",
        "ISTEXT(#REF!)",
        "#DIV/0!",
        "#REF!=&quot;Valid&quot;",
        "#REF!=\"Cancelled\"",
        "#REF!=\"a\"\"b\"",
        "#REF!=\"\"",
    ] {
        let block = template.replace("FORMULA", formula);
        write_book(&a, values, &block, "", "", "")?;
        write_book(&b, &values.replace("<v>1", "<v>9"), &block, "", "", "")?;
        let mut before = Snapshot::read(&a)?;
        let mut after = Snapshot::read(&b)?;
        before.defined_names = None;
        after.defined_names = None;
        let decisions = select(
            &before,
            &after,
            &before.changes(&after)?,
            &mut BTreeSet::new(),
        )?;
        assert_eq!(decisions[0].outcome, "excluded");
        write_book(&b, values, &block, "", "", "<dxfs/>")?;
        let expected = if matches!(formula, "#REF!" | "#DIV/0!") {
            "excluded"
        } else {
            "capture"
        };
        assert_eq!(check(&a, &b)?.0[0].outcome, expected);
        write_book(&b, values, &template.replace("FORMULA", "1"), "", "", "")?;
        assert!(check(&a, &b)?.0.iter().all(|d| d.outcome == "capture"));
    }
    for formula in [
        "#REF!+A1",
        "#REF!=A1",
        "Other!#REF!",
        "#REF!A1",
        "ISERROR(#REF!)",
        "#REF!=1+NOW()",
        "#DIV/0!+A1",
        "ISTEXT(#REF!)+A1",
        "#REF!=\"Valid\"&amp;A1",
        "#REF!=\"Valid\"&amp;\"Other\"",
        "#REF!=\"unterminated",
    ] {
        write_book(
            &a,
            values,
            &template.replace("FORMULA", formula),
            "",
            "",
            "",
        )?;
        fs::copy(&a, &b)?;
        assert_eq!(check(&a, &b)?.0[0].outcome, "capture", "{formula}");
    }
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn cell_is_ref_error_operands_preserve_operator_and_context_guards() -> Result<()> {
    let root =
        crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "cf-cell-is-error")?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    let values =
        "<row r=\"1\"><c r=\"A1\"><v>1</v></c></row><row r=\"5\"><c r=\"B5\"><v>3</v></c></row>";
    let template = "<conditionalFormatting sqref=\"A1:B5\"><cfRule type=\"cellIs\" operator=\"OPERATOR\" priority=\"1\" stopIfTrue=\"1\"><formula>#REF!</formula></cfRule></conditionalFormatting>";
    for operator in [
        "equal",
        "notEqual",
        "lessThan",
        "lessThanOrEqual",
        "greaterThan",
        "greaterThanOrEqual",
    ] {
        let block = template.replace("OPERATOR", operator);
        write_book(&a, values, &block, "", "", "")?;
        write_book(&b, &values.replace("<v>1", "<v>9"), &block, "", "", "")?;
        assert_eq!(check(&a, &b)?.0[0].outcome, "excluded");
        write_book(&b, values, &block, "", "", "<dxfs/>")?;
        assert_eq!(check(&a, &b)?.0[0].outcome, "capture");
        write_book(&b, values, &block.replace("#REF!", "0"), "", "", "")?;
        assert!(check(&a, &b)?.0.iter().all(|d| d.outcome == "capture"));
    }
    for operand in [
        "Other!#REF!",
        "'[other.xlsx]Sheet'!#REF!",
        "#REF!+A1",
        "#REF!=1",
    ] {
        let block = template
            .replace("OPERATOR", "equal")
            .replace("#REF!", operand);
        write_book(&a, values, &block, "", "", "")?;
        fs::copy(&a, &b)?;
        assert_eq!(check(&a, &b)?.0[0].outcome, "capture");
    }
    for operator in ["between", "notBetween", "unknown"] {
        let block = template
            .replace("OPERATOR", operator)
            .replace("</formula>", "</formula><formula>0</formula>");
        write_book(&a, values, &block, "", "", "")?;
        fs::copy(&a, &b)?;
        assert_eq!(check(&a, &b)?.0[0].outcome, "capture");
    }
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn pivot_flags_do_not_turn_constant_thresholds_into_an_unchanged_input_proof() -> Result<()> {
    let root = crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "cf-pivot")?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    let values =
        "<row r=\"1\"><c r=\"A1\"><v>1</v></c></row><row r=\"5\"><c r=\"B5\"><v>3</v></c></row>";
    for pivot in ["1", "true", "0", "unknown"] {
        let block = format!("<conditionalFormatting pivot=\"{pivot}\" sqref=\"A1:B5\"><cfRule type=\"cellIs\" operator=\"greaterThan\" priority=\"1\"><formula>0</formula></cfRule></conditionalFormatting>");
        write_book(&a, values, &block, "", "", "")?;
        fs::copy(&a, &b)?;
        let (decisions, candidates) = check(&a, &b)?;
        assert_eq!(decisions[0].outcome, "capture");
        assert_eq!(
            decisions[0].reason,
            "pivot-formatting-dependencies-not-modeled"
        );
        assert!(candidates.iter().any(|candidate| candidate.cell == "A1:B5"));
    }
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn row_parity_has_no_value_dependency_but_retains_geometry_and_rule_guards() -> Result<()> {
    let root =
        crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "cf-row-parity")?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    let values =
        "<row r=\"1\"><c r=\"A1\"><v>1</v></c></row><row r=\"5\"><c r=\"B5\"><v>3</v></c></row>";
    let template = "<conditionalFormatting sqref=\"A1:B5\"><cfRule type=\"expression\" priority=\"1\"><formula>FORMULA</formula></cfRule></conditionalFormatting>";
    for formula in [
        "MOD(ROW(),2)=0",
        "MOD(ROW(),2)=1",
        "= mOd ( rOw ( ) , 2 ) = 1",
    ] {
        let block = template.replace("FORMULA", formula);
        write_book(&a, values, &block, "", "", "")?;
        write_book(&b, &values.replace("<v>1", "<v>9"), &block, "", "", "")?;
        assert_eq!(check(&a, &b)?.0[0].outcome, "excluded");
        write_book(&b, values, &block, "", "", "<dxfs/>")?;
        assert_eq!(check(&a, &b)?.0[0].outcome, "capture");
        write_book(
            &b,
            values,
            &template.replace("FORMULA", "MOD(ROW(),2)=0+1"),
            "",
            "",
            "",
        )?;
        assert!(check(&a, &b)?.0.iter().all(|d| d.outcome == "capture"));
    }
    for formula in [
        "M OD(ROW(),2)=0",
        "MOD\u{00a0}(ROW(),2)=0",
        "\u{00a0}MOD(ROW(),2)=0",
        "MOD(ROW(A1),2)=0",
        "MOD(ROW(),A1)=0",
        "MOD(ROW(),2)=0+NOW()",
        "MOD(ROW(),20)=0",
    ] {
        write_book(
            &a,
            values,
            &template.replace("FORMULA", formula),
            "",
            "",
            "",
        )?;
        fs::copy(&a, &b)?;
        assert_eq!(check(&a, &b)?.0[0].outcome, "capture");
    }
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
#[ignore = "Requires CF_INVENTORY with retained Data.gov rule metadata; no Excel"]
fn retained_cell_is_errors_are_supported_but_the_external_reference_is_not() -> Result<()> {
    use std::io::{BufRead, BufReader};
    let root = std::path::PathBuf::from(std::env::var("CF_INVENTORY")?);
    let snapshot = Snapshot {
        sheets: BTreeMap::new(),
        context: String::new(),
            layout_context: String::new(),
            stylesheet_editor_metadata: Vec::new(),
        cf_context: String::new(),
        sheet_names: None,
        defined_names: None,
    };
    let (mut errors, mut external) = (0, 0);
    for line in BufReader::new(File::open(root.join("sheets.jsonl"))?).lines() {
        let sheet: serde_json::Value = serde_json::from_str(&line?)?;
        let id = sheet["source_id"].as_u64().unwrap();
        if ![1024, 2090, 4712, 4851, 1030].contains(&id) {
            continue;
        }
        for raw in sheet["blocks"].as_array().unwrap() {
            let mut blocks = Vec::new();
            crate::regression::cf_inventory::scan::scan(
                raw["raw_xml"].as_str().unwrap().as_bytes(),
                &mut blocks,
                256,
                32,
            )?;
            for block in blocks {
                if block.rules.iter().all(|rule| {
                    rule.attributes.get("type").map(String::as_str) == Some("cellIs")
                        && rule.formulas == ["#REF!"]
                }) {
                    assert!(matches!(
                        proof(&block, &snapshot, &snapshot),
                        Proof::InputIndependent(_)
                    ));
                    errors += 1;
                }
                if id == 1030 {
                    for rule in &block.rules {
                        assert!(input_independent::proof(rule, &snapshot, &snapshot).is_none());
                        external += 1;
                    }
                }
            }
        }
    }
    assert_eq!(errors, 16);
    assert_eq!(external, 1);
    Ok(())
}

/// Exercise retained local corpus evidence without making it a repository fixture.
#[test]
#[ignore = "requires CF_ORIGINAL and CF_SHRUNK paths to local corpus copies"]
fn retained_dummy_workbook_keeps_its_missing_target_proof_after_shrinking() -> Result<()> {
    let original = std::env::var("CF_ORIGINAL")?;
    let shrunk = std::env::var("CF_SHRUNK")?;
    let (decisions, _) = check(Path::new(&original), Path::new(&shrunk))?;
    assert!(!decisions.is_empty());
    for decision in &decisions {
        assert_eq!(decision.outcome, "excluded");
        assert_eq!(decision.reason, "fixed-dummy-targets-absent-in-both-states");
    }
    println!(
        "{} retained real-workbook CF blocks excluded",
        decisions.len()
    );
    Ok(())
}

#[test]
fn unchanged_inputs_exclude_a_million_row_rule_but_changed_cells_remain() -> Result<()> {
    let root = crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "cf-local")?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    let before = "<row r=\"1\"><c r=\"A1\"><v>1</v></c></row>";
    write_book(&a, before, &literal_rule(), "", "", "")?;
    fs::copy(&a, &b)?;
    let (decisions, candidates) = check(&a, &b)?;
    assert_eq!(decisions[0].outcome, "excluded");
    assert!(candidates.is_empty());
    write_book(
        &b,
        "<row r=\"1\"><c r=\"A1\"><v>2</v></c></row>",
        &literal_rule(),
        "",
        "",
        "",
    )?;
    let (decisions, candidates) = check(&a, &b)?;
    assert_eq!(decisions[0].outcome, "partial");
    assert_eq!(
        candidates,
        BTreeSet::from([Candidate {
            sheet: "Data".into(),
            cell: "A1".into()
        }])
    );
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn formula_inputs_and_changed_row_formats_are_not_proven_by_equal_cached_values() -> Result<()> {
    let root =
        crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "cf-formulas")?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    let values = "<row r=\"1\"><c r=\"A1\"><f>NOW()</f><v>1</v></c></row>";
    write_book(&a, values, &literal_rule(), "", "", "")?;
    fs::copy(&a, &b)?;
    let (decisions, candidates) = check(&a, &b)?;
    assert_eq!(decisions[0].outcome, "partial");
    assert!(candidates.iter().any(|c| c.cell == "A1"));
    write_book(
        &b,
        "<row r=\"1\" s=\"1\" customFormat=\"1\"><c r=\"A1\"><f>NOW()</f><v>1</v></c></row>",
        &literal_rule(),
        "",
        "",
        "",
    )?;
    let (decisions, candidates) = check(&a, &b)?;
    assert_eq!(decisions[0].layout_rows, 1);
    assert!(candidates.iter().any(|c| c.cell.contains(':')));
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn context_rule_or_range_changes_force_capture_of_the_old_and_new_scope() -> Result<()> {
    let root = crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "cf-context")?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    let values = "<row r=\"1\"><c r=\"A1\"><v>1</v></c><c r=\"B1\"><v>1</v></c></row>";
    write_book(&a, values, &literal_rule(), "", "", "")?;
    for (rule, layout, style) in [
        (literal_rule(), "", "<dxfs/>"),
        (
            literal_rule(),
            "<cols><col min=\"1\" max=\"2\" width=\"30\"/></cols>",
            "",
        ),
        (literal_rule().replace("<formula>0", "<formula>1"), "", ""),
        (String::new(), "", ""),
    ] {
        write_book(&b, values, &rule, "", layout, style)?;
        let (decisions, candidates) = check(&a, &b)?;
        assert!(decisions.iter().any(|d| d.outcome == "capture"));
        assert!(!candidates.is_empty());
    }
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn missing_dummy_targets_are_proven_only_when_absent_on_both_sides() -> Result<()> {
    let root = crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "cf-dummy")?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    let values = "<row r=\"1\"><c r=\"A1\"><v>1</v></c></row>";
    let rule=literal_rule().replace("greaterThan","notEqual").replace("<formula>0</formula>","<formula>INDIRECT(&quot;Dummy_for_Comparison1!&quot;&amp;ADDRESS(ROW(),COLUMN()))</formula>");
    write_book(&a, values, &rule, "", "", "")?;
    fs::copy(&a, &b)?;
    assert_eq!(check(&a, &b)?.0[0].outcome, "excluded");
    for name in [
        "Dummy_for_Comparison1",
        "DUMMY_FOR_COMPARISON1",
        "Dummy&#95;for_Comparison1",
    ] {
        let names = format!("<sheet name=\"{name}\" state=\"hidden\" r:id=\"unused\"/>");
        write_book(&b, values, &rule, &names, "", "")?;
        let (decisions, candidates) = check(&a, &b)?;
        assert_eq!(decisions[0].outcome, "capture");
        assert!(!candidates.is_empty());
    }
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn custom_theme_parts_invalidate_the_literal_input_proof() -> Result<()> {
    let root = crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "cf-theme")?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    for (path, color) in [(&a, "red"), (&b, "blue")] {
        write_book(
            path,
            "<row r=\"1\"><c r=\"A1\"><v>1</v></c></row>",
            &literal_rule(),
            "",
            "",
            "",
        )?;
        let file = fs::OpenOptions::new().read(true).write(true).open(path)?;
        let mut archive = zip::ZipWriter::new_append(file)?;
        archive.start_file("[Content_Types].xml", zip::write::FileOptions::default())?;
        archive.write_all(b"<Types><Override PartName=\"/custom/colors.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/></Types>")?;
        archive.start_file("custom/colors.xml", zip::write::FileOptions::default())?;
        write!(archive, "<theme color=\"{color}\"/>")?;
        archive.finish()?;
    }
    let (decisions, candidates) = check(&a, &b)?;
    assert_eq!(decisions[0].outcome, "capture");
    assert!(!candidates.is_empty());
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn missing_ranges_and_extension_namespaces_remain_capture_fallbacks() -> Result<()> {
    let root = crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "cf-unknown")?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    let values = "<row r=\"1\"><c r=\"A1\"><v>1</v></c></row>";
    let missing = literal_rule().replace(" sqref=\"A1:B1048576\"", " pivot=\"1\"");
    let foreign = format!(
        "<extLst><extension xmlns=\"other\">{}</extension></extLst>",
        literal_rule()
    );
    for rule in [missing, foreign] {
        write_book(&a, values, &rule, "", "", "")?;
        fs::copy(&a, &b)?;
        let (decisions, candidates) = check(&a, &b)?;
        assert_eq!(decisions[0].outcome, "capture");
        assert!(!candidates.is_empty());
    }
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn blank_zero_empty_string_and_deleted_values_are_never_collapsed() -> Result<()> {
    let root = crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "cf-types")?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    write_book(
        &a,
        "<row r=\"1\"><c r=\"A1\"><v>0</v></c></row>",
        &literal_rule(),
        "",
        "",
        "",
    )?;
    for value in [
        "<c r=\"A1\"/>",
        "<c r=\"A1\" t=\"inlineStr\"><is><t/></is></c>",
        "",
    ] {
        write_book(
            &b,
            &format!("<row r=\"1\">{value}</row>"),
            &literal_rule(),
            "",
            "",
            "",
        )?;
        let (decisions, candidates) = check(&a, &b)?;
        assert_eq!(decisions[0].outcome, "partial");
        assert!(candidates.iter().any(|c| c.cell == "A1"));
    }
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn entity_encoded_constants_are_decoded_but_cdata_is_never_double_decoded() -> Result<()> {
    let root =
        crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "cf-entities")?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    let values = "<row r=\"1\"><c r=\"A1\"><v>1</v></c></row>";
    let encoded =
        literal_rule().replace("<formula>0</formula>", "<formula>&quot;.&quot;</formula>");
    write_book(&a, values, &encoded, "", "", "")?;
    fs::copy(&a, &b)?;
    assert_eq!(check(&a, &b)?.0[0].outcome, "excluded");
    let hidden_expression = literal_rule().replace(
        "<formula>0</formula>",
        "<formula>&quot;a&quot;&amp;A1&amp;&quot;b&quot;</formula>",
    );
    write_book(&a, values, &hidden_expression, "", "", "")?;
    fs::copy(&a, &b)?;
    // This is now a supported expression dependency, never a literal constant.
    assert_eq!(check(&a, &b)?.0[0].outcome, "excluded");
    write_book(
        &b,
        &values.replace("<v>1", "<v>2"),
        &hidden_expression,
        "",
        "",
        "",
    )?;
    let (decisions, _) = check(&a, &b)?;
    assert_eq!(decisions[0].outcome, "partial");
    assert_eq!(decisions[0].referenced_input_changes, 1);
    let cdata = literal_rule().replace("greaterThan", "notEqual").replace(
        "<formula>0</formula>",
        "<formula><![CDATA[INDIRECT(&quot;Dummy_for_Comparison1!&quot;&amp;ADDRESS(ROW(),COLUMN()))]]></formula>",
    );
    write_book(&a, values, &cdata, "", "", "")?;
    fs::copy(&a, &b)?;
    assert_eq!(check(&a, &b)?.0[0].outcome, "capture");
    fs::remove_dir_all(root)?;
    Ok(())
}


#[test]
fn color_scale_contained_merge_keeps_formula_uncertainty_and_far_values() -> Result<()> {
    let root = crate::regression::artifact_cache::unique_path(
        &std::env::temp_dir(), "cf-contained-merge",
    )?;
    fs::create_dir_all(&root)?;
    let a = root.join("a.xlsx");
    let b = root.join("b.xlsx");
    let scale = r#"<conditionalFormatting sqref="B1:B1048576"><cfRule type="colorScale" priority="1"><colorScale><cfvo type="min"/><cfvo type="max"/><color rgb="FFFF0000"/><color rgb="FF00FF00"/></colorScale></cfRule></conditionalFormatting>"#;
    let values = r#"<row r="1"><c r="A1"><v>1</v></c></row><row r="2"><c r="B2"><f>1+1</f><v>2</v></c></row><row r="30"><c r="D30"><v>3</v></c></row>"#;
    let metadata = format!(r#"<mergeCells count="1"><mergeCell ref="A1:D1"/></mergeCells>{scale}"#);
    write_book(&a, values, &metadata, "", "", "")?;
    fs::copy(&a, &b)?;
    let (decisions, candidates) = check(&a, &b)?;
    assert_eq!(decisions[0].outcome, "capture");
    assert_eq!(decisions[0].formula_input_observations, 2);
    assert_eq!(decisions[0].color_scale_display_extent.unwrap().bottom, 31);
    assert!(candidates.iter().all(|candidate| {
        ranges::areas(&candidate.cell).unwrap().iter().all(|area| area.bottom <= 31)
    }));
    // A changed numeric input far below the merge remains within the capture plan.
    let far_value = format!(r#"{values}<row r="1000"><c r="B1000"><v>99</v></c></row>"#);
    write_book(&b, &far_value, &metadata, "", "", "")?;
    let (decisions, candidates) = check(&a, &b)?;
    assert_eq!(decisions[0].color_scale_display_extent.unwrap().bottom, 1001);
    assert!(candidates.iter().any(|candidate| {
        ranges::areas(&candidate.cell).unwrap().iter().any(|area| area.contains(1000, 2))
    }));
    // A merge outside the serialized footprint preserves the full-area fallback.
    let extended = metadata.replace("A1:D1", "A1:D1001");
    write_book(&a, values, &extended, "", "", "")?;
    write_book(&b, values, &extended, "", "", "")?;
    assert!(check(&a, &b)?.0[0].color_scale_display_extent.is_none());
    fs::remove_dir_all(root)?;
    Ok(())
}

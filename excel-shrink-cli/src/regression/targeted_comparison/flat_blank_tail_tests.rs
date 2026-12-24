use super::*;

const STYLES: &[u8] = br#"<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
<fonts count="1"><font><sz val="11"/><name val="Calibri"/></font></fonts>
<fills count="3"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill><fill><patternFill patternType="solid"><fgColor rgb="FFFFFFFF"/></patternFill></fill></fills>
<borders count="2"><border><left/><right/><top/><bottom/><diagonal/></border><border><left style="thin"/><right/><top/><bottom/><diagonal/></border></borders>
<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>
<cellXfs count="3"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="0" fontId="0" fillId="2" borderId="0" xfId="0" applyFill="1"/><xf numFmtId="0" fontId="0" fillId="0" borderId="1" xfId="0" applyBorder="1"/></cellXfs>
<cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles></styleSheet>"#;

fn worksheet(rows: &str, extra: &str) -> String {
    format!(
        r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
<sheetViews><sheetView workbookViewId="0" showGridLines="0"><selection activeCell="A1" sqref="A1"/></sheetView></sheetViews>
<sheetFormatPr defaultRowHeight="15"/>
<cols><col min="1" max="2" style="1" width="10"/><col min="3" max="16384" style="0" width="10"/></cols>
<sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>Foreground</t></is></c></row>{rows}</sheetData>{extra}</worksheet>"#
    )
}

#[test]
fn enumerates_each_background_context_without_assuming_color_equivalence() -> Result<()> {
    let xml = worksheet(
        r#"<row r="8" s="0" customFormat="1"><c r="D8" s="1"/></row><row r="12"/>"#,
        "",
    );
    let profile = inspect(xml.as_bytes(), STYLES, 1)?;
    assert_eq!(profile.retained_last_row, 2);
    assert_eq!(profile.empty_tail_rows, 2);
    assert_eq!(
        profile
            .probes
            .iter()
            .filter(|probe| probe.context == ContextKind::DefaultRow)
            .count(),
        2
    );
    assert!(profile.probes.iter().any(|probe| matches!(
        probe.context,
        ContextKind::EmptyCell { style: 1, .. }
    ) && probe.column_style == 0
        && probe.cell == "D8:D8"));
    assert!(profile
        .probes
        .iter()
        .all(|probe| Rectangle::parse(&probe.cell).is_ok()));
    Ok(())
}

#[test]
fn retains_values_typed_empty_cells_merges_and_external_foreground_bounds() -> Result<()> {
    let rows = r#"<row r="8"><c r="A8" t="s"/></row><row r="12"><c r="A12"><v>99</v></c></row><row r="30"/>"#;
    let xml = worksheet(
        rows,
        r#"<mergeCells><mergeCell ref="A15:B20"/></mergeCells>"#,
    );
    assert_eq!(inspect(xml.as_bytes(), STYLES, 1)?.retained_last_row, 21);
    assert_eq!(inspect(xml.as_bytes(), STYLES, 24)?.retained_last_row, 25);
    assert!(inspect(xml.as_bytes(), STYLES, 30).is_err());
    Ok(())
}

#[test]
fn hyperlink_footprints_remain_inside_the_retained_prefix() -> Result<()> {
    let xml = worksheet(
        r#"<row r="8"/><row r="30"/>"#,
        r#"<hyperlinks><hyperlink ref="A20:B22" location="Other!A1" display="Link"/></hyperlinks>"#,
    );
    assert_eq!(inspect(xml.as_bytes(), STYLES, 1)?.retained_last_row, 23);
    let missing_range = xml.replace("ref=\"A20:B22\"", "");
    assert!(inspect(missing_range.as_bytes(), STYLES, 1).is_err());
    Ok(())
}

#[test]
fn formulas_and_unknown_view_or_default_attributes_keep_the_fallback() {
    let formula = worksheet(
        r#"<row r="8"><c r="A8"><f>External!A1</f><v>0</v></c></row><row r="30"/>"#,
        "",
    );
    assert!(inspect(formula.as_bytes(), STYLES, 1).is_err());
    let plain = worksheet(r#"<row r="8"/><row r="30"/>"#, "");
    for changed in [
        plain.replace(
            "<sheetView workbookViewId",
            "<sheetView unknown=\"1\" workbookViewId",
        ),
        plain.replace("<sheetFormatPr ", "<sheetFormatPr thickBottom=\"1\" "),
        plain.replace("<worksheet xmlns=", "<worksheet unknown=\"1\" xmlns="),
        plain.replace("<sheetViews>", "<sheetPr unknown=\"1\"/><sheetViews>"),
    ] {
        assert!(inspect(changed.as_bytes(), STYLES, 1).is_err());
    }
}

fn package(
    extra_name: Option<&str>,
    defined_name: &str,
) -> Result<zip::ZipArchive<std::io::Cursor<Vec<u8>>>> {
    use std::io::Write;
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let worksheet = worksheet(r#"<row r="8"/><row r="30"/>"#, "");
    let workbook = format!(
        r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><definedNames>{defined_name}</definedNames></workbook>"#
    );
    for (name, bytes) in [
        ("xl/workbook.xml", workbook.as_bytes()),
        ("xl/styles.xml", STYLES),
        ("xl/worksheets/sheet1.xml", worksheet.as_bytes()),
    ] {
        writer.start_file(name, zip::write::FileOptions::default())?;
        writer.write_all(bytes)?;
    }
    if let Some(name) = extra_name {
        writer.start_file(name, zip::write::FileOptions::default())?;
        writer.write_all(b"<fixture/> ")?;
    }
    Ok(zip::ZipArchive::new(writer.finish()?)?)
}

#[test]
fn cached_external_links_do_not_create_a_formula_on_a_formula_free_sheet() -> Result<()> {
    let mut archive = package(Some("xl/externalLinks/externalLink1.xml"), "")?;
    assert_eq!(
        inspect_archive(&mut archive, "xl/worksheets/sheet1.xml", 1)?.retained_last_row,
        2
    );
    Ok(())
}

#[test]
fn only_closed_print_relationships_are_passive_in_normal_view() -> Result<()> {
    let relations = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/printerSettings" Target="../printerSettings/printerSettings7.bin"/></Relationships>"#;
    assert_eq!(
        passive_printer_relationships(relations.as_bytes())?,
        vec!["xl/printerSettings/printerSettings7.bin"]
    );
    let child_start = relations.find("<Relationship Id").unwrap();
    let child_end = relations.find("</Relationships>").unwrap();
    let duplicate = relations.replace(
        "</Relationships>",
        &format!("{}</Relationships>", &relations[child_start..child_end]),
    );
    for changed in [
        relations.replace("relationships/printerSettings", "relationships/drawing"),
        relations.replace("Target=", "TargetMode=\"External\" Target="),
        relations.replace("printerSettings7.bin", "../drawing1.xml"),
        relations.replace("<Relationship Id", "<Relationship unknown=\"1\" Id"),
        duplicate,
    ] {
        assert!(passive_printer_relationships(changed.as_bytes()).is_err());
    }
    Ok(())
}

#[test]
fn active_package_dependencies_and_executable_names_prevent_tail_qualification() -> Result<()> {
    for name in [
        "xl/vbaProject.bin",
        "xl/macrosheets/sheet1.xml",
        "xl/dialogsheets/sheet1.xml",
        "xl/queryTables/queryTable1.xml",
        "xl/connections.xml",
        "customXml/item1.xml",
        "xl/activeX/activeX1.xml",
        "xl/embeddings/oleObject1.bin",
        "xl/richData/value.xml",
        "xl/worksheets/_rels/sheet1.xml.rels",
        "xl/Styles.xml",
    ] {
        let mut archive = package(Some(name), "")?;
        assert!(
            inspect_archive(&mut archive, "xl/worksheets/sheet1.xml", 1).is_err(),
            "{name}"
        );
    }
    for name in [
        r#"<definedName name="Auto_Open">Sheet1!A1</definedName>"#,
        r#"<definedName name="Macro" xlm="1">Sheet1!A1</definedName>"#,
        r#"<definedName name="Macro" vbProcedure="1">Sheet1!A1</definedName>"#,
    ] {
        let mut archive = package(None, name)?;
        assert!(inspect_archive(&mut archive, "xl/worksheets/sheet1.xml", 1).is_err());
    }
    Ok(())
}

#[test]
fn uncertain_paint_geometry_namespace_and_objects_do_not_form_a_candidate() {
    for (rows, extra) in [
        (r#"<row r="8" s="2"/><row r="12"/>"#, ""),
        (r#"<row r="8" ht="80" customHeight="1"/><row r="12"/>"#, ""),
        (r#"<row r="8" hidden="1"/><row r="12"/>"#, ""),
        (r#"<row r="8" unknown="1"/><row r="12"/>"#, ""),
        (r#"<row r="8"><c r="D8" s="2"/></row><row r="12"/>"#, ""),
        (r#"<row r="8"><c r="D8" s="999"/></row><row r="12"/>"#, ""),
        (r#"<row r="8"><c r="XFE8"/></row><row r="12"/>"#, ""),
        (r#"<row r="8"/><row r="12"/>"#, "<drawing/>"),
        (r#"<row r="8"/><row r="12"/>"#, "<conditionalFormatting/>"),
        (
            r#"<row r="8"/><row r="12"/>"#,
            "<sheetData><drawing/></sheetData>",
        ),
    ] {
        assert!(
            inspect(worksheet(rows, extra).as_bytes(), STYLES, 1).is_err(),
            "{rows} {extra}"
        );
    }
    let plain = worksheet(r#"<row r="8"/><row r="12"/>"#, "");
    for changed in [
        plain.replace("showGridLines=\"0\"", "showGridLines=\"1\""),
        plain.replace("min=\"3\"", "min=\"2\""),
        plain.replace("<row r=\"8\"/>", "<row xmlns=\"foreign\" r=\"8\"/>"),
    ] {
        assert!(inspect(changed.as_bytes(), STYLES, 1).is_err());
    }
}

#[test]
#[ignore = "Requires hash-bound retained Microzensus XML_DIAG_LEFT and FLAT_TAIL_DIAG_OUTPUT"]
fn retained_microzensus_contexts_are_candidates_only() -> Result<()> {
    use std::path::Path;
    let input = std::env::var("XML_DIAG_LEFT")?;
    let path = Path::new(&input);
    let expected = std::env::var("XML_DIAG_LEFT_SHA256")?;
    assert_eq!(
        crate::regression::artifact_cache::hash_file(path)?,
        expected
    );
    let mut profiles = Vec::new();
    for part in [
        "xl/worksheets/sheet7.xml",
        "xl/worksheets/sheet8.xml",
        "xl/worksheets/sheet16.xml",
    ] {
        let candidate = inspect_package(path, part, 1).with_context(|| part.to_string())?;
        ensure!(
            candidate.empty_tail_rows > 500,
            "Expected the concrete large empty tail"
        );
        profiles.push((part, candidate));
    }
    assert_eq!(
        crate::regression::artifact_cache::hash_file(path)?,
        expected
    );
    let mut output = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(std::env::var("FLAT_TAIL_DIAG_OUTPUT")?)?;
    serde_json::to_writer_pretty(&mut output, &profiles)?;
    Ok(())
}

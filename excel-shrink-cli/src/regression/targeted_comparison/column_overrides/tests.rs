use super::super::{cell_stream::Writer, column_layout::ColumnLayout};
use super::*;
use crate::regression::streaming_xml;

const STYLES: &[u8] = br#"<styleSheet><cellXfs><xf numFmtId="0" applyAlignment="1"><alignment horizontal="left"/></xf><xf numFmtId="0" applyAlignment="1"><alignment horizontal="left" wrapText="1"/></xf></cellXfs></styleSheet>"#;
const SPARSE: &str =
    r#"<row r="1"><c r="A1" s="1"><v>1</v></c></row><row r="4"><c r="A4" s="1"><v>4</v></c></row>"#;
const DENSE: &str = r#"<row r="1"><c r="A1" s="1"><v>1</v></c></row><row r="2"><c r="A2" s="1"/></row><row r="3"><c r="A3" s="1"/></row><row r="4"><c r="A4" s="1"><v>4</v></c></row>"#;

fn worksheet(style: u32, rows: &str) -> String {
    format!(
        r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><cols><col min="1" max="1" width="10" style="{style}"/></cols><sheetData>{rows}</sheetData></worksheet>"#
    )
}

fn snapshot(xml: &[u8], styles: &StyleIdentity) -> Result<Snapshot> {
    let mut writer = Writer::new()?;
    streaming_xml::scan(xml, |event| writer.event_with_styles(&event, styles))?;
    let mut columns = ColumnLayout::new();
    let mut reader = Reader::<128>::new(xml)?;
    while let Some(tag) = reader.next()? {
        if tag.name == b"col" {
            columns.observe(tag, styles)?;
        }
    }
    let sheet = Sheet {
        value_namespace_supported: true,
        visual_bounds: Some(bounds()),
        cells: writer.finish()?,
        cf_columns: columns,
        ..Default::default()
    };
    Ok(Snapshot {
        sheets: [("Data".into(), sheet)].into(),
        context: "same".into(),
        layout_context: "same".into(),
        cf_context: "same".into(),
        stylesheet_editor_metadata: Vec::new(),
        sheet_names: None,
        defined_names: None,
    })
}

fn bounds() -> Rectangle {
    Rectangle {
        top: 1,
        bottom: 4,
        left: 1,
        right: 1,
    }
}

fn heights() -> Vec<HeightCheck> {
    vec![HeightCheck {
        left: "OR".into(),
        right: "SDR".into(),
        sheet: "Data".into(),
        checked_spans: vec![(1, 4)],
        unchanged_fixed_rows: 0,
        differences: Vec::new(),
        complete: true,
        height_only_row_metadata_exclusions: Vec::new(),
    }]
}

fn proof(left_xml: &str, right_xml: &str) -> Result<Option<usize>> {
    let styles = StyleIdentity::read(STYLES)?;
    assert!(styles.is_resolved());
    let left = snapshot(left_xml.as_bytes(), &styles)?;
    let right = snapshot(right_xml.as_bytes(), &styles)?;
    let Some((column, inherited, _, _)) =
        candidate_column(&left, &right, "Data", bounds(), &heights())
    else {
        return Ok(None);
    };
    prove_dense_column(
        &left.sheets["Data"],
        &right.sheets["Data"],
        right_xml.as_bytes(),
        &styles,
        STYLES,
        column,
        &inherited,
        4,
    )
    .map(|proof| proof.map(|(count, _)| count))
}

#[test]
fn explicit_dense_formats_preserve_the_sparse_column_inheritance() -> Result<()> {
    assert_eq!(proof(&worksheet(1, SPARSE), &worksheet(0, DENSE))?, Some(2));
    Ok(())
}

#[test]
fn missing_overrides_and_modified_cells_keep_capture_candidates() -> Result<()> {
    let original = worksheet(1, SPARSE);
    for changed in [
        DENSE.replace(r#"<row r="2"><c r="A2" s="1"/></row>"#, ""),
        DENSE.replace(r#"r="A2" s="1""#, r#"r="A2" s="0""#),
        DENSE.replace(r#"r="A1" s="1""#, r#"r="A1""#),
        DENSE.replace("<v>4</v>", "<v>5</v>"),
        DENSE.replace(r#"<c r="A2" s="1"/>"#, r#"<c r="A2" s="1" t="n"/>"#),
        DENSE.replace(
            r#"<c r="A2" s="1"/>"#,
            r#"<c r="A2" s="1"><f>1</f><v>1</v></c>"#,
        ),
        DENSE.replace(
            r#"<c r="A2" s="1"/>"#,
            r#"<c r="A2" s="1"/><c r="B2"><v>2</v></c>"#,
        ),
        DENSE.replace(r#"<row r="2">"#, r#"<row r="20">"#),
        DENSE.replace(
            r#"<row r="2">"#,
            r#"<row r="2" xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">"#,
        ),
    ] {
        assert_eq!(
            proof(&original, &worksheet(0, &changed))?,
            None,
            "{changed}"
        );
    }
    assert_eq!(
        proof(
            &original,
            &worksheet(0, DENSE).replace("width=\"10\"", "width=\"11\"")
        )?,
        None
    );
    Ok(())
}

#[test]
fn incomplete_native_heights_and_other_layout_risks_cannot_qualify() -> Result<()> {
    let styles = StyleIdentity::read(STYLES)?;
    let before = snapshot(worksheet(1, SPARSE).as_bytes(), &styles)?;
    let after = snapshot(worksheet(0, DENSE).as_bytes(), &styles)?;
    for (spans, complete) in [
        (vec![(1, 3)], true),
        (vec![(2, 4)], true),
        (vec![(1, 4)], false),
    ] {
        let mut checks = heights();
        checks[0].checked_spans = spans;
        checks[0].complete = complete;
        assert!(candidate_column(&before, &after, "Data", bounds(), &checks).is_none());
    }
    let mut changed_heights = heights();
    changed_heights[0].compare(
        &[super::super::heights::HeightRun {
            start_row: 1,
            end_row: 4,
            height: 15.0,
        }],
        &[super::super::heights::HeightRun {
            start_row: 1,
            end_row: 4,
            height: 16.0,
        }],
    )?;
    assert!(candidate_column(&before, &after, "Data", bounds(), &changed_heights).is_none());
    let mut changed = after.clone();
    changed.layout_context = "different font environment".into();
    assert!(candidate_column(&before, &changed, "Data", bounds(), &heights()).is_none());
    let mut changed = after.clone();
    let mut conditional = super::super::conditional_formatting::xml::Catalogue::default();
    conditional.fingerprints.push([0; 32]);
    changed.sheets.get_mut("Data").unwrap().conditional = std::sync::Arc::new(conditional);
    assert!(candidate_column(&before, &changed, "Data", bounds(), &heights()).is_none());
    let mut changed = after.clone();
    std::sync::Arc::make_mut(&mut changed.sheets.get_mut("Data").unwrap().rows).insert(
        2,
        std::sync::Arc::new([("s".into(), "row format".into())].into()),
    );
    assert!(candidate_column(&before, &changed, "Data", bounds(), &heights()).is_none());
    Ok(())
}

#[test]
fn merged_or_rich_cell_display_extents_cannot_qualify() -> Result<()> {
    let original = worksheet(1, SPARSE);
    for candidate in [
        worksheet(0, DENSE).replace(
            "</worksheet>",
            r#"<mergeCells><mergeCell ref="A1:B4"/></mergeCells></worksheet>"#,
        ),
        worksheet(0, DENSE).replace(r#"r="A2" s="1""#, r#"r="A2" s="1" vm="1""#),
    ] {
        assert_eq!(proof(&original, &candidate)?, None);
    }
    Ok(())
}

#[test]
fn residual_empty_cells_keep_row_captures_and_prior_requests() -> Result<()> {
    let styles = StyleIdentity::read(STYLES)?;
    let old_cell = r#"<c r="A1" s="1"><v>1</v></c>"#;
    let before_xml = worksheet(1, &SPARSE.replace(old_cell, r#"<c r="A1"/>"#));
    let after_xml = worksheet(0, &DENSE.replace(old_cell, r#"<c r="A1"/>"#));
    let before = snapshot(before_xml.as_bytes(), &styles)?;
    let after = snapshot(after_xml.as_bytes(), &styles)?;
    let (_, inherited, _, _) =
        candidate_column(&before, &after, "Data", bounds(), &heights()).unwrap();
    let (reconciled, uncovered) = prove_dense_column(
        &before.sheets["Data"],
        &after.sheets["Data"],
        after_xml.as_bytes(),
        &styles,
        STYLES,
        1,
        &inherited,
        4,
    )?
    .unwrap();
    assert_eq!(uncovered, [1]);
    let proofs = [(
        "Data".into(),
        Proof {
            sheet: "Data".into(),
            column: 1,
            through_row: 4,
            dense_side: "right",
            empty_cells_reconciled: reconciled,
            retained_row_spans: merge_row_spans(
                before.sheets["Data"]
                    .cells
                    .input_row_spans()?
                    .into_iter()
                    .chain(uncovered.iter().map(|&row| (row, row))),
            ),
            inherited_alignment_rows: uncovered,
            metadata_application_areas: [0, 0],
            native_height_check_index: 0,
            method: "test",
        },
    )]
    .into();
    let mut content = ContentBounds::default();
    content.include(&before);
    content.include(&after);
    let mut requested = [Candidate {
        sheet: "Data".into(),
        cell: "A4".into(),
    }]
    .into();
    let cells = super::super::xml_changes::cell_candidates(&before.content_changes(&after)?.0);
    let layout = apply_to_selection(&before, &after, &content, &proofs, cells, &mut requested);
    super::super::layout_candidates::select(&before, &layout, &content, &mut requested)?;
    let covers = |row| {
        requested.iter().any(|candidate| {
            let area = Rectangle::parse(&candidate.cell).unwrap();
            area.top <= row && area.bottom >= row && area.left <= 1 && area.right >= 1
        })
    };
    assert!(covers(1), "Uncertain inherited cell needs a capture");
    assert!(covers(4), "A prior height/other-pair request must survive");
    assert!(
        covers(3),
        "The retained input at row4 needs its neighboring-row halo"
    );
    Ok(())
}

#[test]
fn retained_band_merging_preserves_gaps_and_all_overlaps() {
    assert_eq!(
        merge_row_spans([(20, 27), (9, 13), (1, 32), (16387, 16406), (19, 27)]),
        [(1, 32), (16387, 16406)]
    );
    assert_eq!(
        merge_row_spans([(1, 1), (2, 2), (4, 6), (5, 9)]),
        [(1, 2), (4, 9)]
    );
}

#[test]
fn wrap_normalization_does_not_discard_other_format_changes() -> Result<()> {
    let styles = StyleIdentity::read(STYLES)?;
    let plain = styles.index_text(b"0")?;
    let wrapped = styles.index_text(b"1")?;
    assert_eq!(
        styles.without_wrap_identity(STYLES, plain.as_bytes())?,
        styles.without_wrap_identity(STYLES, wrapped.as_bytes())?
    );
    for changed in [
        String::from_utf8(STYLES.to_vec())?.replace("numFmtId=\"0\"", "numFmtId=\"1\""),
        String::from_utf8(STYLES.to_vec())?.replace(
            "horizontal=\"left\" wrapText",
            "horizontal=\"right\" wrapText",
        ),
    ] {
        let other = StyleIdentity::read(changed.as_bytes())?;
        let identity = other.index_text(b"1")?;
        assert_ne!(
            styles.without_wrap_identity(STYLES, plain.as_bytes())?,
            other.without_wrap_identity(changed.as_bytes(), identity.as_bytes())?
        );
    }
    let rotated = String::from_utf8(STYLES.to_vec())?
        .replace("wrapText=\"1\"", "wrapText=\"1\" textRotation=\"90\"");
    assert!(!StyleIdentity::all_format_rotations_are_zero(
        rotated.as_bytes()
    )?);
    let unknown =
        String::from_utf8(STYLES.to_vec())?.replace("wrapText=\"1\"", "wrapText=\"future\"");
    let other = StyleIdentity::read(unknown.as_bytes())?;
    assert_eq!(
        other.without_wrap_identity(unknown.as_bytes(), other.index_text(b"1")?.as_bytes())?,
        None
    );
    let font_styles = String::from_utf8(STYLES.to_vec())?
        .replace(
            "<cellXfs>",
            "<fonts><font><sz val=\"11\"/></font><font><sz val=\"22\"/></font></fonts><cellXfs>",
        )
        .replace("<xf numFmtId", "<xf fontId=\"0\" numFmtId");
    let changed_font = font_styles.replace(
        "fontId=\"0\" numFmtId=\"0\" applyAlignment=\"1\"><alignment horizontal=\"left\" wrapText",
        "fontId=\"1\" numFmtId=\"0\" applyAlignment=\"1\"><alignment horizontal=\"left\" wrapText",
    );
    let normal = StyleIdentity::read(font_styles.as_bytes())?;
    let changed = StyleIdentity::read(changed_font.as_bytes())?;
    assert_ne!(
        normal
            .without_wrap_identity(font_styles.as_bytes(), normal.index_text(b"0")?.as_bytes())?,
        changed.without_wrap_identity(
            changed_font.as_bytes(),
            changed.index_text(b"1")?.as_bytes()
        )?
    );
    Ok(())
}

#[test]
#[ignore = "requires hash-bound saved states and the completed native height report"]
fn retained_dense_dictionary_column_matches_sparse_inheritance() -> Result<()> {
    let root = std::path::PathBuf::from(std::env::var("DELTASIEVE_COLUMN_OVERRIDE_FIXTURE")?);
    let report_path = std::path::PathBuf::from(std::env::var("DELTASIEVE_COLUMN_OVERRIDE_REPORT")?);
    let report: serde_json::Value = serde_json::from_slice(&std::fs::read(report_path)?)?;
    assert_eq!(report["capture_policy"], "targeted-content-grid-v70");
    let before_path = root.join("OR-rebuilt.xlsx");
    let after_path = root.join("SDR-rebuilt.xlsx");
    let before = Snapshot::read(&before_path)?;
    let after = Snapshot::read(&after_path)?;
    let mut content = ContentBounds::default();
    content.include(&before);
    content.include(&after);
    let recorded = report["height_checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|check| {
            check["sheet"] == "Data Dictionary" && check["left"] == "OR" && check["right"] == "SDR"
        })
        .expect("Completed original/candidate dictionary heights");
    assert_eq!(recorded["complete"], true);
    assert!(recorded["differences"].as_array().unwrap().is_empty());
    let spans: Vec<(u32, u32)> = serde_json::from_value(recorded["checked_spans"].clone())?;
    let checks = [HeightCheck {
        left: "OR".into(),
        right: "SDR".into(),
        sheet: "Data Dictionary".into(),
        checked_spans: spans,
        unchanged_fixed_rows: 0,
        differences: Vec::new(),
        complete: true,
        height_only_row_metadata_exclusions: Vec::new(),
    }];
    let proofs = inspect_pair(
        &before,
        &after,
        (&before_path, &after_path),
        &content,
        &checks,
    )?;
    let a = &before.sheets["Data Dictionary"];
    let b = &after.sheets["Data Dictionary"];
    println!(
        "{}",
        serde_json::json!({"eligibility_diagnostics": {
            "defaults_equal": a.defaults == b.defaults,
            "sheet_layout_equal": a.cf_layout == b.cf_layout,
            "unmodeled_display": [a.cells.has_unmodeled_display_extent(), b.cells.has_unmodeled_display_extent()],
            "blockers": [&a.rebuild_blockers, &b.rebuild_blockers],
            "row_style_counts": [a.rows.values().filter(|v| v.contains_key("s") || v.contains_key("customFormat")).count(),
                                  b.rows.values().filter(|v| v.contains_key("s") || v.contains_key("customFormat")).count()],
            "conditional_blocks": [a.conditional.blocks.len(), b.conditional.blocks.len()],
            "single_column_change": a.cf_columns.single_style_change(&b.cf_columns, content.envelope("Data Dictionary").unwrap().right),
            "source_parts": [&a.source_part, &b.source_part],
            "native_height_spans": &checks[0].checked_spans,
        }})
    );
    println!(
        "{}",
        serde_json::json!({"proofs": proofs,
        "equal_layout_context": before.layout_context == after.layout_context,
        "equal_cf_context": before.cf_context == after.cf_context,
        "namespace_supported": [before.sheets["Data Dictionary"].value_namespace_supported,
                                  after.sheets["Data Dictionary"].value_namespace_supported]})
    );
    let proof = proofs
        .get("Data Dictionary")
        .expect("Complete dense inherited-format equivalence");
    assert!(proof.empty_cells_reconciled > 1_000_000);
    assert_eq!(proof.inherited_alignment_rows.len(), 8);
    assert_eq!(proof.metadata_application_areas, [384, 384]);
    assert_eq!(proof.retained_row_spans.len(), 64);
    let mut requested = BTreeSet::new();
    let cells = super::super::xml_changes::cell_candidates(&before.content_changes(&after)?.0);
    let layout = apply_to_selection(&before, &after, &content, &proofs, cells, &mut requested);
    super::super::layout_candidates::select(&before, &layout, &content, &mut requested)?;
    let covers = |row| {
        requested.iter().any(|candidate| {
            candidate.sheet == "Data Dictionary"
                && Rectangle::parse(&candidate.cell)
                    .is_ok_and(|area| area.top <= row && area.bottom >= row)
        })
    };
    for row in [9, 13, 19, 20, 27, 16_389, 1_032_214] {
        assert!(
            covers(row),
            "Content/merge/validation row {row} must remain captured"
        );
    }
    assert!(
        !covers(1000),
        "Proven blank gap must not restore the full-column plan"
    );
    println!(
        "{}",
        serde_json::json!({"retained_candidates": requested.len()})
    );

    Ok(())
}

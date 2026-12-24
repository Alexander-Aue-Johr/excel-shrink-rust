use super::*;

const XML: &str = include_str!("fixtures/genesis-mixed-drawing.xml");

fn changed(before: &str, after: &str) -> String {
    assert!(XML.contains(before), "Fixture anchor missing: {before}");
    XML.replacen(before, after, 1)
}

#[test]
fn quarter_turn_bounds_handle_the_actual_negative_offset_elbow() -> Result<()> {
    let bounds = quarter_turn_bounds([14_092_238, -1_038_224, 314_325, 3_362_325], 5_400_000)?;
    assert_eq!(bounds.left, 12_568_238.0 / EMUS_PER_POINT);
    assert_eq!(bounds.top, 485_776.0 / EMUS_PER_POINT);
    assert_eq!(bounds.width, 3_362_325.0 / EMUS_PER_POINT);
    assert_eq!(bounds.height, 314_325.0 / EMUS_PER_POINT);
    Ok(())
}

#[test]
fn quarter_turn_bounds_preserve_half_emu_centers_and_degenerate_lines() -> Result<()> {
    let bounds = quarter_turn_bounds([100, 200, 3, 8], 5_400_000)?;
    assert_eq!(bounds.left, 97.5 / EMUS_PER_POINT);
    assert_eq!(bounds.top, 202.5 / EMUS_PER_POINT);
    assert_eq!(bounds.width, 8.0 / EMUS_PER_POINT);
    assert_eq!(bounds.height, 3.0 / EMUS_PER_POINT);
    for rotation in [0, 5_400_000, 10_800_000, 16_200_000] {
        let line = quarter_turn_bounds([100, 200, 0, 8], rotation)?;
        assert_eq!(line.width + line.height, 8.0 / EMUS_PER_POINT);
    }
    Ok(())
}

#[test]
fn quarter_turn_bounds_reject_unsupported_rotations_and_invalid_extents() {
    for rotation in [-1, 1, 5_399_999, 21_600_000, i64::MAX] {
        assert!(quarter_turn_bounds([100, 200, 3, 8], rotation).is_err());
    }
    for extent in [
        [100, 200, -1, 8],
        [100, 200, 0, 0],
        [i64::MAX, 200, 3, 8],
        [i64::MIN, 200, 3, 8],
        [0, -100, 3, 8],
    ] {
        assert!(quarter_turn_bounds(extent, 5_400_000).is_err());
    }
}

#[test]
fn accepts_the_clipped_mixed_family_and_literal_label_changes() -> Result<()> {
    for xml in [
        XML.to_owned(),
        changed("Textfeld 2", "Clipped label"),
        changed("GENESIS-Online", "DIAGNOSE"),
    ] {
        let frames = read(xml.as_bytes())?;
        assert_eq!(frames.len(), 4);
        assert_eq!(
            frames
                .iter()
                .filter(|frame| matches!(frame.kind, FrameKind::Picture))
                .count(),
            1
        );
        assert!(frames.iter().all(|frame| frame.padding_points >= 2.0));
    }
    Ok(())
}

#[test]
fn accepts_one_cell_editing_without_changing_two_cell_geometry() -> Result<()> {
    let explicit = changed(
        "<xdr:twoCellAnchor>",
        "<xdr:twoCellAnchor editAs=\"oneCell\">",
    );
    assert_eq!(
        serde_json::to_value(read(XML.as_bytes())?)?,
        serde_json::to_value(read(explicit.as_bytes())?)?
    );
    Ok(())
}

#[test]
fn two_cell_picture_keeps_both_markers_when_editing_as_one_cell() -> Result<()> {
    let xml = XML
        .replacen("<xdr:oneCellAnchor>", "<xdr:twoCellAnchor editAs=\"oneCell\">", 1)
        .replacen("</xdr:oneCellAnchor>", "</xdr:twoCellAnchor>", 1)
        .replacen(
            "<xdr:ext cx=\"5464922\" cy=\"2990850\"/>",
            "<xdr:to><xdr:col>10</xdr:col><xdr:colOff>188072</xdr:colOff>\
             <xdr:row>11</xdr:row><xdr:rowOff>152400</xdr:rowOff></xdr:to>",
            1,
        );
    let original = read(XML.as_bytes())?;
    let frames = read(xml.as_bytes())?;
    assert_eq!(frames.len(), 4);
    assert!(matches!(frames[0].kind, FrameKind::Picture));
    // DrawingML markers are zero-based; capture bounds use Excel row/column numbers.
    assert_eq!(frames[0].anchor_last_row, 12);
    assert_eq!(frames[0].anchor_last_column, 11);
    assert_eq!(frames[0].image_relationship, original[0].image_relationship);
    assert_eq!(
        serde_json::to_value(frames[0].geometry)?,
        serde_json::to_value(original[0].geometry)?
    );
    let conflicting = xml.replacen(
        "<xdr:to>",
        "<xdr:ext cx=\"5464922\" cy=\"2990850\"/><xdr:to>",
        1,
    );
    assert!(read(conflicting.as_bytes()).is_err());
    Ok(())
}

#[test]
fn rejects_unknown_or_misplaced_anchor_editing_attributes() {
    for replacement in [
        "<xdr:twoCellAnchor editAs=\"absolute\">",
        "<xdr:twoCellAnchor editAs=\"twoCell\">",
        "<xdr:twoCellAnchor editAs=\"oneCell\" unknown=\"1\">",
        "<xdr:twoCellAnchor editAs=\"oneCell\" editAs=\"oneCell\">",
        "<xdr:twoCellAnchor xmlns:x=\"urn:unknown\" x:editAs=\"oneCell\">",
    ] {
        assert!(read(changed("<xdr:twoCellAnchor>", replacement).as_bytes()).is_err());
    }
    assert!(read(changed(
        "<xdr:oneCellAnchor>",
        "<xdr:oneCellAnchor editAs=\"oneCell\">",
    ).as_bytes()).is_err());
}

#[test]
fn rejects_geometry_and_binding_counterexamples() {
    let frames = read(XML.as_bytes()).unwrap();
    let changed_id = format!("id=\"{}\"", frames[1].shape_id);
    let duplicate_id = format!("id=\"{}\"", frames[0].shape_id);
    let mutations = [
        (
            "vertical overflow",
            "vertOverflow=\"clip\"",
            "vertOverflow=\"overflow\"",
        ),
        (
            "horizontal overflow",
            "horzOverflow=\"clip\"",
            "horzOverflow=\"overflow\"",
        ),
        ("unclosed wrapping", "wrap=\"square\"", "wrap=\"none\""),
        ("negative inset", "lIns=\"18288\"", "lIns=\"-1\""),
        ("oversize inset", "lIns=\"18288\"", "lIns=\"999999999\""),
        ("macro", "macro=\"\"", "macro=\"RunMacro\""),
        ("cell link", "textlink=\"\"", "textlink=\"Sheet1!A1\""),
        ("preset", "prst=\"upArrow\"", "prst=\"star5\""),
        ("rotation", "<a:xfrm>", "<a:xfrm rot=\"1\">"),
        ("stroke", "w=\"25400\"", "w=\"76201\""),
        ("external picture", "r:embed=\"rId1\"", "r:link=\"rId1\""),
        (
            "inconsistent picture extent",
            "cx=\"5464922\"",
            "cx=\"5464923\"",
        ),
        ("duplicate name", "name=\"Textfeld 2\"", "name=\"Grafik 1\""),
        ("duplicate ID", changed_id.as_str(), duplicate_id.as_str()),
        ("zero ID", "id=\"2\"", "id=\"0\""),
        (
            "unknown extension",
            "{AF507438-7753-43E0-B8FC-AC1667EBCBE1}",
            "{00000000-0000-0000-0000-000000000000}",
        ),
        (
            "unknown shadow field",
            "dist=\"35921\"",
            "dist=\"35921\" blurRad=\"1000\"",
        ),
        (
            "inherited effect",
            "<a:effectRef idx=\"0\">",
            "<a:effectRef idx=\"1\">",
        ),
        ("missing client data", "<xdr:clientData/>", ""),
        (
            "duplicate client data",
            "<xdr:clientData/>",
            "<xdr:clientData/><xdr:clientData/>",
        ),
        (
            "foreign object namespace",
            "<xdr:sp ",
            "<xdr:sp xmlns:xdr=\"urn:foreign\" ",
        ),
        (
            "unknown processing instruction",
            "<xdr:wsDr",
            "<?unknown work?><xdr:wsDr",
        ),
        ("field", "<a:r>", "<a:fld id=\"field\"/><a:r>"),
        (
            "hyperlink",
            "</a:rPr>",
            "<a:hlinkClick r:id=\"rId9\"/></a:rPr>",
        ),
        (
            "active effect",
            "<a:effectLst/>",
            "<a:effectLst><a:glow rad=\"12700\"/></a:effectLst>",
        ),
    ];
    assert_eq!(mutations.len(), 25);
    for (label, before, after) in mutations {
        let xml = changed(before, after);
        assert!(read(xml.as_bytes()).is_err(), "Accepted {label}");
        let explicit = xml.replacen(
            "<xdr:twoCellAnchor>",
            "<xdr:twoCellAnchor editAs=\"oneCell\">",
            1,
        );
        assert!(read(explicit.as_bytes()).is_err(), "Accepted edited anchor: {label}");
    }
}

#[test]
fn rejects_autofit_and_out_of_range_cell_markers() {
    let start = XML.find("<a:bodyPr ").unwrap();
    let end = XML[start..].find("/>").unwrap() + start;
    let autofit = format!(
        "{}><a:spAutoFit/></a:bodyPr>{}",
        &XML[..end],
        &XML[end + 2..]
    );
    assert!(read(autofit.as_bytes()).is_err());
    for (tag, bad) in [("col", "16384"), ("row", "1048576")] {
        let prefix = format!("<xdr:{tag}>");
        let start = XML.find(&prefix).unwrap() + prefix.len();
        let end = XML[start..].find('<').unwrap() + start;
        let altered = format!("{}{}{}", &XML[..start], bad, &XML[end..]);
        assert!(read(altered.as_bytes()).is_err(), "Out-of-range {tag}");
    }
}

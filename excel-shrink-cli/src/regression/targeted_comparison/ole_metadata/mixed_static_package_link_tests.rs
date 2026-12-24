use super::*;
use std::{collections::BTreeMap, fs, io::Write};

fn fixture_parts() -> Result<BTreeMap<String, Vec<u8>>> {
    let worksheet = format!(
        r#"<worksheet xmlns="{SHEET}" xmlns:r="{OFFICE_REL}">
        <sheetData><row r="56"><c r="J56"><v>1</v></c></row></sheetData>
        <hyperlinks><hyperlink ref="J56" r:id="link"/></hyperlinks>
        <drawing r:id="drawing"/></worksheet>"#
    );
    let worksheet_relationships = format!(
        r#"<Relationships xmlns="{PACKAGE_REL}">
        <Relationship Id="drawing" Type="{OFFICE_REL}/drawing" Target="../drawings/drawing1.xml"/>
        <Relationship Id="link" Type="{OFFICE_REL}/hyperlink" Target="https://example.org/source" TargetMode="External"/>
        </Relationships>"#
    );
    let workbook_relationships = format!(
        r#"<Relationships xmlns="{PACKAGE_REL}">
        <Relationship Id="sheet" Type="{OFFICE_REL}/worksheet" Target="worksheets/sheet1.xml"/>
        <Relationship Id="theme" Type="{OFFICE_REL}/theme" Target="theme/theme1.xml"/>
        </Relationships>"#
    );
    let image_relationships = format!(
        r#"<Relationships xmlns="{PACKAGE_REL}">
        <Relationship Id="rId1" Type="{OFFICE_REL}/image" Target="../media/image1.jpeg"/>
        </Relationships>"#
    );
    let theme = format!(
        r#"<a:theme xmlns:a="{DRAWING}"><a:themeElements/>
        <a:objectDefaults/><a:extraClrSchemeLst/></a:theme>"#
    );
    let mut image = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(1, 1).write_to(&mut image, image::ImageFormat::Jpeg)?;
    Ok(BTreeMap::from([
        (
            "xl/workbook.xml".into(),
            br#"<workbook><sheets><sheet name="Data" r:id="sheet"/></sheets></workbook>"#.to_vec(),
        ),
        (
            "xl/_rels/workbook.xml.rels".into(),
            workbook_relationships.into_bytes(),
        ),
        ("xl/worksheets/sheet1.xml".into(), worksheet.into_bytes()),
        (
            "xl/worksheets/_rels/sheet1.xml.rels".into(),
            worksheet_relationships.into_bytes(),
        ),
        (
            "xl/drawings/drawing1.xml".into(),
            include_bytes!("fixtures/genesis-mixed-drawing.xml").to_vec(),
        ),
        (
            "xl/drawings/_rels/drawing1.xml.rels".into(),
            image_relationships.into_bytes(),
        ),
        ("xl/theme/theme1.xml".into(), theme.into_bytes()),
        ("xl/media/image1.jpeg".into(), image.into_inner()),
    ]))
}

fn inspect(parts: BTreeMap<String, Vec<u8>>) -> Result<Vec<mixed_static_frames::Frame>> {
    let directory =
        std::env::temp_dir().join(format!("mixed-static-links-{}", uuid::Uuid::new_v4()));
    fs::create_dir(&directory)?;
    let path = directory.join("metadata.xlsx");
    let mut archive = zip::ZipWriter::new(File::create(&path)?);
    for (name, bytes) in parts {
        archive.start_file(name, zip::write::FileOptions::default())?;
        archive.write_all(&bytes)?;
    }
    archive.finish()?;
    let result = read(&path, "Data");
    fs::remove_dir_all(&directory)?;
    result
}

fn replace(parts: &mut BTreeMap<String, Vec<u8>>, part: &str, before: &str, after: &str) {
    let bytes = parts.get_mut(part).unwrap();
    let original = std::str::from_utf8(bytes).unwrap();
    assert!(original.contains(before), "Mutation did not match {part}");
    *bytes = original.replacen(before, after, 1).into_bytes();
}

fn themed_parts() -> Result<BTreeMap<String, Vec<u8>>> {
    let mut parts = fixture_parts()?;
    parts.insert(
        "xl/drawings/drawing1.xml".into(),
        include_bytes!("fixtures/heat-pump-themed-drawing.xml").to_vec(),
    );
    parts.insert(
        "xl/theme/theme1.xml".into(),
        include_bytes!("fixtures/heat-pump-theme.xml").to_vec(),
    );
    parts.insert(
        "xl/drawings/_rels/drawing1.xml.rels".into(),
        format!(r#"<Relationships xmlns="{PACKAGE_REL}"/>"#).into_bytes(),
    );
    parts.remove("xl/media/image1.jpeg");
    Ok(parts)
}

#[test]
fn complete_themed_package_preserves_all_twenty_four_objects() -> Result<()> {
    let frames = inspect(themed_parts()?)?;
    assert_eq!(frames.len(), 24);
    assert!(frames
        .iter()
        .all(|frame| frame.image_relationship.is_none()));
    Ok(())
}

#[test]
fn themed_defaults_effects_and_unmatched_relationships_retain_fallback() -> Result<()> {
    for (part, before, after) in [
        (
            "xl/theme/theme1.xml",
            "<a:objectDefaults/>",
            "<a:objectDefaults><a:spDef/></a:objectDefaults>",
        ),
        (
            "xl/drawings/drawing1.xml",
            "<a:effectRef idx=\"1\">",
            "<a:effectRef idx=\"3\">",
        ),
        (
            "xl/worksheets/_rels/sheet1.xml.rels",
            "https://example.org/source",
            "file:///C:/source.xlsx",
        ),
    ] {
        let mut parts = themed_parts()?;
        replace(&mut parts, part, before, after);
        assert!(inspect(parts).is_err(), "Accepted {after}");
    }
    let mut unmatched = themed_parts()?;
    unmatched.insert("xl/drawings/_rels/drawing1.xml.rels".into(),
        format!(r#"<Relationships xmlns="{PACKAGE_REL}"><Relationship Id="extra" Type="{OFFICE_REL}/image" Target="../media/extra.jpeg"/></Relationships>"#).into_bytes());
    assert!(inspect(unmatched).is_err());
    Ok(())
}

#[test]
fn passive_populated_cell_links_do_not_hide_or_change_drawing_frames() -> Result<()> {
    let with_link = inspect(fixture_parts()?)?;
    assert_eq!(with_link.len(), 4);
    let mut no_link = fixture_parts()?;
    replace(
        &mut no_link,
        "xl/worksheets/sheet1.xml",
        r#"<hyperlinks><hyperlink ref="J56" r:id="link"/></hyperlinks>"#,
        "",
    );
    replace(
        &mut no_link,
        "xl/worksheets/_rels/sheet1.xml.rels",
        &format!(
            r#"<Relationship Id="link" Type="{OFFICE_REL}/hyperlink" Target="https://example.org/source" TargetMode="External"/>"#
        ),
        "",
    );
    assert_eq!(
        serde_json::to_value(with_link)?,
        serde_json::to_value(inspect(no_link)?)?
    );
    Ok(())
}

#[test]
fn unresolved_active_or_empty_cell_links_keep_the_package_unqualified() -> Result<()> {
    for (part, before, after) in [
        (
            "xl/worksheets/_rels/sheet1.xml.rels",
            "https://example.org/source",
            "file:///C:/source.xlsx",
        ),
        (
            "xl/worksheets/_rels/sheet1.xml.rels",
            "https://example.org/source",
            "javascript:RunMacro()",
        ),
        (
            "xl/worksheets/_rels/sheet1.xml.rels",
            "TargetMode=\"External\"",
            "TargetMode=\"Internal\"",
        ),
        (
            "xl/worksheets/sheet1.xml",
            "r:id=\"link\"",
            "r:id=\"missing\"",
        ),
        ("xl/worksheets/sheet1.xml", "<v>1</v>", ""),
        ("xl/worksheets/sheet1.xml", "ref=\"J56\"", "ref=\"J56:K56\""),
        ("xl/worksheets/sheet1.xml", "ref=\"J56\"", "ref=\"K56\""),
        (
            "xl/worksheets/sheet1.xml",
            "<hyperlink ref=",
            "<hyperlink unknown=\"1\" ref=",
        ),
        (
            "xl/worksheets/sheet1.xml",
            "</worksheet>",
            "<controls/></worksheet>",
        ),
        (
            "xl/drawings/drawing1.xml",
            "vertOverflow=\"clip\"",
            "vertOverflow=\"overflow\"",
        ),
    ] {
        let mut parts = fixture_parts()?;
        replace(&mut parts, part, before, after);
        assert!(inspect(parts).is_err(), "Accepted {after}");
    }
    let mut extra = fixture_parts()?;
    replace(
        &mut extra,
        "xl/worksheets/_rels/sheet1.xml.rels",
        "</Relationships>",
        &format!(
            r#"<Relationship Id="unmatched" Type="{OFFICE_REL}/hyperlink" Target="https://example.org/other" TargetMode="External"/></Relationships>"#
        ),
    );
    assert!(inspect(extra).is_err());
    Ok(())
}

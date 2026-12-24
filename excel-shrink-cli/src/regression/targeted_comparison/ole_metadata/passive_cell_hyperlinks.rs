//! Close passive cell links without treating them as drawing objects.
//!
//! This qualifies object inventory only. Cell contents, formatting, layout and
//! metadata changes retain their ordinary comparison obligations. Link activation
//! and tooltip interaction are outside worksheet grid captures.
use super::{namespaces::Namespaces, Relationship};
use crate::regression::{
    streaming_xml::{self, Event},
    xml_views::{Attributes, Kind},
};
use anyhow::{ensure, Context, Result};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::Read,
};
use zip::ZipArchive;

const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const OFFICE_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PACKAGE_REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const REVISION: &str = "http://schemas.microsoft.com/office/spreadsheetml/2014/revision";
const MAX_LINKS: usize = 4096;

pub(super) fn read(
    archive: &mut ZipArchive<File>,
    part: &str,
    relationships: &BTreeMap<String, Relationship>,
) -> Result<BTreeSet<String>> {
    let ids = web_link_relationships(relationships)?;
    if ids.is_empty() {
        return Ok(ids);
    }
    let cells = hyperlink_cells(archive.by_name(part)?, &ids)?;
    require_populated_cells(archive.by_name(part)?, &cells)?;
    Ok(ids)
}

fn web_link_relationships(
    relationships: &BTreeMap<String, Relationship>,
) -> Result<BTreeSet<String>> {
    let mut ids = BTreeSet::new();
    for (id, relation) in relationships {
        if relation.kind != format!("{OFFICE_REL}/hyperlink") {
            continue;
        }
        ensure!(
            relation.external
                && relation.element_namespace.as_deref() == Some(PACKAGE_REL)
                && (relation.target.starts_with("https://")
                    || relation.target.starts_with("http://"))
                && !relation.target.bytes().any(|byte| byte.is_ascii_control()),
            "Hyperlink relationship is outside the passive web-link family"
        );
        ids.insert(id.clone());
    }
    ensure!(
        ids.len() <= MAX_LINKS,
        "Too many passive hyperlink relationships"
    );
    Ok(ids)
}

fn hyperlink_cells(input: impl Read, ids: &BTreeSet<String>) -> Result<BTreeSet<String>> {
    let mut namespaces = Namespaces::default();
    let mut inside = false;
    let mut containers = 0;
    let mut cells = BTreeSet::new();
    let mut referenced = BTreeSet::new();
    streaming_xml::scan(input, |event| {
        let tag = match event {
            Event::Tag(tag) => tag,
            Event::Text(bytes) | Event::Cdata(bytes) => {
                ensure!(
                    !inside || bytes.iter().all(u8::is_ascii_whitespace),
                    "Text inside passive hyperlink metadata"
                );
                return Ok(());
            }
        };
        namespaces.observe(tag)?;
        if tag.local() == b"hyperlinks" {
            ensure!(
                tag.depth == 1 && namespaces.element(tag.name)?.as_deref() == Some(MAIN),
                "Unknown hyperlink container"
            );
            if tag.kind == Kind::End {
                inside = false;
                return Ok(());
            }
            containers += 1;
            ensure!(containers == 1, "Duplicate hyperlink container");
            for attribute in Attributes::new(tag.attrs) {
                let (name, _) = attribute?;
                ensure!(
                    is_namespace_declaration(name),
                    "Unknown hyperlink container attribute"
                );
            }
            inside = tag.kind == Kind::Start;
            return Ok(());
        }
        if !inside {
            return Ok(());
        }
        ensure!(
            tag.local() == b"hyperlink"
                && tag.depth == 2
                && tag.kind == Kind::Empty
                && namespaces.element(tag.name)?.as_deref() == Some(MAIN),
            "Unknown passive hyperlink metadata"
        );
        let mut reference = None;
        let mut relationship = None;
        let mut revision = false;
        let mut attributes = BTreeSet::new();
        for attribute in Attributes::new(tag.attrs) {
            let (name, value) = attribute?;
            if is_namespace_declaration(name) {
                continue;
            }
            ensure!(
                attributes.insert(name.to_vec()),
                "Duplicate hyperlink attribute"
            );
            let value = super::decode_attr(value)?;
            match name {
                b"ref" => reference = Some(value),
                b"display" | b"tooltip" | b"location" => {}
                _ => {
                    let local = name.rsplit(|byte| *byte == b':').next().unwrap_or(name);
                    match (local, namespaces.element(name)?.as_deref()) {
                        (b"id", Some(OFFICE_REL)) if relationship.is_none() => {
                            relationship = Some(value);
                        }
                        (b"uid", Some(REVISION)) if !revision && is_guid(&value) => {
                            revision = true;
                        }
                        _ => anyhow::bail!("Unknown passive hyperlink attribute"),
                    }
                }
            }
        }
        let reference = reference.context("Hyperlink cell reference missing")?;
        let area = super::super::content_bounds::Rectangle::parse(&reference)?;
        ensure!(
            !reference.contains(':')
                && area.top == area.bottom
                && area.left == area.right
                && area.top > 0
                && area.bottom <= 1_048_576
                && area.left > 0
                && area.right <= 16_384
                && cells.insert(reference)
                && cells.len() <= MAX_LINKS,
            "Ambiguous or excessive hyperlink cell references"
        );
        if let Some(id) = relationship {
            ensure!(
                ids.contains(&id),
                "Unresolved passive hyperlink relationship"
            );
            referenced.insert(id);
        }
        Ok(())
    })?;
    ensure!(
        referenced == *ids,
        "Unbound passive hyperlink relationships"
    );
    Ok(cells)
}

fn require_populated_cells(input: impl Read, wanted: &BTreeSet<String>) -> Result<()> {
    let mut namespaces = Namespaces::default();
    let mut current = None;
    let mut value_depth = None;
    let mut populated = BTreeSet::new();
    let mut inside_sheet_data = false;
    streaming_xml::scan(input, |event| {
        match event {
            Event::Tag(tag) => {
                namespaces.observe(tag)?;
                if tag.local() == b"sheetData" && tag.depth == 1 {
                    inside_sheet_data = tag.kind == Kind::Start
                        && namespaces.element(tag.name)?.as_deref() == Some(MAIN);
                    current = None;
                    value_depth = None;
                }
                if tag.local() == b"row" && tag.depth == 2 && tag.kind == Kind::End {
                    current = None;
                    value_depth = None;
                }
                if inside_sheet_data && tag.local() == b"c" && tag.depth == 3 {
                    current = None;
                    value_depth = None;
                    if tag.kind == Kind::Start
                        && namespaces.element(tag.name)?.as_deref() == Some(MAIN)
                    {
                        if let Some(reference) = tag.attr(b"r")? {
                            let reference = super::decode_attr(reference)?;
                            if wanted.contains(&reference) {
                                current = Some(reference);
                            }
                        }
                    }
                }
                if let Some(reference) = &current {
                    if namespaces.element(tag.name)?.as_deref() == Some(MAIN) {
                        match (tag.local(), tag.kind) {
                            (b"f", Kind::Start | Kind::Empty) if tag.depth == 4 => {
                                populated.insert(reference.clone());
                            }
                            (b"v" | b"t", Kind::Start) => value_depth = Some(tag.depth),
                            (_, Kind::End) if value_depth == Some(tag.depth) => {
                                value_depth = None;
                            }
                            _ => {}
                        }
                    }
                }
            }
            Event::Text(bytes) | Event::Cdata(bytes) => {
                if !bytes.is_empty() && value_depth.is_some() {
                    if let Some(reference) = &current {
                        populated.insert(reference.clone());
                    }
                }
            }
        }
        Ok(())
    })?;
    ensure!(
        populated == *wanted,
        "Passive hyperlink does not reference a populated serialized cell"
    );
    Ok(())
}

fn is_namespace_declaration(name: &[u8]) -> bool {
    name == b"xmlns" || name.starts_with(b"xmlns:")
}

fn is_guid(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 38
        && bytes[0] == b'{'
        && bytes[37] == b'}'
        && (1..37).all(|index| {
            if matches!(index, 9 | 14 | 19 | 24) {
                bytes[index] == b'-'
            } else {
                bytes[index].is_ascii_hexdigit()
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn worksheet(cells: &str, links: &str) -> String {
        format!(
            r#"<worksheet xmlns="{MAIN}" xmlns:r="{OFFICE_REL}" xmlns:xr="{REVISION}"><sheetData><row r="1">{cells}</row></sheetData><hyperlinks>{links}</hyperlinks></worksheet>"#
        )
    }

    fn populated() -> &'static str {
        r#"<c r="A1" t="s"><v>0</v></c>"#
    }

    fn ids() -> BTreeSet<String> {
        ["rId1".into()].into()
    }

    #[test]
    fn display_tooltip_location_and_revision_keep_populated_cell_coverage() -> Result<()> {
        let links = r#"<hyperlink ref="A1" r:id="rId1" display="Different display" tooltip="A tooltip" location="Sheet1!A1" xr:uid="{00000000-0001-0000-0F00-000000000000}"/>"#;
        let xml = worksheet(populated(), links);
        let cells = hyperlink_cells(xml.as_bytes(), &ids())?;
        assert_eq!(cells, ["A1".into()].into());
        require_populated_cells(xml.as_bytes(), &cells)?;
        Ok(())
    }

    #[test]
    fn local_and_display_only_links_still_require_their_cells() -> Result<()> {
        let cells = concat!(
            r#"<c r="A1"><v>7</v></c>"#,
            r#"<c r="A2" t="inlineStr"><is><t>Stored</t></is></c>"#,
            r#"<c r="A3"><f>1+1</f><v>2</v></c>"#
        );
        let links = concat!(
            r#"<hyperlink ref="A1" r:id="rId1"/>"#,
            r#"<hyperlink ref="A2" location="Sheet1!A1" display="Local"/>"#,
            r#"<hyperlink ref="A3" display="Display only"/>"#
        );
        let xml = worksheet(cells, links);
        let refs = hyperlink_cells(xml.as_bytes(), &ids())?;
        assert_eq!(refs.len(), 3);
        require_populated_cells(xml.as_bytes(), &refs)?;
        Ok(())
    }

    #[test]
    fn ranges_duplicate_cells_and_unbound_relationships_are_rejected() {
        for links in [
            r#"<hyperlink ref="A1:B2" r:id="rId1"/>"#,
            r#"<hyperlink ref="A1" r:id="rId1"/><hyperlink ref="A1"/>"#,
            r#"<hyperlink ref="A1" r:id="other"/>"#,
            r#"<hyperlink ref="A1" display="No bound ID"/>"#,
        ] {
            assert!(hyperlink_cells(worksheet(populated(), links).as_bytes(), &ids()).is_err());
        }
    }

    #[test]
    fn unfamiliar_markup_and_spoofed_attribute_namespaces_are_rejected() {
        for links in [
            r#"<hyperlink ref="A1" r:id="rId1" future="1"/>"#,
            r#"<hyperlink ref="A1" r:id="rId1" xr:uid="invalid"/>"#,
            r#"<hyperlink xmlns:r="foreign" ref="A1" r:id="rId1"/>"#,
            r#"<hyperlink xmlns:f="foreign" ref="A1" r:id="rId1" f:uid="ignored"/>"#,
            r#"<hyperlink xmlns:f="http://schemas.openxmlformats.org/officeDocument/2006/relationships" ref="A1" r:id="rId1" f:id="rId1"/>"#,
            r#"<hyperlink ref="A1" r:id="rId1"><extra/></hyperlink>"#,
        ] {
            assert!(hyperlink_cells(worksheet(populated(), links).as_bytes(), &ids()).is_err());
        }
    }

    #[test]
    fn empty_missing_and_foreign_cells_do_not_supply_content() {
        let wanted = ["A1".into()].into();
        for cells in [
            r#"<c r="A1"/>"#,
            r#"<c r="A1"><v/></c>"#,
            r#"<c r="A2"><v>1</v></c>"#,
            r#"<c xmlns="foreign" r="A1"><v>1</v></c>"#,
        ] {
            assert!(require_populated_cells(worksheet(cells, "").as_bytes(), &wanted).is_err());
        }
        let spoof = format!(
            r#"<worksheet xmlns="{MAIN}"><future><row><c r="A1"><v>1</v></c></row></future></worksheet>"#
        );
        assert!(require_populated_cells(spoof.as_bytes(), &wanted).is_err());
    }

    #[test]
    fn only_external_web_relationships_in_the_package_namespace_qualify() -> Result<()> {
        let relation = |target: &str, external: bool, namespace: &str| Relationship {
            element_namespace: Some(namespace.into()),
            kind: format!("{OFFICE_REL}/hyperlink"),
            target: target.into(),
            external,
            bytes: None,
            sha256: None,
        };
        let relationships = [(
            "rId1".into(),
            relation("https://example.invalid/", true, PACKAGE_REL),
        )]
        .into();
        assert_eq!(web_link_relationships(&relationships)?, ids());
        for value in [
            relation("file:///C:/test.xlsx", true, PACKAGE_REL),
            relation("https://example.invalid/", false, PACKAGE_REL),
            relation("https://example.invalid/", true, "foreign"),
            relation("https://example.invalid/\n", true, PACKAGE_REL),
        ] {
            assert!(web_link_relationships(&[("rId1".into(), value)].into()).is_err());
        }
        Ok(())
    }
}

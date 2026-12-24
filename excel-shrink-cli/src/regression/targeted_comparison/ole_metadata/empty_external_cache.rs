//! Read only empty external-workbook caches; never resolve their external paths.
//!
//! This reader does not authorize a package, a macro action, or a capture waiver.
//! The caller must separately close the relationship graph and native objects.
use super::{attributes, namespaces::Namespaces};
use crate::regression::{
    streaming_xml::{self, Event},
    xml_views::Kind,
};
use anyhow::{ensure, Context, Result};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const OFFICE_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const COMPATIBILITY: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";
const MAX_BYTES: usize = 64 * 1024;
const MAX_SHEETS: usize = 512;

#[derive(Debug, Serialize)]
pub(super) struct Cache {
    pub relationship_id: String,
    pub sheet_names: Vec<String>,
    pub defined_names: BTreeSet<String>,
    pub sheets: Vec<EmptySheet>,
}

#[derive(Debug, Serialize)]
pub(super) struct EmptySheet {
    pub sheet_id: u32,
    pub refresh_error: Option<bool>,
}

pub(super) fn read(bytes: &[u8]) -> Result<Cache> {
    ensure!(bytes.len() <= MAX_BYTES, "External cache exceeds byte budget");
    super::super::shared_string_append::require_known_processing_instructions(bytes)?;
    let mut namespace = Namespaces::default();
    let mut path = Vec::<String>::new();
    let mut cache = Cache {
        relationship_id: String::new(),
        sheet_names: Vec::new(),
        defined_names: BTreeSet::new(),
        sheets: Vec::new(),
    };
    let mut root_seen = false;
    let mut book_seen = false;
    let mut names_seen = false;
    let mut defined_seen = false;
    let mut data_seen = false;
    let mut tokens = 0;
    let mut unique_names = BTreeSet::new();

    streaming_xml::scan(bytes, |event| {
        match event {
            Event::Tag(tag) => {
                tokens += 1;
                ensure!(tokens <= 4096 && tag.depth <= 3, "External cache exceeds structure budget");
                namespace.observe(tag)?;
                if tag.kind == Kind::End {
                    ensure!(path.last().is_some_and(|name| name.as_bytes() == tag.name),
                        "Unbalanced external cache");
                    path.pop();
                    return Ok(());
                }
                ensure!(namespace.element(tag.name)?.as_deref() == Some(MAIN),
                    "Unknown external cache namespace");
                ensure!(tag.depth == path.len(), "Unexpected external cache depth");
                path.push(std::str::from_utf8(tag.name)?.to_owned());
                let local_path: Vec<_> = path.iter()
                    .map(|name| name.rsplit(':').next().unwrap())
                    .collect();
                let attrs: BTreeMap<_, _> = attributes(tag.attrs)?.into_iter()
                    .filter(|(name, _)| name != "xmlns" && !name.starts_with("xmlns:"))
                    .collect();
                match local_path.as_slice() {
                    ["externalLink"] => {
                        ensure!(!root_seen && tag.kind == Kind::Start,
                            "Missing or repeated external cache root");
                        root_seen = true;
                        ensure!(attrs.is_empty() || (attrs.len() == 1
                            && attrs.get("mc:Ignorable").map(String::as_str) == Some("x14 xxl21")
                            && namespace.element(b"mc:Ignorable")?.as_deref() == Some(COMPATIBILITY)),
                            "Unknown external cache root attribute");
                    }
                    ["externalLink", "externalBook"] => {
                        ensure!(!book_seen && tag.kind == Kind::Start && attrs.len() == 1,
                            "Unknown or repeated external workbook cache");
                        ensure!(namespace.element(b"r:id")?.as_deref() == Some(OFFICE_REL),
                            "Unknown external workbook relationship namespace");
                        let id = attrs.get("r:id").context("External workbook relationship missing")?;
                        ensure!(identifier(id), "Invalid external workbook relationship ID");
                        cache.relationship_id = id.clone();
                        book_seen = true;
                    }
                    ["externalLink", "externalBook", "sheetNames"] => {
                        ensure!(!names_seen && !defined_seen && !data_seen
                            && tag.kind == Kind::Start && attrs.is_empty(),
                            "Unknown or reordered external sheet-name catalogue");
                        names_seen = true;
                    }
                    ["externalLink", "externalBook", "sheetNames", "sheetName"] => {
                        ensure!(tag.kind == Kind::Empty && attrs.len() == 1,
                            "Unknown external sheet-name record");
                        let name = attrs.get("val").context("External sheet name missing")?;
                        ensure!(!name.is_empty() && name.len() <= 256
                            && cache.sheet_names.len() < MAX_SHEETS
                            && unique_names.insert(name.to_lowercase()),
                            "Empty, ambiguous or excessive external sheet names");
                        cache.sheet_names.push(name.clone());
                    }
                    ["externalLink", "externalBook", "definedNames"] => {
                        ensure!(names_seen && !defined_seen && !data_seen
                            && tag.kind == Kind::Start && attrs.is_empty(),
                            "Unknown or reordered external defined names");
                        defined_seen = true;
                    }
                    ["externalLink", "externalBook", "definedNames", "definedName"] => {
                        ensure!(tag.kind == Kind::Empty && attrs.len() == 1,
                            "External defined-name formulas are outside the empty cache family");
                        let name = attrs.get("name").context("External defined name missing")?;
                        ensure!(identifier(name) && cache.defined_names.len() < 64
                            && cache.defined_names.insert(name.clone()),
                            "Unknown or ambiguous external defined-name label");
                    }
                    ["externalLink", "externalBook", "sheetDataSet"] => {
                        ensure!(names_seen && !data_seen && !cache.sheet_names.is_empty()
                            && tag.kind == Kind::Start && attrs.is_empty(),
                            "Unknown or repeated external cache data set");
                        data_seen = true;
                    }
                    ["externalLink", "externalBook", "sheetDataSet", "sheetData"] => {
                        ensure!(tag.kind == Kind::Empty
                            && attrs.keys().all(|key| matches!(key.as_str(), "sheetId" | "refreshError")),
                            "Nonempty or unknown external sheet cache");
                        let id: u32 = attrs.get("sheetId").context("External cache sheet ID missing")?.parse()?;
                        ensure!(id as usize == cache.sheets.len()
                            && (id as usize) < cache.sheet_names.len(),
                            "Ambiguous or out-of-range external sheet cache index");
                        let refresh_error = match attrs.get("refreshError").map(String::as_str) {
                            None => None,
                            Some("0") => Some(false),
                            Some("1") => Some(true),
                            _ => anyhow::bail!("Unknown external refresh-error flag"),
                        };
                        cache.sheets.push(EmptySheet { sheet_id: id, refresh_error });
                    }
                    _ => anyhow::bail!("External cache contains an unsupported element"),
                }
                if tag.kind == Kind::Empty {
                    path.pop();
                }
            }
            Event::Text(text) => ensure!(text.iter().all(u8::is_ascii_whitespace),
                "Empty external cache contains text or formula content"),
            Event::Cdata(_) => anyhow::bail!("External cache CDATA is unsupported"),
        }
        Ok(())
    })?;
    ensure!(path.is_empty() && root_seen && book_seen && names_seen && data_seen
        && !cache.sheet_names.is_empty() && cache.sheets.len() == cache.sheet_names.len(),
        "Incomplete empty external workbook cache");
    Ok(cache)
}

fn identifier(value: &str) -> bool {
    let mut bytes = value.bytes();
    value.len() <= 128
        && bytes.next().is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: &str = include_str!("fixtures/power-east-empty-external-cache-1.xml");
    const SECOND: &str = include_str!("fixtures/power-east-empty-external-cache-2.xml");
    const THIRD: &str = include_str!("fixtures/power-east-empty-external-cache-3.xml");

    #[test]
    fn actual_empty_caches_preserve_labels_indices_and_refresh_failures() -> Result<()> {
        let first = read(FIRST.as_bytes())?;
        assert_eq!(first.sheet_names.len(), 31);
        assert!(first.defined_names.is_empty());
        assert!(first.sheets.iter().all(|sheet| sheet.refresh_error == Some(true)));
        let second = read(SECOND.as_bytes())?;
        assert_eq!(second.sheet_names.len(), 31);
        assert_eq!(second.defined_names, BTreeSet::from(["Button23_Click".into()]));
        let third = read(THIRD.as_bytes())?;
        assert_eq!(third.sheet_names, ["Sheet1", "websave"]);
        assert_eq!(third.defined_names, BTreeSet::from(["PublishPowerEastPL".into()]));
        assert_eq!(third.sheets[0].refresh_error, None);
        assert_eq!(third.sheets[1].refresh_error, Some(true));
        Ok(())
    }

    #[test]
    fn formulas_data_actions_and_unknown_metadata_do_not_cross_the_family() {
        for changed in [
            THIRD.replace("externalBook", "ddeLink"),
            THIRD.replace("externalBook", "oleLink"),
            THIRD.replace("name=\"PublishPowerEastPL\"", "name=\"PublishPowerEastPL\" refersTo=\"A1\""),
            THIRD.replace("<sheetData sheetId=\"0\"/>", "<sheetData sheetId=\"0\"><row r=\"1\"/></sheetData>"),
            THIRD.replace("sheetId=\"0\"", "sheetId=\"99\""),
            THIRD.replace("val=\"websave\"", "val=\"Sheet1\""),
            THIRD.replace("refreshError=\"1\"", "refreshError=\"maybe\""),
            THIRD.replace("r:id=\"rId1\"", "r:id=\"rId1\" extra=\"1\""),
            THIRD.replace("<sheetNames>", "<sheetNames>unexpected"),
            THIRD.replace("<definedName name=\"PublishPowerEastPL\"/>",
                "<definedName name=\"PublishPowerEastPL\">A1</definedName>"),
            THIRD.replace(MAIN, "urn:foreign-workbook"),
            THIRD.replace("</sheetDataSet>", "<![CDATA[ ]]></sheetDataSet>"),
        ] {
            assert_ne!(changed, THIRD, "Mutation did not match the retained fixture");
            assert!(read(changed.as_bytes()).is_err());
        }
        assert!(read(&vec![b' '; MAX_BYTES + 1]).is_err());
    }
}

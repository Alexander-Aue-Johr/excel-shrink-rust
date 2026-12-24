//! Close non-cell worksheet consumers before considering an SST-only layout cause.
//!
//! Ordinary data is checked independently by references.rs. Controls, legacy
//! objects, CF extensions and unknown metadata retain the conservative fallback.
//! Accepting columns or defaults here does not waive their own layout comparison.

use super::super::ole_metadata::namespaces::Namespaces;
use crate::regression::{
    streaming_xml::{self, Event},
    xml_views::{Attributes, Kind, Tag},
};
use anyhow::{ensure, Context, Result};
use std::collections::BTreeSet;

const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";
const AC: &str = "http://schemas.microsoft.com/office/spreadsheetml/2009/9/ac";
const XR: &str = "http://schemas.microsoft.com/office/spreadsheetml/2014/revision";

pub(super) fn inspect(bytes: &[u8]) -> Result<Option<String>> {
    super::require_known_processing_instructions(bytes)?;
    ensure!(
        bytes.len() <= 32 * 1024 * 1024,
        "Worksheet metadata budget exceeded"
    );
    let mut namespaces = Namespaces::default();
    let mut parents: Vec<String> = Vec::new();
    let mut data_depth = None;
    let mut drawing = None;
    let mut root = false;
    streaming_xml::scan(bytes, |event| {
        let Event::Tag(tag) = event else {
            return Ok(());
        };
        namespaces.observe(tag)?;
        if let Some(depth) = data_depth {
            if tag.kind == Kind::End && tag.depth == depth {
                data_depth = None;
                parents.pop();
            }
            return Ok(());
        }
        if tag.kind == Kind::End {
            ensure!(
                parents.len() == tag.depth + 1,
                "Invalid worksheet metadata stack"
            );
            parents.pop();
            return Ok(());
        }
        ensure!(
            parents.len() == tag.depth && namespaces.element(tag.name)?.as_deref() == Some(MAIN),
            "Unknown worksheet metadata namespace/owner"
        );
        let local = std::str::from_utf8(tag.local())?;
        let parent = parents.last().map(String::as_str);
        let allowed = attributes_for(parent, local)?;
        if parent.is_none() {
            ensure!(!root, "Repeated worksheet root");
            root = true;
        }
        validate_attributes(tag, &namespaces, allowed)?;
        if local == "drawing" {
            ensure!(
                drawing.is_none() && tag.kind == Kind::Empty,
                "Ambiguous worksheet drawing"
            );
            drawing = Some(crate::regression::office_plan::decode_attr(
                tag.attr(b"r:id")?
                    .context("Drawing relationship required")?,
            )?);
        }
        if tag.kind == Kind::Start {
            parents.push(local.to_owned());
            if local == "sheetData" {
                data_depth = Some(tag.depth);
            }
        }
        Ok(())
    })?;
    ensure!(
        root && parents.is_empty() && data_depth.is_none(),
        "Incomplete worksheet metadata"
    );
    Ok(drawing)
}

fn attributes_for(parent: Option<&str>, name: &str) -> Result<&'static [&'static str]> {
    let attributes: &[&str] = match (parent, name) {
        (None, "worksheet") => &[],
        (Some("worksheet"), "sheetPr") => &["codeName"],
        (Some("sheetPr"), "pageSetUpPr") => &["autoPageBreaks", "fitToPage"],
        (Some("worksheet"), "sheetViews" | "cols" | "sheetData" | "ignoredErrors") => &[],
        (Some("worksheet"), "dimension") => &["ref"],
        (Some("sheetViews"), "sheetView") => &[
            "showGridLines",
            "tabSelected",
            "topLeftCell",
            "workbookViewId",
            "zoomScale",
            "zoomScaleNormal",
        ],
        (Some("sheetView"), "pane") => &["activePane", "state", "topLeftCell", "xSplit", "ySplit"],
        (Some("sheetView"), "selection") => &["activeCell", "pane", "sqref"],
        (Some("worksheet"), "sheetFormatPr") => &[
            "defaultColWidth",
            "defaultRowHeight",
            "outlineLevelCol",
            "outlineLevelRow",
        ],
        (Some("cols"), "col") => &[
            "bestFit",
            "collapsed",
            "customWidth",
            "hidden",
            "max",
            "min",
            "outlineLevel",
            "style",
            "width",
        ],
        (Some("worksheet"), "mergeCells") => &["count"],
        (Some("mergeCells"), "mergeCell") => &["ref"],
        (Some("worksheet"), "phoneticPr") => &["fontId", "type"],
        (Some("worksheet"), "pageMargins") => {
            &["bottom", "footer", "header", "left", "right", "top"]
        }
        (Some("worksheet"), "pageSetup") => &[
            "fitToHeight",
            "fitToWidth",
            "horizontalDpi",
            "orientation",
            "paperSize",
            "scale",
            "verticalDpi",
        ],
        (Some("worksheet"), "headerFooter") => &["alignWithMargins"],
        (Some("headerFooter"), "oddFooter" | "oddHeader") => &[],
        (Some("worksheet"), "rowBreaks" | "colBreaks") => &["count", "manualBreakCount"],
        (Some("rowBreaks" | "colBreaks"), "brk") => &["id", "man", "max", "min"],
        (Some("worksheet"), "drawing") => &[],
        (Some("ignoredErrors"), "ignoredError") => &[
            "calculatedColumn",
            "emptyCellReference",
            "evalError",
            "formula",
            "formulaRange",
            "listDataValidation",
            "numberStoredAsText",
            "sqref",
            "twoDigitTextYear",
            "unlockedFormula",
        ],
        _ => anyhow::bail!("Unknown worksheet metadata {name} under {parent:?}"),
    };
    Ok(attributes)
}

fn validate_attributes(tag: Tag<'_>, namespaces: &Namespaces, allowed: &[&str]) -> Result<()> {
    let mut seen = BTreeSet::new();
    for attribute in Attributes::new(tag.attrs) {
        let (key, value) = attribute?;
        ensure!(seen.insert(key), "Duplicate worksheet metadata attribute");
        if key == b"xmlns" || key.starts_with(b"xmlns:") {
            continue;
        }
        if !key.contains(&b':') {
            ensure!(
                allowed.iter().any(|name| name.as_bytes() == key),
                "Unknown worksheet metadata attribute"
            );
            continue;
        }
        let namespace = namespaces
            .element(key)?
            .context("Unbound worksheet attribute namespace")?;
        let local = key.splitn(2, |byte| *byte == b':').nth(1).unwrap();
        let supported = match (tag.local(), namespace.as_str(), local) {
            (b"worksheet", XR, b"uid") => true,
            (b"worksheet", MC, b"Ignorable") => {
                for prefix in value
                    .split(u8::is_ascii_whitespace)
                    .filter(|prefix| !prefix.is_empty())
                {
                    let name = [prefix, b":placeholder"].concat();
                    ensure!(matches!(namespaces.element(&name)?.as_deref(),
                        Some(AC | XR | "http://schemas.microsoft.com/office/spreadsheetml/2015/revision2"
                            | "http://schemas.microsoft.com/office/spreadsheetml/2016/revision3")),
                        "Unknown ignorable worksheet extension");
                }
                true
            }
            (b"sheetFormatPr", AC, b"dyDescent") => true,
            (b"drawing" | b"pageSetup", REL, b"id") => true,
            _ => false,
        };
        ensure!(supported, "Unknown namespaced worksheet metadata attribute");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheetData/><drawing r:id="d1"/></worksheet>"#;

    #[test]
    fn returns_only_the_explicit_ordinary_drawing_reference() -> Result<()> {
        assert_eq!(inspect(XML.as_bytes())?, Some("d1".into()));
        assert_eq!(
            inspect(XML.replace("<drawing r:id=\"d1\"/>", "").as_bytes())?,
            None
        );
        Ok(())
    }

    #[test]
    fn unknown_consumers_and_legacy_objects_retain_fallback() {
        for xml in [
            XML.replace("<sheetData/>", "<sheetData/><extLst/>"),
            XML.replace("<sheetData/>", "<sheetData/><controls/>"),
            XML.replace("<sheetData/>", "<sheetData/><legacyDrawing r:id=\"v1\"/>"),
            XML.replace("<sheetData/>", "<sheetData/><conditionalFormatting/>"),
            XML.replace(
                "<sheetData/>",
                "<sheetData/><dimension ref=\"A1\" unknown=\"1\"/>",
            ),
            XML.replace(
                "<sheetData/>",
                "<sheetData/><dimension xmlns=\"foreign\" ref=\"A1\"/>",
            ),
            XML.replace("</worksheet>", "<drawing r:id=\"d2\"/></worksheet>"),
            XML.replace("r:id=\"d1\"", "r:id=\"d1\" xmlns:r=\"foreign\""),
            XML.replace("<sheetData/>", "<sheetData/><pageSetup textlink=\"A1\"/>"),
        ] {
            assert!(inspect(xml.as_bytes()).is_err(), "{xml}");
        }
    }

    #[test]
    #[ignore = "requires hash-bound saved native inputs supplied by the experiment runner"]
    fn recorded_ordinary_metadata_closes_without_waiving_legacy_sheets() -> Result<()> {
        use std::{fs::File, io::Read};
        for key in [
            "DELTASIEVE_SST_APPEND_REAL_BEFORE",
            "DELTASIEVE_SST_APPEND_REAL_AFTER",
        ] {
            let mut archive = zip::ZipArchive::new(File::open(std::env::var(key)?)?)?;
            let names: Vec<_> = archive
                .file_names()
                .filter(|name| name.starts_with("xl/worksheets/sheet") && name.ends_with(".xml"))
                .map(str::to_owned)
                .collect();
            let mut rejected = Vec::new();
            for name in names {
                let part = archive.by_name(&name)?;
                ensure!(part.size() <= 32 * 1024 * 1024, "Worksheet exceeds budget");
                let mut bytes = Vec::new();
                part.take(32 * 1024 * 1024 + 1).read_to_end(&mut bytes)?;
                if inspect(&bytes).is_err() {
                    rejected.push(name);
                }
            }
            rejected.sort();
            assert_eq!(
                rejected,
                ["xl/worksheets/sheet3.xml", "xl/worksheets/sheet7.xml"]
            );
        }
        Ok(())
    }
}

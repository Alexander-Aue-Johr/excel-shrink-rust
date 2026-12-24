//! Closed worksheet metadata inventory for a future column-override certificate.
//! This inventory alone never authorizes omission of a capture.
use super::super::{
    conditional_formatting::{self, Rect},
    ole_metadata::namespaces::Namespaces,
    validation_extensions::ValidationExtensions,
};
use crate::regression::{
    streaming_xml::{self, Event},
    xml_views::{Attributes, Kind, Tag},
};
use anyhow::Result;

const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";

pub(super) fn capture_areas(xml: &[u8]) -> Result<Option<Vec<Rect>>> {
    let mut validations = ValidationExtensions::for_capture_application_areas();
    let mut namespaces = Namespaces::default();
    let mut supported = true;
    let mut roots = 0;
    let mut section = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut merges = Vec::new();
    let mut declared_merges = None;
    streaming_xml::scan(xml, |event| {
        validations.observe(&event)?;
        let Event::Tag(tag) = event else {
            return Ok(());
        };
        namespaces.observe(tag)?;
        if tag.kind == Kind::End {
            return Ok(());
        }
        if tag.depth == 0 {
            roots += 1;
            for attribute in Attributes::new(tag.attrs) {
                let (key, value) = attribute?;
                let namespace = key == b"xmlns" || key.starts_with(b"xmlns:");
                let compatibility = key.ends_with(b":Ignorable")
                    && namespaces.element(key)?.as_deref()
                        == Some("http://schemas.openxmlformats.org/markup-compatibility/2006");
                let revision_id = key.ends_with(b":uid")
                    && namespaces.element(key)?.as_deref()
                        == Some("http://schemas.microsoft.com/office/spreadsheetml/2014/revision")
                    && value.len() == 38
                    && value.starts_with(b"{")
                    && value.ends_with(b"}")
                    && value[1..37]
                        .iter()
                        .all(|byte| byte.is_ascii_hexdigit() || *byte == b'-');
                supported &= namespace || compatibility || revision_id;
            }

            supported &= tag.local() == b"worksheet"
                && namespaces.element(tag.name)?.as_deref() == Some(MAIN);
            return Ok(());
        }
        if tag.depth == 1 && tag.kind != Kind::End {
            section = tag.local().to_vec();
            supported &= seen.insert(section.clone());
        }
        if matches!(section.as_slice(), b"dataValidations" | b"extLst") {
            // Their complete paths, namespaces, attributes and counts are checked
            // by the validation parser, including every application area.
            return Ok(());
        }
        supported &= namespaces.element(tag.name)?.as_deref() == Some(MAIN);
        let attributes: &[&[u8]] = match tag.local() {
            b"dimension" => &[b"ref"],
            b"sheetViews" | b"cols" | b"sheetData" | b"ignoredErrors" | b"v" => &[],
            b"sheetView" => &[
                b"workbookViewId",
                b"tabSelected",
                b"zoomScale",
                b"zoomScaleNormal",
                b"showGridLines",
                b"showRowColHeaders",
                b"showZeros",
                b"rightToLeft",
                b"colorId",
                b"showOutlineSymbols",
                b"defaultGridColor",
                b"topLeftCell",
                b"view",
            ],
            b"selection" => &[b"pane", b"activeCell", b"activeCellId", b"sqref"],
            b"sheetFormatPr" => &[
                b"baseColWidth",
                b"defaultColWidth",
                b"defaultRowHeight",
                b"customHeight",
                b"zeroHeight",
                b"thickTop",
                b"thickBottom",
                b"outlineLevelRow",
                b"outlineLevelCol",
            ],
            b"col" => &[
                b"min",
                b"max",
                b"width",
                b"style",
                b"hidden",
                b"bestFit",
                b"customWidth",
                b"outlineLevel",
                b"collapsed",
                b"phonetic",
            ],
            b"row" => &[
                b"r",
                b"spans",
                b"ht",
                b"customHeight",
                b"hidden",
                b"outlineLevel",
                b"collapsed",
                b"thickTop",
                b"thickBot",
            ],
            b"c" => &[b"r", b"s", b"t"],
            b"mergeCells" => &[b"count"],
            b"mergeCell" => &[b"ref"],
            b"pageMargins" => &[b"left", b"right", b"top", b"bottom", b"header", b"footer"],
            b"pageSetup" => &[
                b"orientation",
                b"verticalDpi",
                b"horizontalDpi",
                b"paperSize",
                b"scale",
                b"fitToWidth",
                b"fitToHeight",
            ],
            b"ignoredError" => &[
                b"sqref",
                b"formulaRange",
                b"formula",
                b"twoDigitTextYear",
                b"evalError",
                b"emptyCellReference",
                b"unlockedFormula",
                b"numberStoredAsText",
                b"calculatedColumn",
                b"listDataValidation",
            ],
            _ => &[],
        };
        for attribute in Attributes::new(tag.attrs) {
            let (key, _) = attribute?;
            let descent = key.ends_with(b":dyDescent")
                && matches!(tag.local(), b"row" | b"sheetFormatPr")
                && namespaces.element(key)?.as_deref()
                    == Some("http://schemas.microsoft.com/office/spreadsheetml/2009/9/ac");
            let page_relationship = key.ends_with(b":id")
                && tag.local() == b"pageSetup"
                && namespaces.element(key)?.as_deref()
                    == Some("http://schemas.openxmlformats.org/officeDocument/2006/relationships");
            if !attributes.contains(&key) && !descent && !page_relationship {
                supported = false;
            }
        }
        supported &= match section.as_slice() {
            b"dimension" => tag.depth == 1 && tag.local() == b"dimension",
            b"sheetViews" => matches!(
                (tag.depth, tag.local()),
                (1, b"sheetViews") | (2, b"sheetView") | (3, b"selection")
            ),
            b"sheetFormatPr" => tag.depth == 1 && tag.local() == b"sheetFormatPr",
            b"cols" => matches!((tag.depth, tag.local()), (1, b"cols") | (2, b"col")),
            b"sheetData" => match (tag.depth, tag.local()) {
                (1, b"sheetData") | (2, b"row") => true,
                (3, b"c") => allowed_attributes(tag, &[b"r", b"s", b"t"])?,
                (4, b"v") => allowed_attributes(tag, &[])?,
                _ => false, // Formulas, inline rich text and cell metadata stay guarded.
            },
            b"mergeCells" => {
                if tag.depth == 1 && tag.local() == b"mergeCells" {
                    if tag.kind != Kind::End {
                        declared_merges = tag
                            .attr(b"count")?
                            .and_then(|v| std::str::from_utf8(v).ok()?.parse::<usize>().ok());
                    }
                    allowed_attributes(tag, &[b"count"])?
                } else if tag.depth == 2 && tag.local() == b"mergeCell" {
                    if tag.kind != Kind::End {
                        let area = tag
                            .attr(b"ref")?
                            .and_then(|v| std::str::from_utf8(v).ok())
                            .and_then(conditional_formatting::application_areas);
                        if let Some(area) = area.filter(|a| a.len() == 1) {
                            merges.extend(area);
                        } else {
                            supported = false;
                        }
                    }
                    merges.len() <= 65_536 && allowed_attributes(tag, &[b"ref"])?
                } else {
                    false
                }
            }
            b"pageMargins" => tag.depth == 1 && tag.local() == b"pageMargins",
            b"pageSetup" => tag.depth == 1 && tag.local() == b"pageSetup",
            b"ignoredErrors" => matches!(
                (tag.depth, tag.local()),
                (1, b"ignoredErrors") | (2, b"ignoredError")
            ),
            _ => false,
        };
        Ok(())
    })?;
    if !supported
        || roots != 1
        || declared_merges.is_some_and(|count| count != merges.len())
        || (seen.contains(b"mergeCells".as_slice()) && declared_merges.is_none())
    {
        return Ok(None);
    }
    let Some(areas) = validations.capture_application_areas() else {
        return Ok(None);
    };
    merges.extend_from_slice(areas);
    Ok(Some(merges))
}

fn allowed_attributes(tag: Tag<'_>, allowed: &[&[u8]]) -> Result<bool> {
    for attribute in Attributes::new(tag.attrs) {
        if !allowed.contains(&attribute?.0) {
            return Ok(false);
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet(body: &str) -> String {
        format!(r#"<worksheet xmlns="{MAIN}">{body}</worksheet>"#)
    }

    #[test]
    fn captures_merged_ranges_without_claiming_unmodeled_markup_safe() -> Result<()> {
        let xml = sheet(
            r#"<sheetData><row r="1"><c r="A1" t="s"><v>0</v></c></row></sheetData><mergeCells count="1"><mergeCell ref="A9:A13"/></mergeCells>"#,
        );
        let areas = capture_areas(xml.as_bytes())?.unwrap();
        assert_eq!(areas.len(), 1);
        assert_eq!((areas[0].top, areas[0].bottom), (9, 13));
        for extra in [
            r#"<drawing r:id="rId1"/>"#,
            "<conditionalFormatting/>",
            "<future/>",
        ] {
            assert!(capture_areas(sheet(extra).as_bytes())?.is_none());
        }
        Ok(())
    }

    #[test]
    fn formulas_rich_cell_metadata_and_incomplete_merges_stay_unsupported() -> Result<()> {
        for body in [
            r#"<sheetData><row r="1"><c r="A1"><f>1</f><v>1</v></c></row></sheetData>"#,
            r#"<sheetData><row r="1"><c r="A1" vm="1"><v>1</v></c></row></sheetData>"#,
            r#"<mergeCells count="2"><mergeCell ref="A9:A13"/></mergeCells>"#,
            r#"<mergeCells count="1"><mergeCell ref="not-a-range"/></mergeCells>"#,
            r#"<sheetData><row r="1" future="1"><c r="A1"><v>1</v></c></row></sheetData>"#,
            r#"<sheetData/><sheetData/>"#,
            r#"<sheetData xmlns="urn:unknown"/>"#,
        ] {
            assert!(capture_areas(sheet(body).as_bytes())?.is_none(), "{body}");
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires retained saved states via DELTASIEVE_VALIDATION_SCOPE_FIXTURE"]
    fn retained_bayclams_metadata_scope_keeps_merge_and_all_validation_areas() -> Result<()> {
        use std::{fs::File, io::Read};
        let root = std::path::PathBuf::from(std::env::var("DELTASIEVE_VALIDATION_SCOPE_FIXTURE")?);
        for name in ["OR-rebuilt.xlsx", "SDR-rebuilt.xlsx"] {
            let mut archive = zip::ZipArchive::new(File::open(root.join(name))?)?;
            let mut xml = Vec::new();
            archive
                .by_name("xl/worksheets/sheet1.xml")?
                .read_to_end(&mut xml)?;
            let areas = capture_areas(&xml)?.expect("Closed known worksheet metadata");
            assert_eq!(areas.len(), 384);
            assert!(areas.iter().any(|area| area.top == 9 && area.bottom == 13));
            assert!(areas.iter().any(|area| area.top == 19 && area.bottom == 27));
        }
        Ok(())
    }
}

//! Package dependencies must stay fixed before a worksheet-local omission proof.
use super::super::{chart_dependencies, xml_changes::Snapshot};
use anyhow::Result;
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs::File, io::Read, path::Path};
use zip::ZipArchive;

const MAX_DEPENDENCY_BYTES: u64 = 64 * 1024 * 1024;

pub(super) fn supports_pair(
    paths: (&Path, &Path),
    before: &Snapshot,
    after: &Snapshot,
) -> Result<bool> {
    if before.sheets.is_empty()
        || before.sheets.values().any(|sheet| {
            !sheet.source_part.starts_with("xl/worksheets/") || !sheet.source_part.ends_with(".xml")
        })
        || before.sheets.keys().ne(after.sheets.keys())
        || before
            .sheets
            .iter()
            .any(|(name, sheet)| sheet.source_part != after.sheets[name].source_part)
        || before
            .sheets
            .values()
            .chain(after.sheets.values())
            .any(|sheet| sheet.cells.has_formulas())
    {
        return Ok(false);
    }
    let worksheet_parts: BTreeSet<_> = before
        .sheets
        .values()
        .map(|sheet| sheet.source_part.as_str())
        .collect();
    let mut left = ZipArchive::new(File::open(paths.0)?)?;
    let mut right = ZipArchive::new(File::open(paths.1)?)?;
    let left_names: BTreeSet<_> = left.file_names().map(str::to_owned).collect();
    let right_names: BTreeSet<_> = right.file_names().map(str::to_owned).collect();
    if left_names != right_names
        || left_names.len() != left.len()
        || right_names.len() != right.len()
    {
        return Ok(false);
    }
    let mut remaining = MAX_DEPENDENCY_BYTES;
    for name in left_names {
        let lower = name.to_ascii_lowercase();
        if lower.contains("vbaproject")
            || lower.contains("activex")
            || lower.starts_with("xl/connections")
            || lower.starts_with("xl/querytables/")
            || lower.starts_with("xl/model/")
            || lower.starts_with("xl/tables/")
            || lower.starts_with("xl/macrosheets/")
            || lower.starts_with("xl/dialogsheets/")
            || lower.starts_with("xl/embeddings/")
            || lower.starts_with("customui/")
            || lower == "xl/metadata.xml"
        {
            return Ok(false);
        }
        if worksheet_parts.contains(name.as_str())
            || name == "xl/styles.xml"
            || name == "docProps/core.xml"
        {
            continue;
        }
        let mut a = left.by_name(&name)?;
        let mut b = right.by_name(&name)?;
        if a.size() > remaining || b.size() > remaining {
            return Ok(false);
        }
        remaining -= a.size().max(b.size());
        if name == "xl/workbook.xml" {
            let mut first = Vec::new();
            let mut second = Vec::new();
            a.read_to_end(&mut first)?;
            b.read_to_end(&mut second)?;
            // Reuse the existing, tested normalization of known staging paths
            // and editing revision IDs. All other workbook bytes remain relevant.
            if chart_dependencies::workbook_identity(&first)?
                != chart_dependencies::workbook_identity(&second)?
            {
                return Ok(false);
            }
        } else {
            if a.size() != b.size() {
                return Ok(false);
            }
            let mut first = Sha256::new();
            let mut second = Sha256::new();
            let mut buffer = [0u8; 128 * 1024];
            loop {
                let count = a.read(&mut buffer)?;
                if count == 0 {
                    break;
                }
                first.update(&buffer[..count]);
            }
            loop {
                let count = b.read(&mut buffer)?;
                if count == 0 {
                    break;
                }
                second.update(&buffer[..count]);
            }
            if first.finalize() != second.finalize() {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires retained saved states via DELTASIEVE_VALIDATION_SCOPE_FIXTURE"]
    fn retained_bayclams_package_dependencies_are_unchanged() -> Result<()> {
        let root = std::path::PathBuf::from(std::env::var("DELTASIEVE_VALIDATION_SCOPE_FIXTURE")?);
        let a = root.join("OR-rebuilt.xlsx");
        let b = root.join("SDR-rebuilt.xlsx");
        assert!(supports_pair(
            (&a, &b),
            &Snapshot::read(&a)?,
            &Snapshot::read(&b)?
        )?);
        Ok(())
    }

    fn snapshot(formula: bool) -> Result<Snapshot> {
        use super::super::super::{cell_stream::Writer, xml_changes::Sheet};
        let xml: &[u8] = if formula {
            br#"<c r="A1"><f>1</f><v>1</v></c>"#
        } else {
            br#"<c r="A1"><v>1</v></c>"#
        };
        let mut writer = Writer::new()?;
        crate::regression::streaming_xml::scan(xml, |event| writer.event(&event))?;
        Ok(Snapshot {
            sheets: [(
                "Data".into(),
                Sheet {
                    source_part: "xl/worksheets/sheet1.xml".into(),
                    cells: writer.finish()?,
                    ..Default::default()
                },
            )]
            .into(),
            context: "same".into(),
            layout_context: "same".into(),
            cf_context: "same".into(),
            stylesheet_editor_metadata: Vec::new(),
            sheet_names: None,
            defined_names: None,
        })
    }

    fn package(path: &Path, parts: &[(&str, &[u8])]) -> Result<()> {
        use std::io::Write;
        let mut archive = zip::ZipWriter::new(File::create(path)?);
        for (name, bytes) in parts {
            archive.start_file(*name, zip::write::FileOptions::default())?;
            archive.write_all(bytes)?;
        }
        archive.finish()?;
        Ok(())
    }

    #[test]
    fn changed_dependencies_active_content_and_formulas_do_not_qualify() -> Result<()> {
        let directory =
            crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "package-scope")?;
        std::fs::create_dir(&directory)?;
        let a = directory.join("a.xlsx");
        let b = directory.join("b.xlsx");
        let baseline = vec![
            ("xl/workbook.xml", br#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><calcPr calcId="1"/></workbook>"#.as_slice()),
            ("xl/worksheets/sheet1.xml", b"worksheet".as_slice()),
            ("xl/styles.xml", b"styles".as_slice()),
            ("xl/theme/theme1.xml", b"theme".as_slice()),
            ("xl/externalLinks/externalLink1.xml", b"cached external data".as_slice()),
        ];
        let model = snapshot(false)?;
        package(&a, &baseline)?;
        package(&b, &baseline)?;
        assert!(supports_pair((&a, &b), &model, &model)?);
        assert!(!supports_pair((&a, &b), &model, &snapshot(true)?)?);
        for part in [
            "xl/workbook.xml",
            "xl/theme/theme1.xml",
            "xl/externalLinks/externalLink1.xml",
        ] {
            let mut changed = baseline.clone();
            let index = changed.iter().position(|(name, _)| *name == part).unwrap();
            changed[index].1 = if part == "xl/workbook.xml" {
                br#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><calcPr calcId="2"/></workbook>"#
            } else {
                b"changed"
            };
            package(&b, &changed)?;
            assert!(!supports_pair((&a, &b), &model, &model)?, "{part}");
        }
        for part in [
            "xl/connections.xml",
            "xl/queryTables/queryTable1.xml",
            "xl/tables/table1.xml",
            "xl/vbaProject.bin",
            "xl/macrosheets/sheet1.xml",
        ] {
            let mut active = baseline.clone();
            active.push((part, b"active data"));
            package(&a, &active)?;
            package(&b, &active)?;
            assert!(!supports_pair((&a, &b), &model, &model)?, "{part}");
        }
        package(&a, &baseline)?;
        let mut missing = baseline.clone();
        missing.pop();
        package(&b, &missing)?;
        assert!(!supports_pair((&a, &b), &model, &model)?);
        std::fs::remove_file(a)?;
        std::fs::remove_file(b)?;
        std::fs::remove_dir(directory)?;
        Ok(())
    }
}

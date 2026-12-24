//! Explicit counterfactual copies for environment-dependent filename formulas.
//! A controlled comparison supplements the original captures and never rewrites them.
use super::syntax;
use crate::regression::xml_views::{Kind, Reader, TextBytes};
use anyhow::{ensure, Context, Result};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

const MAX_SHEET_BYTES: u64 = 256 * 1024 * 1024;

#[derive(clap::Args, Debug)]
pub struct Args {
    #[arg(long)]
    left: PathBuf,
    #[arg(long)]
    right: PathBuf,
    /// A new directory. Inputs and historical visual evidence are retained.
    #[arg(long)]
    output: PathBuf,
    /// Supplementary counterfactual clock for ordinary NOW()/TODAY() calls.
    #[arg(long)]
    fixed_clock_serial: Option<f64>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Replacement {
    part: String,
    cell: String,
    formula: String,
    controlled_formula: String,
}

fn filename_literal(sheet: &str) -> String {
    format!(
        r#""C:\DeltaSieve\filename-control\[one.xlsx]{}""#,
        sheet.replace('"', "\"\"")
    )
}

fn controlled_formula(
    formula: &str,
    sheet: &str,
    known_sheets: &BTreeSet<String>,
) -> Result<Option<String>> {
    let mut controlled = formula.to_owned();
    let mut changed = false;
    while let Some(span) = syntax::environment_span(&controlled) {
        let call = &controlled[span.clone()];
        let target = if let Some((_, argument)) = call.split_once(',') {
            let reference = argument
                .strip_suffix(')')
                .context("Unclosed CELL filename call")?
                .trim();
            let (first, last) = reference.split_once(':').unwrap_or((reference, reference));
            let address = syntax::Address::parse(sheet, first)
                .context("Filename control requires a literal A1 reference")?;
            let endpoint = syntax::Address::parse(&address.sheet, last)
                .context("Filename control requires a literal A1 range endpoint")?;
            ensure!(
                address.sheet.eq_ignore_ascii_case(&endpoint.sheet),
                "Filename control requires a reference within one worksheet"
            );
            known_sheets
                .iter()
                .find(|name| name.eq_ignore_ascii_case(&address.sheet))
                .context("Filename reference worksheet is missing or external")?
                .as_str()
        } else {
            sheet
        };
        controlled.replace_range(span, &filename_literal(target));
        changed = true;
    }
    Ok(changed.then_some(controlled))
}

fn control_clock(formula: &str, serial: f64) -> Result<String> {
    ensure!(
        serial.is_finite() && (0.0..=2_958_465.0).contains(&serial),
        "Clock control requires a finite Excel date serial within supported bounds"
    );
    let mut result = formula.to_owned();
    while let Some(span) = syntax::volatile_span(&result) {
        let call: String = result[span.clone()]
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        let call = call.to_ascii_uppercase();
        let call = call.strip_prefix("_XLFN.").unwrap_or(&call);
        let literal = match call {
            "NOW()" => serial.to_string(),
            "TODAY()" => serial.floor().to_string(),
            _ => anyhow::bail!(
                "Clock control cannot normalize random or argument-bearing volatile calls"
            ),
        };
        result.replace_range(span, &literal);
    }
    Ok(result)
}

fn escaped_text(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn control_sheet(
    bytes: &[u8],
    part: &str,
    sheet: &str,
    known_sheets: &BTreeSet<String>,
    fixed_clock_serial: Option<f64>,
) -> Result<(Vec<u8>, Vec<Replacement>)> {
    let mut reader = Reader::<128>::new(bytes)?;
    let mut cell = String::new();
    let mut replacements = Vec::new();
    let mut edits = Vec::new();
    while let Some(tag) = reader.next()? {
        if tag.local() == b"c" && tag.kind == Kind::End {
            cell.clear();
        }
        if tag.local() == b"c" && tag.kind != Kind::End {
            cell = String::from_utf8(
                tag.attr(b"r")?
                    .context("Formula cell address missing")?
                    .to_vec(),
            )?;
        }
        if tag.local() != b"f" || tag.kind != Kind::Start {
            continue;
        }
        let element = reader.element(tag)?;
        let formula = String::from_utf8(TextBytes::new(element.body).collect::<Result<Vec<_>>>()?)?;
        let mut controlled =
            controlled_formula(&formula, sheet, known_sheets)?.unwrap_or_else(|| formula.clone());
        if let Some(serial) = fixed_clock_serial {
            controlled = control_clock(&controlled, serial)?;
        }
        if controlled == formula {
            continue;
        }
        ensure!(!cell.is_empty(), "Filename formula outside a cell");
        ensure!(matches!(tag.attr(b"t")?, None | Some(b"normal")),
            "Filename control requires an ordinary formula; shared, array and data-table formulas need separate handling");
        let start = tag.end;
        let end = start + element.body.len();
        edits.push((start, end, escaped_text(&controlled)));
        replacements.push(Replacement {
            part: part.into(),
            cell: cell.clone(),
            formula,
            controlled_formula: controlled,
        });
    }
    let mut output = bytes.to_vec();
    for (start, end, text) in edits.into_iter().rev() {
        output.splice(start..end, text.bytes());
    }
    Ok((output, replacements))
}

fn copy_with_control(
    source: &Path,
    destination: &Path,
    fixed_clock_serial: Option<f64>,
) -> Result<Vec<Replacement>> {
    let mut input = zip::ZipArchive::new(fs::File::open(source)?)?;
    let sheets = crate::regression::office_plan::formula_worksheet_parts(&mut input)?;
    let known_sheets: BTreeSet<_> = sheets.iter().map(|(name, _)| name.clone()).collect();
    let sheet_parts: BTreeMap<_, _> = sheets
        .into_iter()
        .map(|(name, part)| (part, name))
        .collect();
    let mut output = zip::ZipWriter::new(
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(destination)?,
    );
    let mut replacements = Vec::new();
    for index in 0..input.len() {
        let mut entry = input.by_index(index)?;
        let Some(sheet) = sheet_parts.get(entry.name()) else {
            output.raw_copy_file(entry)?;
            continue;
        };
        ensure!(
            entry.size() <= MAX_SHEET_BYTES,
            "Filename control sheet exceeds the 256 MiB parsing budget"
        );
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes)?;
        let (controlled, mut found) = control_sheet(
            &bytes,
            entry.name(),
            sheet,
            &known_sheets,
            fixed_clock_serial,
        )?;
        if found.is_empty() {
            // Reading for formula inspection advances the entry's stream.
            // Reopen it before copying its original compressed bytes.
            drop(entry);
            output.raw_copy_file(input.by_index(index)?)?;
        } else {
            output.start_file(
                entry.name(),
                zip::write::FileOptions::default()
                    .compression_method(zip::CompressionMethod::Deflated)
                    .compression_level(Some(6)),
            )?;
            output.write_all(&controlled)?;
            replacements.append(&mut found);
        }
    }
    output.finish()?;
    replacements.sort_by(|a, b| (&a.part, &a.cell).cmp(&(&b.part, &b.cell)));
    Ok(replacements)
}

fn hash(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path)?;
    let mut digest = Sha256::new();
    let mut buffer = [0; 65536];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        digest.update(&buffer[..read]);
    }
    Ok(format!("{:x}", digest.finalize()))
}

fn validate_archive(path: &Path) -> Result<()> {
    let mut archive = zip::ZipArchive::new(fs::File::open(path)?)?;
    for index in 0..archive.len() {
        std::io::copy(&mut archive.by_index(index)?, &mut std::io::sink())?;
    }
    Ok(())
}

pub fn run(args: Args) -> Result<()> {
    if let Some(serial) = args.fixed_clock_serial {
        control_clock("", serial)?;
    }
    let left_hash = hash(&args.left)?;
    let right_hash = hash(&args.right)?;
    fs::create_dir(&args.output).context("Choose a new filename-control output directory")?;
    let left = args.output.join("original.xlsx");
    let right = args.output.join("candidate.xlsx");
    // A failed preparation has no completed manifest and cannot certify a pair.
    let a = copy_with_control(&args.left, &left, args.fixed_clock_serial)?;
    let b = copy_with_control(&args.right, &right, args.fixed_clock_serial)?;
    validate_archive(&left)?;
    validate_archive(&right)?;
    ensure!(
        !a.is_empty(),
        "No supported environment-control formulas found"
    );
    ensure!(
        a == b,
        "Filename formula identities differ between comparison inputs"
    );
    ensure!(
        hash(&args.left)? == left_hash && hash(&args.right)? == right_hash,
        "Input changed during control preparation"
    );
    let manifest = serde_json::json!({
        "protocol":if args.fixed_clock_serial.is_some() {"filename-clock-counterfactual-v1"} else {"filename-environment-counterfactual-v2"},
        "fixed_clock_serial":args.fixed_clock_serial,
        "clock_policy":"When explicitly configured, ordinary NOW() and TODAY() calls use the supplied shared Excel date serial. Random calls are rejected. This controls clock inputs without changing dependent formulas.",
        "filename_policy":"Fixed temporary directory and native capture basename one.xlsx. Worksheet suffix is resolved from literal reference arguments. Calls without an argument use the formula worksheet as the explicit counterfactual context.",
        "source_left":args.left,"source_right":args.right,
        "source_left_sha256":left_hash,"source_right_sha256":right_hash,
        "controlled_left":left,"controlled_right":right,
        "controlled_left_sha256":hash(&left)?,"controlled_right_sha256":hash(&right)?,
        "replacements":a,"requires_full_rebuild":true,
        "visual_verdict":"pending_native_comparison",
        "scope":"Supplementary controlled environment evidence. Retain the original comparison. Cached formula results are replaced only by the subsequent full rebuild."
    });
    fs::write(
        args.output.join("manifest.json"),
        serde_json::to_vec_pretty(&manifest)?,
    )?;
    println!("{}", args.output.join("manifest.json").display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrites_only_supported_calls_and_preserves_other_xml_bytes() -> Result<()> {
        let input = br#"<worksheet><sheetData><row r="1"><c r="A1"><f>IF(1,CELL(&quot;filename&quot;),&quot;CELL(filename)&quot;)</f><v>old path</v></c><c r="B1"><f>NOW()</f><v>1</v></c></row></sheetData></worksheet>"#;
        let sheets = BTreeSet::from(["S".to_owned()]);
        let (output, replacements) =
            control_sheet(input, "xl/worksheets/sheet1.xml", "S", &sheets, None)?;
        assert_eq!(replacements.len(), 1);
        let expected = String::from_utf8(input.to_vec())?
            .replace("CELL(&quot;filename&quot;)", &filename_literal("S"))
            .replace("&quot;CELL(filename)&quot;", "\"CELL(filename)\"");
        assert_eq!(String::from_utf8(output)?, expected);
        assert_eq!(
            controlled_formula(r#"CELL("filename",A1)"#, "S", &sheets)?,
            Some(filename_literal("S"))
        );
        assert!(controlled_formula(r#""CELL(""filename"")""#, "S", &sheets)?.is_none());
        assert!(controlled_formula(r#"CELL("address")"#, "S", &sheets)?.is_none());
        Ok(())
    }

    #[test]
    fn fixed_clock_controls_only_supported_calls_and_preserves_literals() -> Result<()> {
        assert_eq!(control_clock("NOW()+TODAY()", 46339.5)?, "46339.5+46339");
        assert_eq!(
            control_clock(r#"IF(1,NOW(),"NOW()")"#, 46339.5)?,
            r#"IF(1,46339.5,"NOW()")"#
        );
        assert!(control_clock("RAND()+NOW()", 46339.5).is_err());
        assert!(control_clock("NOW(A1)", 46339.5).is_err());
        assert!(control_clock("NOW()", f64::NAN).is_err());
        assert!(control_clock("TODAY()", -1.0).is_err());
        Ok(())
    }

    #[test]
    fn rejects_shared_formula_rewrites() {
        let input = br#"<worksheet><sheetData><row r="1"><c r="A1"><f t="shared" si="0">CELL(&quot;filename&quot;)</f></c></row></sheetData></worksheet>"#;
        assert!(control_sheet(
            input,
            "xl/worksheets/sheet1.xml",
            "S",
            &BTreeSet::from(["S".to_owned()]),
            None,
        )
        .is_err());
    }

    #[test]
    fn pair_manifest_binds_inputs_and_copies_unmodified_entries() -> Result<()> {
        let root = std::env::temp_dir().join(format!("filename-control-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root)?;
        let source = root.join("input.xlsx");
        let mut zip = zip::ZipWriter::new(fs::File::create(&source)?);
        let options =
            zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (name, bytes) in [
            ("xl/workbook.xml", br#"<workbook><sheets><sheet name="S" r:id="r1"/><sheet name="Other" r:id="r2"/></sheets></workbook>"#.as_slice()),
            ("xl/_rels/workbook.xml.rels", br#"<Relationships><Relationship Id="r1" Target="worksheets/sheet1.xml"/><Relationship Id="r2" Target="worksheets/sheet2.xml"/></Relationships>"#.as_slice()),
            ("xl/worksheets/sheet1.xml", br#"<worksheet><sheetData><row r="1"><c r="A1"><f>CELL(&quot;filename&quot;)</f><v>cached</v></c></row></sheetData></worksheet>"#.as_slice()),
            ("xl/worksheets/sheet2.xml", b"<worksheet><sheetData/></worksheet>".as_slice()),
            ("xl/styles.xml", b"unchanged styles".as_slice()),
        ] {
            zip.start_file(name, options)?;
            zip.write_all(bytes)?;
        }
        zip.finish()?;
        let original_hash = hash(&source)?;
        let output = root.join("control");
        run(Args {
            left: source.clone(),
            right: source.clone(),
            output: output.clone(),
            fixed_clock_serial: None,
        })?;
        assert_eq!(hash(&source)?, original_hash);
        let manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(output.join("manifest.json"))?)?;
        assert_eq!(manifest["requires_full_rebuild"], true);
        assert_eq!(manifest["replacements"].as_array().unwrap().len(), 1);
        let mut controlled = zip::ZipArchive::new(fs::File::open(output.join("original.xlsx"))?)?;
        for (name, expected) in [
            (
                "xl/worksheets/sheet2.xml",
                "<worksheet><sheetData/></worksheet>",
            ),
            ("xl/styles.xml", "unchanged styles"),
        ] {
            let mut text = String::new();
            controlled.by_name(name)?.read_to_string(&mut text)?;
            assert_eq!(text, expected);
        }
        drop(controlled);
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn preserves_referenced_sheet_names_and_rejects_dynamic_or_missing_references() -> Result<()> {
        let sheets = BTreeSet::from([
            "S".to_owned(),
            "Other, sheet".to_owned(),
            "Quote\"sheet".to_owned(),
        ]);
        assert_eq!(
            controlled_formula(r#"CELL("filename",'Other, sheet'!$B$2)"#, "S", &sheets)?,
            Some(filename_literal("Other, sheet"))
        );
        assert_eq!(
            controlled_formula(r#"CELL("filename",'Quote"sheet'!A1)"#, "S", &sheets)?,
            Some(filename_literal("Quote\"sheet"))
        );
        assert!(filename_literal("Quote\"sheet").ends_with("Quote\"\"sheet\""));
        for formula in [r#"CELL("filename",A31:A31)"#, r#"CELL("filename",A1:B2)"#] {
            assert_eq!(
                controlled_formula(formula, "S", &sheets)?,
                Some(filename_literal("S"))
            );
        }
        for formula in [
            r#"CELL("filename",INDEX(A1:A3,1))"#,
            r#"CELL("filename",Missing!A1)"#,
            r#"CELL("filename",A1:B2+1)"#,
            r#"CELL("filename",S!A1:'Other, sheet'!B2)"#,
        ] {
            assert!(controlled_formula(formula, "S", &sheets).is_err());
        }
        Ok(())
    }
}

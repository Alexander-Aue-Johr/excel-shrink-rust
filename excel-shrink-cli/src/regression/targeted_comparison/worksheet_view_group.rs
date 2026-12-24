//! A source-bound group of ordinary hidden worksheets, prepared in one ZIP pass.
use super::{
    digest, edit_workbook_xml, read_bounded, require_worksheet_content_type,
    resolve_worksheet_relationship, verify_native_target, verify_visible_declarations,
    verify_worksheet_root, write_workbook_member, StoredVisibility, WorkingPaths,
    MAX_METADATA_BYTES,
};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fs, path::Path};
use zip::ZipArchive;

const MAX_WORKSHEETS: usize = 512;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    version: u8,
    worksheets: Vec<RequestedWorksheet>,
    original_sha256: String,
    default_sha256: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct RequestedWorksheet {
    name: String,
    stored_visibility: StoredVisibility,
}

#[derive(Serialize)]
struct Worksheet {
    name: String,
    stored_visibility: StoredVisibility,
    index: usize,
}

#[derive(Serialize)]
struct WorksheetInput {
    name: String,
    index: usize,
    worksheet_part: String,
    worksheet_relationship_id: String,
}

struct InspectedInput {
    source_sha256: String,
    workbook_xml_before_sha256: String,
    workbook_xml: Vec<u8>,
    worksheets: Vec<WorksheetInput>,
    members: usize,
}

#[derive(Serialize)]
struct InputPreparation {
    source_sha256: String,
    prepared_sha256: String,
    workbook_xml_before_sha256: String,
    workbook_xml_after_sha256: String,
    worksheets: Vec<WorksheetInput>,
    preserved_member_payloads: usize,
    changed_parts: [&'static str; 1],
}

#[derive(Serialize)]
pub(in super::super) struct Preparation {
    version: u8,
    policy: &'static str,
    request_sha256: String,
    worksheets: Vec<Worksheet>,
    displayed_visibility: &'static str,
    capture_scope: &'static str,
    original: InputPreparation,
    default: InputPreparation,
    scope: &'static str,
}

impl Preparation {
    pub(super) fn original_source_sha256(&self) -> &str {
        &self.original.source_sha256
    }

    pub(super) fn worksheet_names(&self) -> impl Iterator<Item = &str> {
        self.worksheets
            .iter()
            .map(|worksheet| worksheet.name.as_str())
    }

    pub(super) fn verify_working_copy_declarations(&self, paths: &WorkingPaths) -> Result<()> {
        let expected: Vec<_> = self
            .worksheets
            .iter()
            .map(|worksheet| (worksheet.name.as_str(), worksheet.index))
            .collect();
        for path in [&paths.original, &paths.default] {
            verify_visible_declarations(path, &expected)?;
        }
        Ok(())
    }

    pub(super) fn verify_native_inventory(&self, inventory: &serde_json::Value) -> Result<()> {
        for worksheet in &self.worksheets {
            verify_native_target(inventory, &worksheet.name, worksheet.index)?;
        }
        Ok(())
    }
}

pub(super) fn prepare(raw: &[u8], paths: &WorkingPaths) -> Result<Preparation> {
    let request: Request = serde_json::from_slice(raw)?;
    ensure!(
        request.version == 2,
        "Unknown worksheet-group request version"
    );
    ensure!(
        !request.worksheets.is_empty() && request.worksheets.len() <= MAX_WORKSHEETS,
        "Worksheet group is empty or exceeds its target budget"
    );
    let names: BTreeSet<_> = request
        .worksheets
        .iter()
        .map(|worksheet| worksheet.name.as_str())
        .collect();
    ensure!(
        names.len() == request.worksheets.len() && !names.contains(""),
        "Worksheet group has empty or repeated names"
    );

    // Neither disposable input is rewritten until both complete inspections pass.
    let original = inspect_input(&paths.original, &request.original_sha256, &request)?;
    let default = inspect_input(&paths.default, &request.default_sha256, &request)?;
    let mut worksheets = Vec::with_capacity(request.worksheets.len());
    for ((requested, left), right) in request
        .worksheets
        .iter()
        .zip(&original.worksheets)
        .zip(&default.worksheets)
    {
        ensure!(
            left.index == right.index,
            "Grouped worksheet order differs between inputs"
        );
        worksheets.push(Worksheet {
            name: requested.name.clone(),
            stored_visibility: requested.stored_visibility,
            index: left.index,
        });
    }
    let original = write_input(&paths.original, original)?;
    let default = write_input(&paths.default, default)?;
    if original.source_sha256 == default.source_sha256 {
        ensure!(
            original.prepared_sha256 == default.prepared_sha256,
            "Identical inputs received different worksheet-group preparations"
        );
    }
    Ok(Preparation {
        version: 2,
        policy: "explicit-hidden-worksheet-group-view-v2",
        request_sha256: digest(raw),
        worksheets,
        displayed_visibility: "visible",
        capture_scope: "requested_worksheets",
        original,
        default,
        scope: "The listed worksheets are shown together in both private copies. Captures cover only this declared target set; other worksheets remain outside this observation scope. All other ZIP-member payloads remain unchanged. This is neither the stored default view nor a claim about all visibility combinations or semantic irrelevance of hiding.",
    })
}

fn inspect_input(path: &Path, expected: &str, request: &Request) -> Result<InspectedInput> {
    let source_sha256 = deltasieve_engine::reuse::file_sha256(path)?;
    ensure!(
        source_sha256 == expected,
        "Worksheet-group request does not match an input hash"
    );
    let mut package = ZipArchive::new(fs::File::open(path)?)?;
    let names: BTreeSet<_> = package.file_names().collect();
    ensure!(
        names.len() == package.len(),
        "Duplicate ZIP members in worksheet-group input"
    );
    drop(names);
    let mut workbook = read_bounded(package.by_name("xl/workbook.xml")?, MAX_METADATA_BYTES)?;
    let workbook_xml_before_sha256 = digest(&workbook);
    let relationships = read_bounded(
        package.by_name("xl/_rels/workbook.xml.rels")?,
        MAX_METADATA_BYTES,
    )?;
    let content_types = read_bounded(package.by_name("[Content_Types].xml")?, MAX_METADATA_BYTES)?;
    let mut worksheets = Vec::with_capacity(request.worksheets.len());
    for worksheet in &request.worksheets {
        let edit = edit_workbook_xml(&workbook, &worksheet.name, worksheet.stored_visibility)?;
        let part = resolve_worksheet_relationship(&relationships, &edit.relationship_id)?;
        require_worksheet_content_type(&content_types, &part)?;
        verify_worksheet_root(&mut package, &part)?;
        worksheets.push(WorksheetInput {
            name: worksheet.name.clone(),
            index: edit.index,
            worksheet_part: part,
            worksheet_relationship_id: edit.relationship_id,
        });
        workbook = edit.bytes;
    }
    Ok(InspectedInput {
        source_sha256,
        workbook_xml_before_sha256,
        workbook_xml: workbook,
        worksheets,
        members: package.len(),
    })
}

fn write_input(path: &Path, inspected: InspectedInput) -> Result<InputPreparation> {
    let prepared_sha256 =
        write_workbook_member(path, &inspected.source_sha256, &inspected.workbook_xml)?;
    Ok(InputPreparation {
        source_sha256: inspected.source_sha256,
        prepared_sha256,
        workbook_xml_before_sha256: inspected.workbook_xml_before_sha256,
        workbook_xml_after_sha256: digest(&inspected.workbook_xml),
        worksheets: inspected.worksheets,
        preserved_member_payloads: inspected.members - 1,
        changed_parts: ["xl/workbook.xml"],
    })
}

#[cfg(test)]
mod tests {
    use super::super::tests::{payloads, remove_test_directory, temporary_inputs};
    use super::super::{prepare as prepare_view, Preparation as View};
    use super::*;
    use serde_json::{json, Value};
    use std::{collections::BTreeMap, io::Write, path::PathBuf};
    use zip::{write::FileOptions, ZipWriter};

    fn write_package(path: &Path, entries: BTreeMap<String, Vec<u8>>) -> Result<()> {
        let mut writer = ZipWriter::new(fs::File::create(path)?);
        for (name, data) in entries {
            writer.start_file(name, FileOptions::default())?;
            writer.write_all(&data)?;
        }
        writer.finish()?;
        Ok(())
    }

    fn add_second_target(path: &Path) -> Result<()> {
        let mut entries = payloads(path)?;
        for (part, closing, addition) in [
            ("xl/workbook.xml", "</sheets>",
             "<sheet name=\"Second\" sheetId=\"3\" state=\"veryHidden\" r:id=\"rId3\"/>"),
            ("xl/_rels/workbook.xml.rels", "</Relationships>",
             "<Relationship Id=\"rId3\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet3.xml\"/>"),
            ("[Content_Types].xml", "</Types>",
             "<Override PartName=\"/xl/worksheets/sheet3.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>"),
        ] {
            let data = String::from_utf8(entries[part].clone())?;
            assert_eq!(data.matches(closing).count(), 1);
            entries.insert(part.into(), data.replace(closing, &format!("{addition}{closing}")).into_bytes());
        }
        entries.insert(
            "xl/worksheets/sheet3.xml".into(),
            entries["xl/worksheets/sheet2.xml"].clone(),
        );
        write_package(path, entries)
    }

    fn grouped_inputs() -> Result<(PathBuf, WorkingPaths, PathBuf, Value)> {
        let (root, paths, request_path) = temporary_inputs("hidden")?;
        add_second_target(&paths.original)?;
        add_second_target(&paths.default)?;
        let request = json!({
            "version": 2,
            "worksheets": [
                {"name":"Hidden & values", "stored_visibility":"hidden"},
                {"name":"Second", "stored_visibility":"veryHidden"}
            ],
            "original_sha256": deltasieve_engine::reuse::file_sha256(&paths.original)?,
            "default_sha256": deltasieve_engine::reuse::file_sha256(&paths.default)?
        });
        fs::write(&request_path, serde_json::to_vec(&request)?)?;
        Ok((root, paths, request_path, request))
    }

    #[test]
    fn group_changes_only_workbook_visibility_and_limits_capture_scope() -> Result<()> {
        let (root, paths, request_path, request) = grouped_inputs()?;
        let before = payloads(&paths.original)?;
        let view = prepare_view(Some(&request_path), &paths)?.unwrap();
        view.verify_working_copy_declarations(&paths)?;
        assert!(view.includes_capture_sheet("Hidden & values"));
        assert!(view.includes_capture_sheet("Second"));
        assert!(!view.includes_capture_sheet("Visible"));
        let report = serde_json::to_value(&view)?;
        assert_eq!(report["version"], 2);
        assert_eq!(report["capture_scope"], "requested_worksheets");
        assert_eq!(
            report["original"]["source_sha256"],
            request["original_sha256"]
        );
        assert_eq!(report["worksheets"].as_array().unwrap().len(), 2);
        assert_eq!(
            report["original"]["worksheets"].as_array().unwrap().len(),
            2
        );
        let after = payloads(&paths.original)?;
        assert_eq!(
            before.keys().collect::<Vec<_>>(),
            after.keys().collect::<Vec<_>>()
        );
        let changed: Vec<_> = before
            .keys()
            .filter(|name| before[*name] != after[*name])
            .collect();
        assert_eq!(changed, ["xl/workbook.xml"]);
        assert_eq!(payloads(&paths.default)?, after);
        remove_test_directory(&root)
    }

    #[test]
    fn group_schema_and_identity_fail_before_either_input_is_written() -> Result<()> {
        let (root, paths, request_path, request) = grouped_inputs()?;
        let before = [payloads(&paths.original)?, payloads(&paths.default)?];
        let mut variants = Vec::new();
        let mut invalid = request.clone();
        invalid["worksheets"] = json!([]);
        variants.push(invalid);
        let mut invalid = request.clone();
        invalid["worksheets"][1] = invalid["worksheets"][0].clone();
        variants.push(invalid);
        let mut invalid = request.clone();
        invalid["worksheets"][1]["name"] = json!("");
        variants.push(invalid);
        let mut invalid = request.clone();
        invalid["worksheets"][1]["name"] = json!("Missing");
        variants.push(invalid);
        let mut invalid = request.clone();
        invalid["worksheets"][1]["stored_visibility"] = json!("hidden");
        variants.push(invalid);
        let mut invalid = request.clone();
        invalid["default_sha256"] = json!("0".repeat(64));
        variants.push(invalid);
        let mut invalid = request.clone();
        invalid["ignore_visibility_changes"] = json!(true);
        variants.push(invalid);
        let mut invalid = request.clone();
        invalid["worksheets"][0]["ignore_type"] = json!(true);
        variants.push(invalid);
        let mut invalid = request.clone();
        invalid["version"] = json!(3);
        variants.push(invalid);
        for invalid in variants {
            fs::write(&request_path, serde_json::to_vec(&invalid)?)?;
            assert!(prepare_view(Some(&request_path), &paths).is_err());
            assert_eq!(payloads(&paths.original)?, before[0]);
            assert_eq!(payloads(&paths.default)?, before[1]);
        }
        remove_test_directory(&root)
    }

    #[test]
    fn each_group_member_must_reach_the_native_collection_visible_and_in_order() -> Result<()> {
        let (root, paths, request_path, _) = grouped_inputs()?;
        let view = prepare_view(Some(&request_path), &paths)?.unwrap();
        let valid = json!({"complete":true,"items":[
            {"name":"Visible", "position":0, "visibility":"Visible"},
            {"name":"Hidden & values", "position":1, "visibility":"Visible"},
            {"name":"Second", "position":2, "visibility":"Visible"}
        ]});
        view.verify_native_inventory(&valid)?;
        for field in ["position", "visibility"] {
            let mut invalid = valid.clone();
            invalid["items"][2][field] = if field == "position" {
                json!(1)
            } else {
                json!("VeryHidden")
            };
            assert!(view.verify_native_inventory(&invalid).is_err());
        }
        let mut missing = valid.clone();
        missing["items"].as_array_mut().unwrap().pop();
        assert!(view.verify_native_inventory(&missing).is_err());
        let mut duplicate = valid.clone();
        duplicate["items"]
            .as_array_mut()
            .unwrap()
            .push(valid["items"][2].clone());
        assert!(view.verify_native_inventory(&duplicate).is_err());
        remove_test_directory(&root)
    }

    #[test]
    fn legacy_request_keeps_its_serialized_contract_and_unrestricted_capture_selection(
    ) -> Result<()> {
        let (root, paths, request_path) = temporary_inputs("hidden")?;
        let view = prepare_view(Some(&request_path), &paths)?.unwrap();
        assert!(matches!(view, View::Single(_)));
        assert!(view.includes_capture_sheet("Visible"));
        let report = serde_json::to_value(view)?;
        assert_eq!(report["version"], 1);
        assert_eq!(report["worksheet"], "Hidden & values");
        assert!(report.get("capture_scope").is_none());
        assert!(report.get("worksheets").is_none());
        remove_test_directory(&root)
    }
}

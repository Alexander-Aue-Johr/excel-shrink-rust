//! Keep private sheet-ID normalization visible without treating it as validation.
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::collections::BTreeSet;

const LEGACY_XML_BUDGET: u64 = 32 * 1024 * 1024;
const LARGE_XML_BUDGET: u64 = 128 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq)]
enum InspectionPolicy {
    Legacy,
    UnboundDeclarations,
    LargeWorksheets,
    PassiveWordGrid,
}

pub(super) fn validate(evidence: &Value) -> Result<()> {
    let policy = match (evidence["version"].as_u64(), evidence["policy"].as_str()) {
        (Some(1), Some("closed-local-sheet-id-normalization-v1")) => InspectionPolicy::Legacy,
        (Some(2), Some("closed-local-sheet-id-normalization-with-unbound-veryhidden-v2")) => {
            InspectionPolicy::UnboundDeclarations
        }
        (Some(3), Some("closed-large-worksheet-id-reference-v3")) => {
            InspectionPolicy::LargeWorksheets
        }
        (Some(4), Some("passive-word-grid-sheet-id-reference-v4")) => {
            InspectionPolicy::PassiveWordGrid
        }
        _ => anyhow::bail!("Unknown sheet-ID preparation policy"),
    };
    validate_inspection_policy(evidence, policy)?;
    validate_preserved_word_scope(evidence, policy)?;
    let unbound = matches!(
        policy,
        InspectionPolicy::UnboundDeclarations | InspectionPolicy::LargeWorksheets
    );
    ensure!(
        unbound || evidence.get("unbound_veryhidden_indices").is_none(),
        "Version 1 cannot claim unbound sheet declarations"
    );
    ensure!(
        policy != InspectionPolicy::UnboundDeclarations
            || evidence["status"] == "normalized_private_sheet_ids",
        "Unbound declaration evidence requires a completed private preparation"
    );
    for key in [
        "inspected_xml_parts",
        "inspected_xml_bytes",
        "local_scope_indices",
        "external_cache_indices",
        "sheet_count",
        "duplicate_ids",
        "package_parts",
        "package_uncompressed_bytes",
        "elapsed_milliseconds",
    ] {
        ensure!(
            evidence[key].as_u64().is_some(),
            "Invalid sheet-ID count: {key}"
        );
    }
    let removed = evidence["calc_chain_removed"]
        .as_bool()
        .context("Missing chain-removal state")?;
    let parts = evidence["changed_parts"]
        .as_array()
        .context("Missing changed parts")?;
    let sheets = evidence["sheets"]
        .as_array()
        .context("Missing sheet mappings")?;
    let reason = evidence["reason"]
        .as_str()
        .context("Missing preparation reason")?;
    match evidence["status"].as_str() {
        Some("normalized_private_sheet_ids") => {
            validate_transition(evidence, removed, parts, sheets, reason, policy)?;
        }
        Some("not_applicable") | Some("rejected") => {
            ensure!(
                parts.is_empty()
                    && sheets.is_empty()
                    && !removed
                    && evidence["source_sha256"].is_null()
                    && evidence["prepared_sha256"].is_null(),
                "No-op claims a sheet-ID edit"
            );
            ensure!(
                !reason.is_empty() && reason.len() <= 4096,
                "Invalid no-op reason"
            );
            if evidence["status"] == "not_applicable" {
                ensure!(
                    reason == "unique_sheet_ids",
                    "Unknown sheet-ID no-op reason"
                );
            }
        }
        _ => anyhow::bail!("Unknown sheet-ID preparation status"),
    }
    Ok(())
}

fn validate_transition(
    e: &Value,
    removed: bool,
    parts: &[Value],
    sheets: &[Value],
    reason: &str,
    policy: InspectionPolicy,
) -> Result<()> {
    ensure!(
        reason
            == if policy == InspectionPolicy::PassiveWordGrid {
                "passive_word_grid_sheet_id_reference_package"
            } else {
                "closed_sheet_id_reference_package"
            },
        "Unqualified sheet-ID transition"
    );
    for key in ["source_sha256", "prepared_sha256", "workbook_xml_sha256"] {
        ensure!(is_sha256(&e[key]), "Invalid sheet-ID hash: {key}");
    }
    ensure!(
        e["source_sha256"] != e["prepared_sha256"],
        "Sheet-ID edit did not change package"
    );
    ensure!(
        e["sheet_count"].as_u64() == Some(sheets.len() as u64)
            && (2..=16384).contains(&sheets.len()),
        "Invalid tab count"
    );
    ensure!(
        (1..=4096).contains(&e["package_parts"].as_u64().unwrap())
            && (1..=inspection_budget(policy))
                .contains(&e["inspected_xml_bytes"].as_u64().unwrap())
            && (1..=4096).contains(&e["inspected_xml_parts"].as_u64().unwrap())
            && e["package_uncompressed_bytes"].as_u64().unwrap() <= 512 * 1024 * 1024,
        "Sheet-ID inspection exceeds qualified bounds"
    );
    let expected = if removed {
        vec![
            "xl/workbook.xml",
            "xl/_rels/workbook.xml.rels",
            "[Content_Types].xml",
        ]
    } else {
        vec!["xl/workbook.xml"]
    };
    ensure!(
        parts.iter().map(Value::as_str).collect::<Vec<_>>()
            == expected.iter().map(|s| Some(*s)).collect::<Vec<_>>(),
        "Unexpected sheet-ID edit footprint"
    );
    let mut ids = BTreeSet::new();
    let mut names = BTreeSet::new();
    let mut relationships = BTreeSet::new();
    let unbound = unbound_indices(e, sheets.len(), policy)?;
    for (index, sheet) in sheets.iter().enumerate() {
        let old = sheet["original_id"]
            .as_u64()
            .context("Missing original tab ID")?;
        ensure!(
            (1..=u32::MAX as u64).contains(&old)
                && sheet["replacement_id"].as_u64() == Some(index as u64 + 1),
            "Invalid tab mapping"
        );
        ids.insert(old);
        let name = sheet["name"].as_str().context("Missing tab name")?;
        let relationship = sheet["relationship_id"]
            .as_str()
            .context("Missing tab relationship")?;
        ensure!(
            !name.is_empty() && names.insert(name.to_lowercase()),
            "Ambiguous tab mapping"
        );
        ensure!(
            relationship.is_empty() == unbound.contains(&index),
            "Unbound declaration indices must exactly match empty relationships"
        );
        ensure!(
            relationship.is_empty() || relationships.insert(relationship),
            "Duplicate bound relationship"
        );
    }
    let duplicates = sheets.len() - ids.len();
    ensure!(
        duplicates > 0 && e["duplicate_ids"].as_u64() == Some(duplicates as u64),
        "Preparation has no duplicate IDs"
    );
    Ok(())
}

fn inspection_budget(policy: InspectionPolicy) -> u64 {
    if policy == InspectionPolicy::LargeWorksheets {
        LARGE_XML_BUDGET
    } else {
        LEGACY_XML_BUDGET
    }
}

fn validate_inspection_policy(e: &Value, policy: InspectionPolicy) -> Result<()> {
    let fields = [
        "inspection_xml_budget_bytes",
        "dom_part_budget_bytes",
        "reference_inspection_mode",
    ];
    if policy != InspectionPolicy::LargeWorksheets {
        ensure!(
            fields.iter().all(|field| e.get(*field).is_none()),
            "Legacy preparation cannot claim large-workbook inspection"
        );
        return Ok(());
    }
    ensure!(
        e["inspection_xml_budget_bytes"].as_u64() == Some(LARGE_XML_BUDGET)
            && e["dom_part_budget_bytes"].as_u64() == Some(8 * 1024 * 1024)
            && e["reference_inspection_mode"] == "forward-only-large-worksheets"
            && e["inspected_xml_bytes"]
                .as_u64()
                .is_some_and(|bytes| { bytes > LEGACY_XML_BUDGET && bytes <= LARGE_XML_BUDGET }),
        "Unqualified large-workbook inspection"
    );
    let indices = e["unbound_veryhidden_indices"]
        .as_array()
        .context("Missing large-inspection declaration indices")?;
    if e["status"] != "normalized_private_sheet_ids" {
        ensure!(
            indices.is_empty(),
            "Incomplete inspection claims unbound mappings"
        );
    }
    Ok(())
}

fn unbound_indices(
    e: &Value,
    sheet_count: usize,
    policy: InspectionPolicy,
) -> Result<BTreeSet<usize>> {
    if matches!(
        policy,
        InspectionPolicy::Legacy | InspectionPolicy::PassiveWordGrid
    ) {
        return Ok(BTreeSet::new());
    }
    let values = e["unbound_veryhidden_indices"]
        .as_array()
        .context("Missing unbound declaration indices")?;
    ensure!(
        policy != InspectionPolicy::UnboundDeclarations || !values.is_empty(),
        "Version 2 must identify unbound declarations"
    );
    let mut result = BTreeSet::new();
    let mut previous = None;
    for value in values {
        let index = value
            .as_u64()
            .context("Invalid unbound declaration index")?;
        ensure!(
            index < sheet_count as u64,
            "Unbound declaration index out of bounds"
        );
        ensure!(
            previous.is_none_or(|prior| index > prior),
            "Unbound indices must be sorted and unique"
        );
        previous = Some(index);
        result.insert(index as usize);
    }
    Ok(result)
}

fn validate_preserved_word_scope(e: &Value, policy: InspectionPolicy) -> Result<()> {
    if policy != InspectionPolicy::PassiveWordGrid {
        ensure!(
            e.get("preserved_embedded_words").is_none() && e.get("scope").is_none(),
            "Legacy preparation cannot claim preserved opaque objects"
        );
        return Ok(());
    }
    ensure!(
        e["status"] == "normalized_private_sheet_ids"
            && e["scope"] == "canonical-grid-capture; embedded-document-activation-unverified",
        "Opaque object scope requires completed canonical-grid preparation"
    );
    let records = e["preserved_embedded_words"]
        .as_array()
        .context("Missing preserved Word records")?;
    ensure!(
        (1..=16).contains(&records.len()),
        "Invalid preserved Word count"
    );
    let mut parts = BTreeSet::new();
    let mut owners = BTreeSet::new();
    for record in records {
        exact_fields(
            record,
            &[
                "part",
                "content_type",
                "prog_id",
                "payload_bytes",
                "payload_sha256",
                "behavior_scope",
                "owners",
            ],
        )?;
        let part = record["part"].as_str().context("Missing opaque part")?;
        let basename = part
            .strip_prefix("xl/embeddings/")
            .context("Invalid opaque part root")?;
        ensure!(
            !basename.is_empty()
                && basename.len() <= 240
                && basename.ends_with(".doc")
                && !basename.contains(['/', '\\', ':'])
                && basename != "..doc"
                && parts.insert(part),
            "Invalid or repeated opaque part"
        );
        ensure!(
            record["content_type"] == "application/msword"
                && record["prog_id"] == "Word.Document.8"
                && record["behavior_scope"] == "opaque-bytes-retained; activation-unverified"
                && record["payload_bytes"]
                    .as_u64()
                    .is_some_and(|n| (512..=8 * 1024 * 1024).contains(&n))
                && is_sha256(&record["payload_sha256"]),
            "Invalid opaque Word evidence"
        );
        let bindings = record["owners"]
            .as_array()
            .context("Missing opaque owners")?;
        ensure!(
            (1..=256).contains(&bindings.len()),
            "Invalid opaque owner count"
        );
        for binding in bindings {
            exact_fields(binding, &["worksheet_part", "relationship_id", "shape_id"])?;
            let worksheet = binding["worksheet_part"]
                .as_str()
                .context("Missing owner worksheet")?;
            let number = worksheet
                .strip_prefix("xl/worksheets/sheet")
                .and_then(|s| s.strip_suffix(".xml"))
                .context("Invalid owner worksheet")?;
            ensure!(
                !number.starts_with('0')
                    && number.bytes().all(|b| b.is_ascii_digit())
                    && number.parse::<u32>().is_ok_and(|n| n > 0),
                "Invalid owner worksheet number"
            );
            let relationship = binding["relationship_id"]
                .as_str()
                .context("Missing owner relationship")?;
            ensure!(
                !relationship.is_empty()
                    && relationship.len() <= 128
                    && !relationship
                        .chars()
                        .any(|c| c.is_control() || c.is_whitespace())
                    && binding["shape_id"]
                        .as_u64()
                        .is_some_and(|n| (1..=u32::MAX as u64).contains(&n))
                    && owners.insert((worksheet, relationship)),
                "Invalid or repeated opaque owner binding"
            );
        }
    }
    Ok(())
}

fn exact_fields(value: &Value, fields: &[&str]) -> Result<()> {
    let object = value
        .as_object()
        .context("Expected opaque evidence object")?;
    ensure!(
        object.len() == fields.len() && fields.iter().all(|key| object.contains_key(*key)),
        "Unexpected opaque evidence fields"
    );
    Ok(())
}

fn is_sha256(value: &Value) -> bool {
    value.as_str().is_some_and(|text| {
        text.len() == 64
            && text
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn qualified() -> Value {
        serde_json::from_str(r#"{"status": "normalized_private_sheet_ids", "reason": "closed_sheet_id_reference_package", "inspected_xml_parts": 41, "inspected_xml_bytes": 460460, "local_scope_indices": 9, "external_cache_indices": 0, "sheet_count": 7, "duplicate_ids": 2, "package_parts": 48, "elapsed_milliseconds": 49, "package_uncompressed_bytes": 481408, "calc_chain_removed": true, "source_sha256": "bdfbaa1d9df53228e183ff4c564ef1f8158b40acb540a5e4ea3031d256c08088", "prepared_sha256": "466c07e40e58c310ec9c889f03316c935801e9e3bed6908e37be790f669ac70b", "workbook_xml_sha256": "43708b8b07874226741b4594487ca0f42fab123d2574725b9bd9466f333a8aba", "sheets": [{"name": "TW Nom", "relationship_id": "rId1", "original_id": 58229, "replacement_id": 1}, {"name": "Gallup Nom", "relationship_id": "rId2", "original_id": 2, "replacement_id": 2}, {"name": "Bisti", "relationship_id": "rId3", "original_id": 1, "replacement_id": 3}, {"name": "Bloomfield", "relationship_id": "rId4", "original_id": 3, "replacement_id": 4}, {"name": "Gallup", "relationship_id": "rId5", "original_id": 3, "replacement_id": 5}, {"name": "Load & Conversion Factors", "relationship_id": "rId6", "original_id": 1916, "replacement_id": 6}, {"name": "Gallup Rebate (Orig)", "relationship_id": "rId7", "original_id": 2, "replacement_id": 7}], "changed_parts": ["xl/workbook.xml", "xl/_rels/workbook.xml.rels", "[Content_Types].xml"], "version": 1, "policy": "closed-local-sheet-id-normalization-v1"}"#).unwrap()
    }

    fn large_inspection() -> Value {
        let mut evidence = qualified();
        evidence["version"] = json!(3);
        evidence["policy"] = json!("closed-large-worksheet-id-reference-v3");
        evidence["inspected_xml_bytes"] = json!(77_953_395);
        evidence["package_uncompressed_bytes"] = json!(77_956_515);
        evidence["inspection_xml_budget_bytes"] = json!(LARGE_XML_BUDGET);
        evidence["dom_part_budget_bytes"] = json!(8 * 1024 * 1024);
        evidence["reference_inspection_mode"] = json!("forward-only-large-worksheets");
        evidence["unbound_veryhidden_indices"] = json!([]);
        evidence
    }

    #[test]
    fn accepts_explicit_large_inspection_with_or_without_unbound_tabs() -> Result<()> {
        validate(&large_inspection())?;
        let mut evidence = large_inspection();
        evidence["sheets"][6]["relationship_id"] = json!("");
        evidence["unbound_veryhidden_indices"] = json!([6]);
        validate(&evidence)?;
        evidence["inspected_xml_bytes"] = json!(LARGE_XML_BUDGET);
        validate(&evidence)
    }

    #[test]
    fn rejects_large_inspection_budget_and_policy_forgery() {
        for (field, value) in [
            ("inspection_xml_budget_bytes", json!(LARGE_XML_BUDGET + 1)),
            ("dom_part_budget_bytes", json!(9 * 1024 * 1024)),
            ("reference_inspection_mode", json!("dom")),
            ("inspected_xml_bytes", json!(LEGACY_XML_BUDGET)),
            ("inspected_xml_bytes", json!(LARGE_XML_BUDGET + 1)),
            ("unbound_veryhidden_indices", json!([6])),
        ] {
            let mut evidence = large_inspection();
            evidence[field] = value;
            assert!(validate(&evidence).is_err(), "{field}");
        }
        let mut evidence = large_inspection();
        evidence["version"] = json!(1);
        evidence["policy"] = json!("closed-local-sheet-id-normalization-v1");
        assert!(validate(&evidence).is_err());
    }

    #[test]
    fn rejected_large_inspection_cannot_claim_a_private_edit() -> Result<()> {
        let mut evidence = large_inspection();
        evidence["status"] = json!("rejected");
        evidence["reason"] = json!("unknown_reference_namespace");
        evidence["sheets"] = json!([]);
        evidence["changed_parts"] = json!([]);
        evidence["calc_chain_removed"] = json!(false);
        evidence["source_sha256"] = Value::Null;
        evidence["prepared_sha256"] = Value::Null;
        validate(&evidence)?;
        evidence["unbound_veryhidden_indices"] = json!([6]);
        assert!(validate(&evidence).is_err());
        evidence["unbound_veryhidden_indices"] = json!([]);
        evidence["changed_parts"] = json!(["xl/workbook.xml"]);
        assert!(validate(&evidence).is_err());
        Ok(())
    }

    #[test]
    fn accepts_complete_private_transition() -> Result<()> {
        validate(&qualified())?;
        let mut no_chain = qualified();
        no_chain["calc_chain_removed"] = json!(false);
        no_chain["changed_parts"] = json!(["xl/workbook.xml"]);
        validate(&no_chain)
    }

    #[test]
    fn rejects_forged_or_inconsistent_transitions() {
        for (pointer, value) in [
            ("/version", json!(true)),
            ("/sheet_count", json!(true)),
            ("/duplicate_ids", json!(0)),
            ("/sheets/1/replacement_id", json!(1)),
            ("/sheets/1/name", json!("TW Nom")),
            ("/sheets/1/relationship_id", json!("rId1")),
            ("/sheets/0/original_id", json!(0)),
            ("/source_sha256", json!("bogus")),
            ("/calc_chain_removed", json!(0)),
            ("/changed_parts", json!(["xl/workbook.xml"])),
            ("/inspected_xml_bytes", json!(33554433)),
            ("/package_parts", json!(4097)),
        ] {
            let mut value_evidence = qualified();
            *value_evidence.pointer_mut(pointer).unwrap() = value;
            assert!(validate(&value_evidence).is_err(), "{pointer}");
        }
    }

    #[test]
    fn no_op_cannot_claim_mutation() -> Result<()> {
        let mut evidence = qualified();
        evidence["status"] = json!("not_applicable");
        evidence["reason"] = json!("unique_sheet_ids");
        evidence["sheets"] = json!([]);
        evidence["changed_parts"] = json!([]);
        evidence["calc_chain_removed"] = json!(false);
        evidence["source_sha256"] = Value::Null;
        evidence["prepared_sha256"] = Value::Null;
        validate(&evidence)?;
        evidence["changed_parts"] = json!(["xl/workbook.xml"]);
        assert!(validate(&evidence).is_err());
        Ok(())
    }

    fn with_unbound_declarations() -> Value {
        let mut evidence = qualified();
        evidence["version"] = json!(2);
        evidence["policy"] =
            json!("closed-local-sheet-id-normalization-with-unbound-veryhidden-v2");
        evidence["sheets"][5]["relationship_id"] = json!("");
        evidence["sheets"][6]["relationship_id"] = json!("");
        evidence["unbound_veryhidden_indices"] = json!([5, 6]);
        evidence
    }

    #[test]
    fn accepts_explicit_unbound_declarations_without_claiming_native_materialization() -> Result<()>
    {
        validate(&with_unbound_declarations())
    }

    #[test]
    fn rejects_inconsistent_unbound_declaration_indices() {
        for indices in [
            json!([]),
            json!([5]),
            json!([4, 5, 6]),
            json!([6, 5]),
            json!([5, 5, 6]),
            json!([5, 7]),
            json!([5, true]),
            json!([5, "6"]),
            json!(null),
        ] {
            let mut evidence = with_unbound_declarations();
            evidence["unbound_veryhidden_indices"] = indices;
            assert!(validate(&evidence).is_err());
        }
        let mut missing = with_unbound_declarations();
        missing
            .as_object_mut()
            .unwrap()
            .remove("unbound_veryhidden_indices");
        assert!(validate(&missing).is_err());
    }

    #[test]
    fn rejects_version_confusion_and_unbound_no_ops() {
        let mut evidence = with_unbound_declarations();
        evidence["version"] = json!(1);
        evidence["policy"] = json!("closed-local-sheet-id-normalization-v1");
        assert!(validate(&evidence).is_err());
        evidence
            .as_object_mut()
            .unwrap()
            .remove("unbound_veryhidden_indices");
        assert!(validate(&evidence).is_err());

        let mut evidence = with_unbound_declarations();
        evidence["status"] = json!("not_applicable");
        assert!(validate(&evidence).is_err());
        evidence["status"] = json!("rejected");
        assert!(validate(&evidence).is_err());

        let mut evidence = with_unbound_declarations();
        evidence["sheets"][1]["relationship_id"] = json!("rId1");
        assert!(validate(&evidence).is_err());
    }

    fn passive_word() -> Value {
        let mut e = qualified();
        e["version"] = json!(4);
        e["policy"] = json!("passive-word-grid-sheet-id-reference-v4");
        e["reason"] = json!("passive_word_grid_sheet_id_reference_package");
        e["scope"] = json!("canonical-grid-capture; embedded-document-activation-unverified");
        e["preserved_embedded_words"] = json!([{
            "part": "xl/embeddings/document.doc", "content_type": "application/msword",
            "prog_id": "Word.Document.8", "payload_bytes": 512, "payload_sha256": "a".repeat(64),
            "behavior_scope": "opaque-bytes-retained; activation-unverified",
            "owners": [{"worksheet_part": "xl/worksheets/sheet3.xml", "relationship_id": "rId4", "shape_id": 3073}]
        }]);
        e
    }

    #[test]
    fn accepts_passive_word_only_with_explicit_unresolved_behavior_scope() -> Result<()> {
        validate(&passive_word())?;
        let mut legacy = passive_word();
        legacy["version"] = json!(1);
        legacy["policy"] = json!("closed-local-sheet-id-normalization-v1");
        legacy["reason"] = json!("closed_sheet_id_reference_package");
        assert!(validate(&legacy).is_err());
        Ok(())
    }

    #[test]
    fn rejects_forged_opaque_payload_and_owner_records() {
        for (field, value) in [
            ("part", json!("xl/embeddings/../document.doc")),
            ("part", json!("xl/embeddings/document.pdf")),
            ("content_type", json!("application/pdf")),
            ("prog_id", json!("Excel.Sheet.8")),
            ("payload_bytes", json!(511)),
            ("payload_bytes", json!(8 * 1024 * 1024 + 1)),
            ("payload_sha256", json!("not-a-hash")),
            ("behavior_scope", json!("activation-verified")),
            ("unexpected", json!(true)),
        ] {
            let mut e = passive_word();
            e["preserved_embedded_words"][0][field] = value;
            assert!(validate(&e).is_err(), "{field}");
        }
        for (field, value) in [
            ("worksheet_part", json!("../sheet3.xml")),
            ("worksheet_part", json!("xl/worksheets/sheet03.xml")),
            ("relationship_id", json!("")),
            ("shape_id", json!(0)),
            ("shape_id", json!(u32::MAX as u64 + 1)),
            ("unexpected", json!(true)),
        ] {
            let mut e = passive_word();
            e["preserved_embedded_words"][0]["owners"][0][field] = value;
            assert!(validate(&e).is_err(), "{field}");
        }
        let mut e = passive_word();
        let owner = e["preserved_embedded_words"][0]["owners"][0].clone();
        e["preserved_embedded_words"][0]["owners"]
            .as_array_mut()
            .unwrap()
            .push(owner);
        assert!(validate(&e).is_err());
    }

    #[test]
    fn rejects_incomplete_or_combined_passive_word_preparations() {
        for (field, value) in [
            ("status", json!("rejected")),
            ("scope", json!("complete-workbook-equivalence")),
            ("preserved_embedded_words", json!([])),
            ("unbound_veryhidden_indices", json!([6])),
            ("inspected_xml_bytes", json!(LEGACY_XML_BUDGET + 1)),
            (
                "reference_inspection_mode",
                json!("forward-only-large-worksheets"),
            ),
        ] {
            let mut e = passive_word();
            e[field] = value;
            assert!(validate(&e).is_err(), "{field}");
        }
    }
}

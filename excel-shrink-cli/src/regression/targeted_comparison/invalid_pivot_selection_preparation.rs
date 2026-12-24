//! Retain source-bound selection preparation as evidence, never as visual validation.
use anyhow::{ensure, Context, Result};
use serde_json::Value;
use std::collections::BTreeSet;

pub(super) fn validate(evidence: &Value) -> Result<()> {
    ensure!(
        evidence["version"].as_u64() == Some(1)
            && evidence["policy"] == "closed-invalid-pivot-selection-v1",
        "Unknown Pivot selection preparation policy"
    );
    let inspected = evidence["inspected_xml_bytes"]
        .as_u64()
        .context("Missing inspection count")?;
    let package_parts = evidence["package_parts"]
        .as_u64()
        .context("Missing package count")?;
    ensure!(
        inspected <= 40 * 1024 * 1024 && package_parts <= 4096,
        "Pivot inspection budget exceeded"
    );
    let parts = evidence["changed_parts"]
        .as_array()
        .context("Missing changed parts")?;
    let decisions = evidence["decisions"]
        .as_array()
        .context("Missing Pivot selection decisions")?;
    let reason = evidence["reason"]
        .as_str()
        .context("Missing Pivot selection preparation reason")?;
    ensure!(
        !reason.is_empty() && reason.len() <= 256,
        "Invalid Pivot preparation reason"
    );
    match evidence["status"].as_str() {
        Some("removed_invalid_private_pivot_selection") => {
            ensure!(
                reason == "view_item_index_outside_owned_pivot_field",
                "Unknown Pivot transition"
            );
            ensure!(
                is_sha256(&evidence["source_sha256"])
                    && is_sha256(&evidence["prepared_sha256"])
                    && evidence["source_sha256"] != evidence["prepared_sha256"],
                "Invalid Pivot package hash binding"
            );
            ensure!(
                (1..=4096).contains(&package_parts)
                    && (1..=32 * 1024 * 1024).contains(&inspected)
                    && (1..=4096).contains(&parts.len())
                    && (1..=4096).contains(&decisions.len()),
                "Invalid Pivot transition bounds"
            );
            validate_decisions(parts, decisions)?;
        }
        Some("not_applicable") | Some("rejected") => {
            ensure!(
                parts.is_empty()
                    && decisions.is_empty()
                    && evidence["source_sha256"].is_null()
                    && evidence["prepared_sha256"].is_null(),
                "No-op claims a Pivot selection edit"
            );
            if evidence["status"] == "not_applicable" {
                ensure!(
                    reason == "no_invalid_saved_pivot_selection",
                    "Unknown Pivot no-op reason"
                );
            }
        }
        _ => anyhow::bail!("Unknown Pivot selection preparation status"),
    }
    Ok(())
}

fn validate_decisions(parts: &[Value], decisions: &[Value]) -> Result<()> {
    let mut changed = BTreeSet::new();
    for value in parts {
        let part = value.as_str().context("Invalid changed worksheet")?;
        ensure!(
            numbered_part(part, "xl/worksheets/sheet") && changed.insert(part),
            "Ambiguous Pivot edit footprint"
        );
    }
    let mut observed = BTreeSet::new();
    for decision in decisions {
        let worksheet = decision["worksheet_part"]
            .as_str()
            .context("Missing owner worksheet")?;
        ensure!(
            changed.contains(worksheet),
            "Pivot edit lacks worksheet binding"
        );
        let pivot = decision["pivot_part"]
            .as_str()
            .context("Missing owned Pivot part")?;
        ensure!(
            numbered_part(pivot, "xl/pivotTables/pivotTable"),
            "Unexpected Pivot owner part"
        );
        ensure!(
            decision["field_index"].as_u64().is_some_and(|n| n < 16384)
                && is_sha256(&decision["removed_xml_sha256"]),
            "Invalid Pivot selection identity"
        );
        let count = decision["item_count"]
            .as_u64()
            .context("Missing Pivot item count")?;
        ensure!(count <= 1_000_000, "Pivot item budget exceeded");
        let indices = decision["invalid_indices"]
            .as_array()
            .context("Missing out-of-range indices")?;
        ensure!(
            (1..=16384).contains(&indices.len())
                && indices.iter().all(|index| {
                    index
                        .as_u64()
                        .is_some_and(|value| value >= count && value <= u32::MAX as u64)
                }),
            "Selection index is not proven out of range"
        );
        observed.insert(worksheet);
    }
    ensure!(observed == changed, "Unaccounted Pivot worksheet edit");
    Ok(())
}

fn numbered_part(part: &str, prefix: &str) -> bool {
    part.strip_prefix(prefix)
        .and_then(|tail| tail.strip_suffix(".xml"))
        .is_some_and(|digits| {
            !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
        })
}

fn is_sha256(value: &Value) -> bool {
    value.as_str().is_some_and(|text| {
        text.len() == 64
            && text
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fixture() -> Value {
        json!({"version":1,"policy":"closed-invalid-pivot-selection-v1",
            "status":"removed_invalid_private_pivot_selection","reason":"view_item_index_outside_owned_pivot_field",
            "inspected_xml_bytes":1000,"package_parts":32,"source_sha256":"a".repeat(64),
            "prepared_sha256":"b".repeat(64),"changed_parts":["xl/worksheets/sheet3.xml"],
            "decisions":[{"worksheet_part":"xl/worksheets/sheet3.xml","pivot_part":"xl/pivotTables/pivotTable1.xml",
                "field_index":4,"item_count":9,"invalid_indices":[53],"removed_xml_sha256":"c".repeat(64)}]})
    }

    #[test]
    fn accepts_bound_out_of_range_decision() -> Result<()> {
        validate(&fixture())
    }

    #[test]
    fn rejects_numeric_type_confusion_and_valid_indices() {
        for (field, value) in [("version", json!(true)), ("version", json!(1.0))] {
            let mut evidence = fixture();
            evidence[field] = value;
            assert!(validate(&evidence).is_err());
        }
        for value in [json!(true), json!(9.0), json!(54), json!(-1)] {
            let mut evidence = fixture();
            evidence["decisions"][0]["item_count"] = value;
            assert!(validate(&evidence).is_err());
        }
        let mut evidence = fixture();
        evidence["decisions"][0]["invalid_indices"] = json!([8]);
        assert!(validate(&evidence).is_err());
    }

    #[test]
    fn rejects_unbound_or_duplicate_edit_parts() {
        for parts in [
            json!(["../sheet3.xml"]),
            json!(["xl/worksheets/sheet3.xml", "xl/worksheets/sheet3.xml"]),
            json!(["xl/worksheets/sheet4.xml"]),
        ] {
            let mut evidence = fixture();
            evidence["changed_parts"] = parts;
            assert!(validate(&evidence).is_err());
        }
    }

    #[test]
    fn rejects_noop_that_claims_an_edit() {
        let mut evidence = fixture();
        evidence["status"] = json!("rejected");
        assert!(validate(&evidence).is_err());
        evidence["changed_parts"] = json!([]);
        evidence["decisions"] = json!([]);
        evidence["source_sha256"] = Value::Null;
        evidence["prepared_sha256"] = Value::Null;
        validate(&evidence).unwrap();
    }
}

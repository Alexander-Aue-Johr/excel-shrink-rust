//! Retain a bounded startup UI choice without treating it as capture coverage.
use anyhow::{ensure, Context, Result};
use serde_json::Value;

pub(super) fn validate(evidence: &Value) -> Result<()> {
    let fields = evidence
        .as_object()
        .context("Missing startup worksheet choice")?;
    ensure!(
        fields.len() == 9
            && evidence["version"].as_u64() == Some(1)
            && evidence["policy"] == "visible-nonpivot-startup-v1",
        "Unknown startup worksheet choice policy"
    );
    let preferred = evidence["preferred_index"]
        .as_u64()
        .context("Missing preferred worksheet index")?;
    let selected = evidence["selected_index"]
        .as_u64()
        .context("Missing selected worksheet index")?;
    ensure!(
        (1..=i32::MAX as u64).contains(&preferred) && (1..=i32::MAX as u64).contains(&selected),
        "Invalid startup worksheet index"
    );
    ensure!(
        evidence["inspected_metadata_parts"]
            .as_u64()
            .is_some_and(|count| count <= 128)
            && evidence["inspected_metadata_bytes"]
                .as_u64()
                .is_some_and(|count| count <= 8 * 1024 * 1024),
        "Invalid startup worksheet inspection bounds"
    );
    let part_pair_known = ["preferred_part", "selected_part"].iter().all(|key| {
        evidence[*key]
            .as_str()
            .is_some_and(|part| !part.is_empty() && part.len() <= 4096 && part.ends_with(".xml"))
    });
    let parts_absent = evidence["preferred_part"].is_null() && evidence["selected_part"].is_null();
    match evidence["reason"].as_str() {
        Some("alternative_without_pivot") => ensure!(
            preferred != selected
                && part_pair_known
                && evidence["preferred_part"] != evidence["selected_part"],
            "Alternative startup worksheet has no distinct selection"
        ),
        Some("preferred_without_pivot" | "no_alternative_without_pivot") => ensure!(
            preferred == selected
                && part_pair_known
                && evidence["preferred_part"] == evidence["selected_part"],
            "Unchanged startup worksheet claims a different selection"
        ),
        Some("inspection_limit" | "ambiguous_metadata" | "unsupported_metadata") => ensure!(
            preferred == selected
                && (parts_absent
                    || (part_pair_known
                        && evidence["preferred_part"] == evidence["selected_part"])),
            "Unqualified startup inspection changed the worksheet"
        ),
        _ => anyhow::bail!("Unknown startup worksheet selection reason"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn alternative() -> Value {
        json!({
            "version": 1, "policy": "visible-nonpivot-startup-v1",
            "preferred_index": 1, "selected_index": 3,
            "preferred_part": "xl/worksheets/pivot.xml", "selected_part": "xl/worksheets/data.xml",
            "reason": "alternative_without_pivot", "inspected_metadata_parts": 5,
            "inspected_metadata_bytes": 4096
        })
    }

    #[test]
    fn retains_the_choice_in_the_opened_workbook_report() -> Result<()> {
        let evidence = alternative();
        let opened = super::super::opened_workbook_result(&json!({
            "pid": 42, "measurements": {"startup_worksheet_selection": evidence}
        }))?;
        assert_eq!(opened.preparation["startup_worksheet_selection"], evidence);
        Ok(())
    }

    #[test]
    fn accepts_conservative_unchanged_choices() -> Result<()> {
        for reason in [
            "preferred_without_pivot",
            "no_alternative_without_pivot",
            "inspection_limit",
            "ambiguous_metadata",
            "unsupported_metadata",
        ] {
            let mut evidence = alternative();
            evidence["selected_index"] = evidence["preferred_index"].clone();
            evidence["selected_part"] = evidence["preferred_part"].clone();
            evidence["reason"] = json!(reason);
            validate(&evidence)?;
            if matches!(
                reason,
                "inspection_limit" | "ambiguous_metadata" | "unsupported_metadata"
            ) {
                evidence["preferred_part"] = Value::Null;
                evidence["selected_part"] = Value::Null;
                validate(&evidence)?;
            }
        }
        Ok(())
    }

    #[test]
    fn rejects_unqualified_changes_and_malformed_evidence() {
        for (field, value) in [
            ("version", json!(1.0)),
            ("version", json!(true)),
            ("policy", json!("unknown")),
            ("preferred_index", json!(0)),
            ("selected_index", json!(-1)),
            ("selected_index", json!(1)),
            ("selected_part", Value::Null),
            ("selected_part", json!("xl/worksheets/pivot.xml")),
            ("reason", json!("inspection_limit")),
            ("reason", json!("unknown")),
            ("inspected_metadata_parts", json!(129)),
            ("inspected_metadata_bytes", json!(8 * 1024 * 1024 + 1)),
            ("extra", json!(0)),
        ] {
            let mut evidence = alternative();
            evidence[field] = value;
            assert!(validate(&evidence).is_err(), "{field}");
            assert!(
                super::super::opened_workbook_result(&json!({
                    "pid": 42, "measurements": {"startup_worksheet_selection": evidence}
                }))
                .is_err(),
                "{field}"
            );
        }
    }
}

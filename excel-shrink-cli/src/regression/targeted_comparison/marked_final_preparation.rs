//! Validate the evidence for changing only a private copy's final-draft flag.
use anyhow::{ensure, Context, Result};
use serde_json::Value;

pub(super) fn validate(evidence: &Value) -> Result<()> {
    ensure!(
        evidence["version"].as_u64() == Some(1)
            && evidence["policy"] == "closed-local-final-flag-v1",
        "Unknown marked-final preparation policy"
    );
    for (key, limit) in [
        ("package_parts", 4096),
        ("inspected_metadata_parts", 8192),
        ("inspected_metadata_bytes", 64 * 1024 * 1024),
        ("inspected_worksheet_parts", 1024),
        ("inspected_worksheet_bytes", 2 * 1024 * 1024 * 1024),
        ("cell_formulas", 1_000_000_000),
        ("auxiliary_formulas", 1_000_000_000),
        ("shared_masters", 1_000_000_000),
        ("shared_followers", 1_000_000_000),
        ("array_masters", 1_000_000_000),
    ] {
        ensure!(
            evidence[key].as_u64().is_some_and(|count| count <= limit),
            "Invalid marked-final inspection count: {key}"
        );
    }
    let parts = evidence["changed_parts"]
        .as_array()
        .context("Missing marked-final changed-part inventory")?;
    let reason = evidence["reason"]
        .as_str()
        .context("Missing marked-final reason")?;
    match evidence["status"].as_str() {
        Some("cleared_private_final") => {
            ensure!(
                reason == "closed_local_formula_package"
                    && parts.len() == 1
                    && parts[0] == "docProps/custom.xml"
                    && evidence["package_parts"].as_u64().unwrap() >= 6
                    && evidence["inspected_metadata_parts"].as_u64().unwrap() > 0
                    && evidence["inspected_worksheet_parts"].as_u64().unwrap() > 0
                    && evidence["inspected_worksheet_bytes"].as_u64().unwrap() > 0
                    && is_sha256(&evidence["source_sha256"])
                    && is_sha256(&evidence["prepared_sha256"])
                    && evidence["source_sha256"] != evidence["prepared_sha256"],
                "Marked-final edit has no qualified private-package transition"
            );
            let shared = evidence["shared_masters"].as_u64().unwrap()
                + evidence["shared_followers"].as_u64().unwrap()
                + evidence["array_masters"].as_u64().unwrap();
            ensure!(
                shared <= evidence["cell_formulas"].as_u64().unwrap(),
                "Inconsistent formula counts"
            );
        }
        Some("not_applicable") | Some("rejected") => {
            ensure!(
                parts.is_empty()
                    && evidence["source_sha256"].is_null()
                    && evidence["prepared_sha256"].is_null(),
                "No-op claims a marked-final edit"
            );
            ensure!(
                !reason.is_empty() && reason.len() <= 4096,
                "Invalid marked-final rejection reason"
            );
            if evidence["status"] == "not_applicable" {
                ensure!(
                    reason == "no_true_final_flag",
                    "Unknown marked-final no-op reason"
                );
            }
        }
        _ => anyhow::bail!("Unknown marked-final preparation status"),
    }
    Ok(())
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

    fn qualified() -> Value {
        json!({
            "version":1,"policy":"closed-local-final-flag-v1",
            "status":"cleared_private_final","reason":"closed_local_formula_package",
            "package_parts":32,"inspected_metadata_parts":12,"inspected_metadata_bytes":4096,
            "inspected_worksheet_parts":5,"inspected_worksheet_bytes":2058659,
            "cell_formulas":693,"auxiliary_formulas":70,"shared_masters":63,
            "shared_followers":347,"array_masters":36,
            "changed_parts":["docProps/custom.xml"],
            "source_sha256":"a".repeat(64),"prepared_sha256":"b".repeat(64)
        })
    }

    #[test]
    fn accepts_qualified_edit_and_formula_free_package() -> Result<()> {
        let mut evidence = qualified();
        validate(&evidence)?;
        for key in [
            "cell_formulas",
            "auxiliary_formulas",
            "shared_masters",
            "shared_followers",
            "array_masters",
        ] {
            evidence[key] = json!(0);
        }
        validate(&evidence)
    }

    #[test]
    fn rejects_forged_transition_or_counts() {
        for (key, value) in [
            ("version", json!(true)),
            ("policy", json!("unknown")),
            ("status", json!("assumed_equal")),
            ("reason", json!("unknown")),
            ("package_parts", json!(4097)),
            ("inspected_metadata_parts", json!(-1)),
            ("inspected_metadata_bytes", json!(64 * 1024 * 1024 + 1)),
            ("inspected_worksheet_parts", json!(0)),
            ("inspected_worksheet_bytes", json!(true)),
            ("cell_formulas", json!(1)),
            ("shared_masters", json!(1_000_000_001)),
            ("changed_parts", json!(["xl/worksheets/sheet1.xml"])),
            ("source_sha256", Value::Null),
            ("prepared_sha256", json!("a".repeat(64))),
        ] {
            let mut evidence = qualified();
            evidence[key] = value;
            assert!(validate(&evidence).is_err(), "{key}");
        }
    }

    #[test]
    fn no_op_or_rejection_cannot_claim_changes() -> Result<()> {
        for (status, reason) in [
            ("not_applicable", "no_true_final_flag"),
            ("rejected", "unknown_cell_formula_dependency"),
        ] {
            let mut evidence = qualified();
            evidence["status"] = json!(status);
            evidence["reason"] = json!(reason);
            evidence["source_sha256"] = Value::Null;
            evidence["prepared_sha256"] = Value::Null;
            evidence["changed_parts"] = json!([]);
            validate(&evidence)?;
            evidence["changed_parts"] = json!(["docProps/custom.xml"]);
            assert!(validate(&evidence).is_err());
        }
        Ok(())
    }
}

//! Retain private grid-view preparation without claiming print-layout equivalence.
use anyhow::{ensure, Context, Result};
use serde_json::Value;
use std::collections::BTreeSet;

pub(super) fn validate(evidence: &Value) -> Result<()> {
    exact_keys(
        evidence,
        &[
            "version",
            "policy",
            "scope",
            "source_sha256",
            "prepared_sha256",
            "changes",
        ],
    )?;
    ensure!(
        evidence["version"].as_u64() == Some(1)
            && evidence["policy"] == "missing-manual-row-break-maximum-v1"
            && evidence["scope"]
                == "private-grid-capture-copy; print-layout equivalence not established",
        "Unknown row-break span preparation policy"
    );
    let changes = evidence["changes"]
        .as_array()
        .context("Missing row-break changes")?;
    ensure!(changes.len() <= 4096, "Row-break decision budget exceeded");
    if changes.is_empty() {
        ensure!(
            evidence["source_sha256"].is_null() && evidence["prepared_sha256"].is_null(),
            "Unchanged row-break spans claim a package transition"
        );
        return Ok(());
    }
    ensure!(
        is_sha256(&evidence["source_sha256"])
            && is_sha256(&evidence["prepared_sha256"])
            && evidence["source_sha256"] != evidence["prepared_sha256"],
        "Invalid row-break package transition"
    );
    let mut identities = BTreeSet::new();
    for change in changes {
        exact_keys(
            change,
            &["worksheet_part", "break_id", "minimum", "maximum"],
        )?;
        let part = change["worksheet_part"]
            .as_str()
            .context("Missing row-break worksheet")?;
        let id = change["break_id"]
            .as_u64()
            .context("Missing row-break identity")?;
        ensure!(
            worksheet_part(part)
                && (1..1048576).contains(&id)
                && change["minimum"]
                    .as_u64()
                    .is_some_and(|minimum| (1..=16383).contains(&minimum))
                && change["maximum"].as_u64() == Some(16383),
            "Invalid row-break span bounds"
        );
        ensure!(
            identities.insert((part, id)),
            "Duplicate row-break preparation decision"
        );
    }
    Ok(())
}

fn exact_keys(value: &Value, keys: &[&str]) -> Result<()> {
    let object = value
        .as_object()
        .context("Expected row-break evidence object")?;
    ensure!(
        object.len() == keys.len() && keys.iter().all(|key| object.contains_key(*key)),
        "Unknown or missing row-break evidence fields"
    );
    Ok(())
}

fn worksheet_part(part: &str) -> bool {
    part.strip_prefix("xl/worksheets/")
        .and_then(|tail| tail.strip_suffix(".xml"))
        .is_some_and(|stem| {
            !stem.is_empty()
                && stem != "."
                && stem != ".."
                && stem.len() <= 255
                && !stem
                    .chars()
                    .any(|c| c.is_control() || "/\\:%?#".contains(c))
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

    fn edited() -> Value {
        json!({"version":1, "policy":"missing-manual-row-break-maximum-v1",
            "scope":"private-grid-capture-copy; print-layout equivalence not established",
            "source_sha256":"a".repeat(64), "prepared_sha256":"b".repeat(64),
            "changes":[{"worksheet_part":"xl/worksheets/sheet1.xml", "break_id":37, "minimum":73, "maximum":16383}]})
    }

    #[test]
    fn accepts_explicit_edits_and_no_op_without_hash_claim() -> Result<()> {
        validate(&edited())?;
        let mut no_op = edited();
        no_op["changes"] = json!([]);
        assert!(validate(&no_op).is_err());
        no_op["source_sha256"] = Value::Null;
        no_op["prepared_sha256"] = Value::Null;
        validate(&no_op)
    }

    #[test]
    fn rejects_bad_bounds_paths_and_duplicate_decisions() {
        for (key, value) in [
            ("break_id", json!(0)),
            ("break_id", json!(1048576)),
            ("minimum", json!(0)),
            ("minimum", json!(16384)),
            ("maximum", json!(0)),
            ("maximum", json!(true)),
            ("minimum", json!("73")),
            ("worksheet_part", json!("xl/worksheets/../sheet1.xml")),
            ("worksheet_part", json!("xl/charts/chart1.xml")),
        ] {
            let mut evidence = edited();
            evidence["changes"][0][key] = value;
            assert!(validate(&evidence).is_err(), "{key}");
        }
        let mut duplicate = edited();
        duplicate["changes"]
            .as_array_mut()
            .unwrap()
            .push(edited()["changes"][0].clone());
        assert!(validate(&duplicate).is_err());
    }

    #[test]
    fn rejects_unknown_fields_and_unbound_transitions() {
        for (key, value) in [
            ("source_sha256", json!("bad")),
            ("prepared_sha256", json!("a".repeat(64))),
            ("version", json!(true)),
            ("reviewed", json!(true)),
        ] {
            let mut evidence = edited();
            evidence[key] = value;
            assert!(validate(&evidence).is_err(), "{key}");
        }
        let mut many = edited();
        many["changes"] = json!(vec![edited()["changes"][0].clone(); 4097]);
        assert!(validate(&many).is_err());
    }
}

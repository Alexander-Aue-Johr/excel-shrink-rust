//! Resource limits are independent of the qualified alias-dependency policy.
use anyhow::{ensure, Result};
use serde_json::Value;

const LEGACY_PACKAGE_BYTES: u64 = 16 * 1024 * 1024;
const METADATA_PART_BYTES: u64 = 8 * 1024 * 1024;
const WORKSHEET_PART_BYTES: u64 = 64 * 1024 * 1024;
const PACKAGE_BYTES: u64 = 512 * 1024 * 1024;

pub(super) fn package_budget(evidence: &Value) -> Result<u64> {
    let Some(limits) = evidence.get("inspection_limits") else {
        return Ok(LEGACY_PACKAGE_BYTES);
    };
    ensure!(
        limits.as_object().is_some_and(|object| object.len() == 5)
            && limits["version"].as_u64() == Some(1)
            && limits["policy"].as_str() == Some("canonical-worksheet-xml-limits-v1")
            && limits["metadata_part_bytes"].as_u64() == Some(METADATA_PART_BYTES)
            && limits["worksheet_part_bytes"].as_u64() == Some(WORKSHEET_PART_BYTES)
            && limits["package_bytes"].as_u64() == Some(PACKAGE_BYTES),
        "Unknown alias XML inspection limits"
    );
    Ok(PACKAGE_BYTES)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn limits() -> Value {
        json!({
            "version": 1,
            "policy": "canonical-worksheet-xml-limits-v1",
            "metadata_part_bytes": METADATA_PART_BYTES,
            "worksheet_part_bytes": WORKSHEET_PART_BYTES,
            "package_bytes": PACKAGE_BYTES,
        })
    }

    #[test]
    fn legacy_evidence_keeps_its_original_package_limit() -> Result<()> {
        assert_eq!(package_budget(&json!({}))?, LEGACY_PACKAGE_BYTES);
        assert!(package_budget(&json!({"inspection_limits": null})).is_err());
        Ok(())
    }

    #[test]
    fn only_the_closed_resource_envelope_expands_the_limit() -> Result<()> {
        let evidence = json!({"inspection_limits": limits()});
        assert_eq!(package_budget(&evidence)?, PACKAGE_BYTES);
        for (field, value) in [
            ("version", json!(true)),
            ("version", json!(1.0)),
            ("version", json!(2)),
            ("policy", json!("unbounded")),
            ("metadata_part_bytes", json!(WORKSHEET_PART_BYTES)),
            ("worksheet_part_bytes", json!(METADATA_PART_BYTES)),
            ("package_bytes", json!(PACKAGE_BYTES + 1)),
            ("package_bytes", json!("536870912")),
        ] {
            let mut altered = evidence.clone();
            altered["inspection_limits"][field] = value;
            assert!(package_budget(&altered).is_err(), "{field}");
        }
        let mut extra = evidence.clone();
        extra["inspection_limits"]["extra"] = json!(0);
        assert!(package_budget(&extra).is_err());
        Ok(())
    }

    #[test]
    fn actual_alias_validation_keeps_both_package_boundaries() -> Result<()> {
        let mut evidence = json!({
            "version": 5,
            "policy": "closed-inactive-external-cache-name-dependencies-v5",
            "status": "renamed_unused_aliases",
            "reason": "closed-inactive-external-cache-name-dependencies-v5",
            "inspected_xml_parts": 32,
            "inspected_xml_bytes": LEGACY_PACKAGE_BYTES + 1,
            "constant_formulas": 0,
            "independent_external_cache_parts": 6,
            "renamed_names": 1,
            "renames": [{
                "original_name": "Print_Area",
                "local_sheet_index": 0,
                "replacement": "_DSV_unused_Print_Area_S0_123456abcdef",
                "expression_sha256": "a".repeat(64),
            }],
            "source_sha256": "b".repeat(64),
            "prepared_sha256": "c".repeat(64),
        });
        assert!(super::super::validate_unused_print_alias_preparation(&evidence).is_err());
        evidence["inspection_limits"] = limits();
        super::super::validate_unused_print_alias_preparation(&evidence)?;
        evidence["inspected_xml_bytes"] = json!(PACKAGE_BYTES);
        super::super::validate_unused_print_alias_preparation(&evidence)?;
        evidence["inspected_xml_bytes"] = json!(PACKAGE_BYTES + 1);
        assert!(super::super::validate_unused_print_alias_preparation(&evidence).is_err());
        Ok(())
    }
}

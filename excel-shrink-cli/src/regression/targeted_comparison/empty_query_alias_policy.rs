//! Validate the reported, independently qualified empty-query alias domain.
use anyhow::{ensure, Context, Result};
use serde_json::Value;

pub(super) const PARTS: [(&str, &str); 3] = [
    (
        "customXml/_rels/item1.xml.rels",
        "80482f86e196171d66001e0e74d1900408a3aaf2463e54005d251b5f2db9a0b0",
    ),
    (
        "customXml/item1.xml",
        "40cfaa41c6bd941d4b518d27690e65f9ec074d0a87cbc39c7f99f9687b1a4afb",
    ),
    (
        "customXml/itemProps1.xml",
        "bd10dc32afce1fdd3893476a67f9b030a2121c2ff40daf67ff22b1ea7c2234f9",
    ),
];

pub(super) fn validate(evidence: &Value) -> Result<()> {
    ensure!(
        evidence["independent_empty_query_parts"].as_u64() == Some(3)
            && evidence["empty_query_domain"].as_str() == Some("observed-empty-query-mashup-v1"),
        "Unknown empty-query alias domain"
    );
    let parts = evidence["empty_query_parts_sha256"]
        .as_object()
        .context("Missing empty-query part identities")?;
    ensure!(
        parts.len() == PARTS.len()
            && PARTS
                .iter()
                .all(|(path, hash)| parts.get(*path).and_then(Value::as_str) == Some(*hash)),
        "Empty-query source parts differ"
    );
    ensure!(
        evidence["independent_external_cache_parts"]
            .as_u64()
            .is_some_and(|count| count <= 4096),
        "Unbounded empty-query external cache catalogue"
    );
    let bytes = evidence["inspected_xml_bytes"]
        .as_u64()
        .context("Missing empty-query XML inspection size")?;
    let mut total = 0_u64;
    for key in [
        "constant_formulas",
        "independent_conditional_formulas",
        "independent_local_formulas",
        "independent_chart_references",
        "independent_shared_formulas",
    ] {
        let count = evidence[key]
            .as_u64()
            .context("Missing empty-query formula count")?;
        ensure!(count <= bytes, "Unbounded empty-query formula count");
        total = total
            .checked_add(count)
            .context("Empty-query formula count overflow")?;
    }
    ensure!(
        total <= bytes,
        "Unbounded composed empty-query formula inventory"
    );
    Ok(())
}

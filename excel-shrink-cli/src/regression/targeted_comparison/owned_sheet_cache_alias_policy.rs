//! Validate the explicit-member name-dependency domain, not formula values.
use anyhow::{ensure, Context, Result};
use serde_json::Value;

pub(super) const DOMAIN_FIELDS: [&str; 7] = [
    "name_dependency_domain",
    "owned_scalar_expressions",
    "owned_shared_nodes",
    "owned_extended_error_comparisons",
    "overlapping_shared_rectangles",
    "shared_node_budget_per_worksheet",
    "shared_rectangle_cell_budget",
];

pub(super) fn validate(evidence: &Value) -> Result<()> {
    ensure!(
        evidence["name_dependency_domain"].as_str() == Some("explicit-sheet-cache-consumers-v1")
            && evidence["shared_node_budget_per_worksheet"].as_u64() == Some(16_384)
            && evidence["shared_rectangle_cell_budget"].as_u64() == Some(4096),
        "Unknown explicit sheet/cache dependency domain"
    );
    ensure!(
        evidence["independent_external_cache_parts"]
            .as_u64()
            .is_some_and(|count| count > 0 && count <= 4096)
            && evidence["constant_formulas"].as_u64() == Some(0),
        "Explicit sheet/cache policy has no owned cache or claims a legacy formula count"
    );
    let bytes = evidence["inspected_xml_bytes"]
        .as_u64()
        .context("Missing explicit sheet/cache inspection size")?;
    let mut total = 0_u64;
    for key in [
        "owned_scalar_expressions",
        "owned_shared_nodes",
        "owned_extended_error_comparisons",
    ] {
        let count = evidence[key]
            .as_u64()
            .context("Missing explicit sheet/cache formula inventory")?;
        ensure!(count <= bytes, "Unbounded explicit formula count");
        total = total.checked_add(count).context("Formula count overflow")?;
    }
    ensure!(
        total > 0
            && total <= bytes
            && evidence["owned_extended_error_comparisons"]
                .as_u64()
                .is_some_and(|count| count > 0),
        "Explicit policy has no bounded typed extension consumers"
    );
    let overlaps = evidence["overlapping_shared_rectangles"]
        .as_u64()
        .context("Missing observed shared rectangle overlaps")?;
    let shared = evidence["owned_shared_nodes"].as_u64().unwrap_or(0);
    let pair_bound = shared
        .checked_mul(shared)
        .context("Shared overlap bound overflow")?;
    ensure!(
        overlaps <= bytes && overlaps <= pair_bound,
        "Unbounded shared rectangle overlap inventory"
    );
    Ok(())
}

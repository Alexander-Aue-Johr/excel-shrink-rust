//! Limit a closed color scale's display footprint, never its aggregate inputs.
use super::{formulas, Block, Rect, Sheet};
use crate::regression::xml_views::{Attributes, Tag};
use anyhow::Result;

/// Unknown color-scale/color attributes do not certify a blank display tail.
pub(in crate::regression::targeted_comparison) fn attributes_supported(tag: Tag<'_>) -> Result<bool> {
    let allowed: &[&[u8]] = match tag.name {
        b"colorScale" => &[],
        b"color" => &[b"rgb", b"theme", b"tint", b"indexed", b"auto"],
        _ => return Ok(true),
    };
    for attribute in Attributes::new(tag.attrs) {
        let (name, _) = attribute?;
        if name == b"xmlns" || name.starts_with(b"xmlns:") {
            continue;
        }
        if !allowed.contains(&name) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// A color scale paints numeric cells, not an unserialized empty tail. Keep
/// every serialized value/formula plus a one-cell margin from both states.
/// Other CF blocks and ordinary layout changes retain their own candidates.
pub(super) fn display_extent(block: &Block, before: &Sheet, after: &Sheet) -> Option<Rect> {
    if !before.value_namespace_supported
        || !after.value_namespace_supported
        || !before.cells.has_bounded_color_scale_extent()
        || !after.cells.has_bounded_color_scale_extent()
        || block.rules.is_empty()
        || !block.rules.iter().all(|rule| {
            rule.attributes.get("type").map(String::as_str) == Some("colorScale")
                && !rule.attributes.contains_key("dxfId")
                && matches!(rule.thresholds.len(), 2 | 3)
                && formulas::whole_area_rule(rule)
        })
    {
        return None;
    }
    let bounds = [before.cells.content_bounds(), after.cells.content_bounds()]
        .into_iter()
        .flatten()
        .reduce(|left, right| super::super::content_bounds::Rectangle {
            top: left.top.min(right.top),
            left: left.left.min(right.left),
            bottom: left.bottom.max(right.bottom),
            right: left.right.max(right.right),
        })?;
    Some(Rect {
        top: bounds.top.saturating_sub(1).max(1),
        left: bounds.left.saturating_sub(1).max(1),
        bottom: bounds.bottom.saturating_add(1).min(1_048_576),
        right: bounds.right.saturating_add(1).min(16_384),
    })
}

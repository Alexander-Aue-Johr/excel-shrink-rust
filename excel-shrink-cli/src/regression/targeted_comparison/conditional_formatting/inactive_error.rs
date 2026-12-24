//! Constant error expressions never apply a differential format or stop later rules.
use super::formulas;
use crate::regression::cf_inventory::scan::{Block, Rule};

/// Deliberately narrower than input independence: row parity and ISERROR can be true.
pub(in crate::regression::targeted_comparison) fn block(block: &Block) -> bool {
    block.qualified_name == "conditionalFormatting"
        && block.attributes.keys().all(|key| key == "sqref")
        && block
            .child_elements
            .iter()
            .all(|name| matches!(name.as_str(), "cfRule" | "formula"))
        && !block.rules.is_empty()
        && block.rules.iter().all(rule)
}

fn rule(rule: &Rule) -> bool {
    if rule.truncated_formula
        || rule.formula_cdata
        || rule.formulas.len() != 1
        || rule.attributes.get("type").map(String::as_str) != Some("expression")
        || rule
            .attributes
            .keys()
            .any(|key| !["type", "dxfId", "priority", "stopIfTrue"].contains(&key.as_str()))
        || rule.child_elements.iter().any(|name| name != "formula")
    {
        return false;
    }
    let Some(formula) = formulas::decode_entities(&rule.formulas[0]) else {
        return false;
    };
    let formula = formula.trim_ascii();
    let formula = formula.strip_prefix('=').unwrap_or(formula).trim_ascii();
    formula.eq_ignore_ascii_case("#REF!") || formula.eq_ignore_ascii_case("#DIV/0!")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_closed_error_expressions_are_always_inactive() -> anyhow::Result<()> {
        for (formula, expected) in [
            ("#REF!", true),
            (" #DIV/0! ", true),
            ("= #div/0!", true),
            ("&#35;REF!", true),
            ("&amp;#35;REF!", false),
            ("#DIV/0!+A1", false),
            ("#REF!=A1", false),
            ("ISERROR(#REF!)", false),
            ("IFERROR(#DIV/0!,TRUE)", false),
            ("MOD(ROW(),2)=0", false),
            ("1", false),
            ("0", false),
            ("Other!#REF!", false),
        ] {
            let xml = format!(
                r#"<worksheet><conditionalFormatting sqref="A1:A1048576"><cfRule type="expression" priority="1"><formula>{formula}</formula></cfRule></conditionalFormatting></worksheet>"#
            );
            let mut blocks = Vec::new();
            crate::regression::cf_inventory::scan::scan(xml.as_bytes(), &mut blocks, 128, 16)?;
            assert_eq!(block(&blocks[0]), expected, "{formula}");
            blocks[0].attributes.insert("pivot".into(), "1".into());
            assert!(!block(&blocks[0]));
            blocks[0].attributes.remove("pivot");
            blocks[0].rules[0]
                .attributes
                .insert("operator".into(), "equal".into());
            assert!(!block(&blocks[0]));
            blocks[0].rules[0].attributes.remove("operator");
            blocks[0].rules[0].formula_cdata = true;
            assert!(!block(&blocks[0]));
        }
        Ok(())
    }
}

//! Resolve the column-layout prefix that can position a conditional-format area.
use super::style_identity::StyleIdentity;
use crate::regression::xml_views::{Attributes, Kind, Tag};
use anyhow::Result;
use std::collections::BTreeMap;

type Properties = BTreeMap<Vec<u8>, Vec<u8>>;

fn has_explicit_width(properties: &Properties) -> bool {
    properties.get(b"width".as_slice()).is_some_and(|width| {
        std::str::from_utf8(width)
            .ok()
            .and_then(|width| width.parse::<f64>().ok())
            .is_some_and(|width| width.is_finite() && width >= 0.0)
    }) && properties.get(b"bestFit".as_slice())
        .is_none_or(|value| matches!(value.as_slice(), b"0" | b"1" | b"false" | b"true"))
        && properties.get(b"customWidth".as_slice())
            .is_none_or(|value| matches!(value.as_slice(), b"0" | b"1" | b"false" | b"true"))
}

fn has_fixed_width(properties: &Properties) -> bool {
    has_explicit_width(properties) && properties.get(b"bestFit".as_slice())
        .is_none_or(|value| matches!(value.as_slice(), b"0" | b"false"))
}

#[derive(Clone)]
struct Run {
    first: u32,
    last: u32,
    properties: Properties,
}

#[derive(Clone, Default)]
pub(super) struct ColumnLayout {
    runs: Vec<Run>,
    resolved: bool,
}

impl ColumnLayout {
    /// Unknown or overlapping definitions cannot support a background-extent proof.
    pub fn is_resolved(&self) -> bool {
        self.resolved
    }

    /// Every column must have a known serialized width, including best-fit columns.
    /// Best fit records a non-default current width; this does not ignore changes
    /// to that width or its inputs. Gaps and unknown definitions remain unresolved.
    pub fn all_widths_explicitly_defined(&self) -> bool {
        if !self.resolved {
            return false;
        }
        let mut next_column = 1;
        for run in &self.runs {
            if run.first != next_column {
                return false;
            }
            if !has_explicit_width(&run.properties) {
                return false;
            }
            next_column = run.last + 1;
        }
        next_column == 16_385
    }

    /// Only a parsed worksheet can establish that an absent column definition is known.
    pub fn new() -> Self {
        Self {
            runs: Vec::new(),
            resolved: true,
        }
    }

    /// Keep all supported properties and resolve style IDs through their actual formats.
    pub fn observe(&mut self, tag: Tag<'_>, styles: &StyleIdentity) -> Result<()> {
        let number = |key| -> Result<Option<u32>> {
            Ok(tag
                .attr(key)?
                .and_then(|value| std::str::from_utf8(value).ok()?.parse().ok()))
        };
        let (Some(first), Some(last)) = (number(b"min")?, number(b"max")?) else {
            self.resolved = false;
            return Ok(());
        };
        if tag.kind != Kind::Empty || first == 0 || first > last || last > 16_384 {
            self.resolved = false;
            return Ok(());
        }
        let mut properties = Properties::new();
        for attribute in Attributes::new(tag.attrs) {
            let (key, value) = attribute?;
            if key == b"min" || key == b"max" {
                continue;
            }
            if ![
                b"width".as_slice(),
                b"style",
                b"customWidth",
                b"bestFit",
                b"hidden",
                b"outlineLevel",
                b"collapsed",
                b"phonetic",
            ]
            .contains(&key)
            {
                self.resolved = false;
                return Ok(());
            }
            let value = if key == b"style" {
                styles.index_text(value)?.into_bytes()
            } else {
                value.to_vec()
            };
            if properties.insert(key.to_vec(), value).is_some() {
                self.resolved = false;
            }
        }
        // With an explicit fixed width, customWidth records how that width was set.
        // Keep it when auto-fit or unresolved values could affect width selection.
        if has_fixed_width(&properties)
            && properties
                .get(b"customWidth".as_slice())
                .is_some_and(|value| matches!(value.as_slice(), b"0" | b"1" | b"false" | b"true"))
        {
            properties.remove(b"customWidth".as_slice());
        }
        if let Some(previous) = self.runs.last_mut() {
            if previous.last >= first {
                self.resolved = false;
            }
            if previous.last + 1 == first && previous.properties == properties {
                previous.last = last;
                return Ok(());
            }
        }
        self.runs.push(Run {
            first,
            last,
            properties,
        });
        Ok(())
    }

    /// Columns through the area's right edge determine its width and horizontal position.
    /// Later columns do not change this prefix. Unknown metadata cannot prove equality.
    pub fn same_prefix(&self, other: &Self, through: u32) -> bool {
        self.resolved && other.resolved && self.prefix(through).eq(other.prefix(through))
    }

    /// Resolve at most Excel's 16,384 columns with two linear run cursors.
    /// Unknown definitions require the caller's conservative content fallback.
    pub fn changed_spans(&self, other: &Self, through: u32) -> Option<Vec<(u32, u32)>> {
        if !self.resolved || !other.resolved || through > 16_384 {
            return None;
        }
        let (mut left, mut right) = (0, 0);
        let mut spans: Vec<(u32, u32)> = Vec::new();
        for column in 1..=through {
            let a = self.properties_at(column, &mut left);
            let b = other.properties_at(column, &mut right);
            if a == b {
                continue;
            }
            if let Some(last) = spans.last_mut().filter(|last| last.1 + 1 == column) {
                last.1 = column;
            } else {
                spans.push((column, column));
            }
        }
        Some(spans)
    }

    /// Resolve one changed default format only when every other column property agrees.
    pub fn single_style_change(
        &self,
        other: &Self,
        through: u32,
    ) -> Option<(u16, Vec<u8>, Vec<u8>)> {
        if !self.resolved || !other.resolved || through > 16_384 {
            return None;
        }
        let (mut left, mut right) = (0, 0);
        let mut changed = None;
        for column in 1..=through {
            let a = self.properties_at(column, &mut left);
            let b = other.properties_at(column, &mut right);
            if a == b {
                continue;
            }
            let (a, b) = (a?, b?);
            if changed.is_some()
                || !has_explicit_width(a)
                || !has_explicit_width(b)
                || a.iter()
                    .filter(|(key, _)| key.as_slice() != b"style")
                    .ne(b.iter().filter(|(key, _)| key.as_slice() != b"style"))
            {
                return None;
            }
            changed = Some((
                column as u16,
                a.get(b"style".as_slice())?.clone(),
                b.get(b"style".as_slice())?.clone(),
            ));
        }
        changed
    }

    fn properties_at(&self, column: u32, index: &mut usize) -> Option<&Properties> {
        while self.runs.get(*index).is_some_and(|run| run.last < column) {
            *index += 1;
        }
        self.runs
            .get(*index)
            .filter(|run| run.first <= column)
            .map(|run| &run.properties)
    }

    fn prefix(&self, through: u32) -> impl Iterator<Item = (u32, u32, &Properties)> {
        self.runs
            .iter()
            .filter(move |run| run.first <= through)
            .map(move |run| (run.first, run.last.min(through), &run.properties))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::regression::xml_views::Reader;

    #[test]
    fn default_width_requires_complete_resolved_explicit_column_coverage() -> Result<()> {
        for xml in [
            r#"<cols><col min="1" max="16384" width="10"/></cols>"#,
            r#"<cols><col min="1" max="16384" width="10" bestFit="1"/></cols>"#,
            r#"<cols><col min="1" max="2" width="10"/><col min="3" max="16384" width="12" bestFit="false"/></cols>"#,
        ] {
            assert!(columns(xml.as_bytes())?.all_widths_explicitly_defined());
        }
        for xml in [
            r#"<cols/>"#,
            r#"<cols><col min="1" max="16383" width="10"/></cols>"#,
            r#"<cols><col min="2" max="16384" width="10"/></cols>"#,
            r#"<cols><col min="1" max="2" width="10"/><col min="4" max="16384" width="10"/></cols>"#,
            r#"<cols><col min="1" max="16384"/></cols>"#,
            r#"<cols><col min="1" max="16384" width="10" bestFit="unknown"/></cols>"#,
            r#"<cols><col min="1" max="16384" width="10" customWidth="unknown"/></cols>"#,
            r#"<cols><col min="1" max="16384" width="NaN"/></cols>"#,
            r#"<cols><col min="1" max="16384" width="-1"/></cols>"#,
            r#"<cols><col min="1" max="16384" width="10" unknown="1"/></cols>"#,
            r#"<cols><col min="1" max="4" width="10"/><col min="4" max="16384" width="10"/></cols>"#,
        ] {
            assert!(!columns(xml.as_bytes())?.all_widths_explicitly_defined(), "{xml}");
        }
        assert!(!ColumnLayout::default().all_widths_explicitly_defined());
        Ok(())
    }

    #[test]
    fn explicit_fixed_width_ignores_width_provenance_flag() -> Result<()> {
        let original = columns(br#"<cols><col min="1" max="4" width="9.140625"/></cols>"#)?;
        let saved =
            columns(br#"<cols><col min="1" max="4" width="9.140625" customWidth="1"/></cols>"#)?;
        assert!(original.same_prefix(&saved, 4));
        assert_eq!(original.changed_spans(&saved, 4), Some(Vec::new()));
        for (before, after) in [
            (
                br#"<cols><col min="1" max="4"/></cols>"#.as_slice(),
                br#"<cols><col min="1" max="4" customWidth="1"/></cols>"#.as_slice(),
            ),
            (
                br#"<cols><col min="1" max="4" width="12" bestFit="1"/></cols>"#,
                br#"<cols><col min="1" max="4" width="12" bestFit="1" customWidth="1"/></cols>"#,
            ),
            (
                br#"<cols><col min="1" max="4" width="NaN"/></cols>"#,
                br#"<cols><col min="1" max="4" width="NaN" customWidth="1"/></cols>"#,
            ),
            (
                br#"<cols><col min="1" max="4" width="12"/></cols>"#,
                br#"<cols><col min="1" max="4" width="13" customWidth="1"/></cols>"#,
            ),
            (
                br#"<cols><col min="1" max="4" width="12"/></cols>"#,
                br#"<cols><col min="1" max="4" width="12" customWidth="unknown"/></cols>"#,
            ),
        ] {
            assert!(!columns(before)?.same_prefix(&columns(after)?, 4));
        }
        Ok(())
    }

    #[test]
    fn changed_columns_resolve_gaps_and_equivalent_run_partitions() -> Result<()> {
        let a = columns(br#"<cols><col min="1" max="4" width="12"/></cols>"#)?;
        let b = columns(
            br#"<cols><col min="1" max="2" width="12"/><col min="3" max="4" width="12"/></cols>"#,
        )?;
        assert_eq!(a.changed_spans(&b, 10), Some(Vec::new()));
        let changed = columns(
            br#"<cols><col min="1" max="2" width="12"/><col min="4" max="5" width="14"/></cols>"#,
        )?;
        assert_eq!(a.changed_spans(&changed, 10), Some(vec![(3, 5)]));
        assert_eq!(a.changed_spans(&ColumnLayout::default(), 10), None);
        assert_eq!(a.changed_spans(&changed, 2), Some(Vec::new()));
        Ok(())
    }

    fn columns(xml: &[u8]) -> Result<ColumnLayout> {
        let mut result = ColumnLayout::new();
        let mut reader = Reader::<32>::new(xml)?;
        while let Some(tag) = reader.next()? {
            if tag.name == b"col" {
                result.observe(tag, &StyleIdentity::default())?;
            }
        }
        Ok(result)
    }

    #[test]
    fn columns_after_the_scope_do_not_change_its_prefix() -> Result<()> {
        let a = columns(br#"<cols><col min="1" max="62" width="12"/><col min="63" max="71" width="15"/></cols>"#)?;
        let b = columns(br#"<cols><col width="12" min="1" max="62"/><col min="63" max="71" width="10"/></cols>"#)?;
        assert!(a.same_prefix(&b, 49));
        assert!(!a.same_prefix(&b, 63));
        let split = columns(br#"<cols><col min="1" max="20" width="12"/><col min="21" max="62" width="12"/></cols>"#)?;
        assert!(a.same_prefix(&split, 49));
        Ok(())
    }

    #[test]
    fn earlier_columns_hidden_state_and_unresolved_metadata_keep_the_fallback() -> Result<()> {
        let a = columns(br#"<cols><col min="1" max="20" width="12"/></cols>"#)?;
        for xml in [
            br#"<cols><col min="1" max="20" width="13"/></cols>"#.as_slice(),
            br#"<cols><col min="1" max="20" width="12" hidden="1"/></cols>"#,
            br#"<cols><col min="1" max="20" width="12"/><col min="63" max="71" unknown="1"/></cols>"#,
            br#"<cols><col min="1" max="20" width="12"/><col min="63" max="10"/></cols>"#,
            br#"<cols><col min="1" max="20" width="12"/><col min="10" max="30" width="12"/></cols>"#,
        ] {
            assert!(!a.same_prefix(&columns(xml)?, 15));
        }
        assert!(!a.same_prefix(&ColumnLayout::default(), 15));
        Ok(())
    }
}

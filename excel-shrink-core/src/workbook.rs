use crate::error::Result;
use crate::models::{CleanupCause, CleanupStats};
use bstr::ByteSlice;
use regex::bytes::{Captures, Regex};
use std::borrow::Cow;
use std::collections::HashSet;
use std::ops::Range;
use tracing::debug;

#[derive(Debug, PartialEq, Eq, Hash, Clone)]
struct DefinedName {
    name: Vec<u8>,
    definition: DefinitionIdentity,
}

#[derive(Debug, PartialEq, Eq, Hash, Clone)]
struct DefinitionIdentity {
    local_sheet_id: Vec<u8>,
    expression: Vec<u8>,
    attributes: Vec<(Vec<u8>, Vec<u8>)>,
}

#[derive(Default)]
struct KnownDefinedNames {
    print_area: HashSet<DefinitionIdentity>,
    xlnm_print_area: HashSet<DefinitionIdentity>,
    print_titles: HashSet<DefinitionIdentity>,
    xlnm_print_titles: HashSet<DefinitionIdentity>,
    filter_database: HashSet<DefinitionIdentity>,
    xlnm_filter_database: HashSet<DefinitionIdentity>,
    database: HashSet<DefinitionIdentity>,
    xlnm_database: HashSet<DefinitionIdentity>,
}

impl KnownDefinedNames {
    fn record(&mut self, defined_name: DefinedName) {
        let definition = defined_name.definition;
        match defined_name.name.as_slice() {
            b"Print_Area" => self.print_area.insert(definition),
            b"_xlnm.Print_Area" => self.xlnm_print_area.insert(definition),
            b"Print_Titles" => self.print_titles.insert(definition),
            b"_xlnm.Print_Titles" => self.xlnm_print_titles.insert(definition),
            b"_FilterDatabase" => self.filter_database.insert(definition),
            b"_xlnm._FilterDatabase" => self.xlnm_filter_database.insert(definition),
            b"Database" => self.database.insert(definition),
            b"_xlnm.Database" => self.xlnm_database.insert(definition),
            _ => false,
        };
    }

    fn duplicates(self) -> HashSet<DefinedName> {
        let mut duplicates = HashSet::new();
        mark_duplicates(
            self.print_area,
            &self.xlnm_print_area,
            b"Print_Area",
            &mut duplicates,
        );
        mark_duplicates(
            self.print_titles,
            &self.xlnm_print_titles,
            b"Print_Titles",
            &mut duplicates,
        );
        mark_duplicates(
            self.filter_database,
            &self.xlnm_filter_database,
            b"_FilterDatabase",
            &mut duplicates,
        );
        mark_duplicates(
            self.database,
            &self.xlnm_database,
            b"Database",
            &mut duplicates,
        );
        duplicates
    }
}

pub fn clean_workbook(workbook_xml_bytes: &[u8]) -> Result<Vec<u8>> {
    let mut stats = CleanupStats::default();
    clean_workbook_with_stats(workbook_xml_bytes, &mut stats)
}

pub fn clean_workbook_with_stats(
    workbook_xml_bytes: &[u8],
    stats: &mut CleanupStats,
) -> Result<Vec<u8>> {
    let Some(content_range) = find_defined_names_content(workbook_xml_bytes) else {
        return Ok(workbook_xml_bytes.to_vec());
    };
    let content = &workbook_xml_bytes[content_range.clone()];
    let duplicates = collect_defined_names(content)?.duplicates();

    if duplicates.is_empty() {
        return Ok(workbook_xml_bytes.to_vec());
    }

    let cleaned_content = remove_duplicate_defined_names(content, &duplicates, stats)?;
    Ok(replace_defined_names_content(
        workbook_xml_bytes,
        content_range,
        &cleaned_content,
    ))
}

fn find_defined_names_content(workbook_xml: &[u8]) -> Option<Range<usize>> {
    let block_start = workbook_xml.find(b"<definedNames")?;
    let content_start = block_start + workbook_xml[block_start..].find(b">")? + 1;
    let content_end = content_start + workbook_xml[content_start..].find(b"</definedNames>")?;
    Some(content_start..content_end)
}

fn collect_defined_names(content: &[u8]) -> Result<KnownDefinedNames> {
    let pattern = Regex::new(DEFINED_NAME_PATTERN)?;
    let mut known = KnownDefinedNames::default();

    for captures in pattern.captures_iter(content) {
        if let Some(defined_name) = defined_name_from_captures(&captures) {
            known.record(defined_name);
        }
    }

    Ok(known)
}

fn mark_duplicates(
    unprefixed_definitions: HashSet<DefinitionIdentity>,
    prefixed_definitions: &HashSet<DefinitionIdentity>,
    unprefixed_name: &[u8],
    duplicates: &mut HashSet<DefinedName>,
) {
    duplicates.extend(
        unprefixed_definitions
            .into_iter()
            .filter(|definition| prefixed_definitions.contains(definition))
            .map(|definition| DefinedName {
                name: unprefixed_name.to_vec(),
                definition,
            }),
    );
}

fn remove_duplicate_defined_names<'a>(
    content: &'a [u8],
    duplicates: &HashSet<DefinedName>,
    stats: &mut CleanupStats,
) -> Result<Cow<'a, [u8]>> {
    let pattern = Regex::new(DEFINED_NAME_PATTERN)?;
    let cleaned = pattern.replace_all(content, |captures: &Captures| {
        replace_defined_name_match(captures, duplicates, stats)
    });
    Ok(cleaned)
}

fn replace_defined_name_match(
    captures: &Captures<'_>,
    duplicates: &HashSet<DefinedName>,
    stats: &mut CleanupStats,
) -> Vec<u8> {
    let complete_match = captures.get(0).unwrap().as_bytes();
    let Some(defined_name) = defined_name_from_captures(captures) else {
        return complete_match.to_vec();
    };

    if !duplicates.contains(&defined_name) {
        return complete_match.to_vec();
    }

    debug!(
        "Removing duplicate definedName: {:?}",
        String::from_utf8_lossy(&defined_name.name)
    );
    stats.record_removed(
        CleanupCause::WorkbookDefinedNameCleanup,
        complete_match.len(),
    );
    Vec::new()
}

const DEFINED_NAME_PATTERN: &str = r"(?s)<definedName\b([^>]*[^>/])>(.*?)</definedName>";

/// Only matching scope, expression bytes and other attributes prove redundancy.
/// Equivalent XML spellings may remain; we do not normalize formula expressions.
fn defined_name_from_captures(captures: &Captures<'_>) -> Option<DefinedName> {
    let mut name = None;
    let mut local_sheet_id = Vec::new();
    let mut scope_seen = false;
    let mut attributes = Vec::new();
    for attribute in crate::xml::attributes::Attributes::new(captures.get(1)?.as_bytes()) {
        let attribute = attribute.ok()?;
        match attribute.name {
            b"name" if name.is_none() => name = Some(attribute.value.to_vec()),
            b"localSheetId" if !scope_seen => {
                local_sheet_id = attribute.value.to_vec();
                scope_seen = true;
            }
            b"name" | b"localSheetId" => return None,
            _ => attributes.push((attribute.name.to_vec(), attribute.value.to_vec())),
        }
    }
    attributes.sort_unstable();
    Some(DefinedName {
        name: name?,
        definition: DefinitionIdentity {
            local_sheet_id,
            expression: captures.get(2)?.as_bytes().to_vec(),
            attributes,
        },
    })
}

fn replace_defined_names_content(
    workbook_xml: &[u8],
    content_range: Range<usize>,
    cleaned_content: &[u8],
) -> Vec<u8> {
    let mut output = Vec::with_capacity(workbook_xml.len());
    output.extend_from_slice(&workbook_xml[..content_range.start]);
    output.extend_from_slice(cleaned_content);
    output.extend_from_slice(&workbook_xml[content_range.end..]);
    output
}

#[cfg(test)]
mod scope_tests {
    use super::*;

    #[test]
    fn aliases_with_different_definitions_are_preserved() -> Result<()> {
        for name in ["Print_Area", "Print_Titles", "_FilterDatabase", "Database"] {
            let xml = format!(
                r#"<workbook><definedNames>
                    <definedName name="{name}" localSheetId="0">Sheet1!$A$1:$B$2</definedName>
                    <definedName name="_xlnm.{name}" localSheetId="0">Sheet1!$A$1:$B$3</definedName>
                </definedNames></workbook>"#
            );
            assert_eq!(clean_workbook(xml.as_bytes())?, xml.as_bytes(), "{name}");
        }
        Ok(())
    }

    #[test]
    fn matching_reference_does_not_discard_different_name_metadata() -> Result<()> {
        let xml = br#"<workbook><definedNames>
            <definedName name="Print_Area" localSheetId="0" hidden="1">Sheet1!$A$1</definedName>
            <definedName name="_xlnm.Print_Area" localSheetId="0">Sheet1!$A$1</definedName>
        </definedNames></workbook>"#;
        assert_eq!(clean_workbook(xml)?, xml);
        Ok(())
    }

    #[test]
    fn equivalent_definitions_ignore_attribute_order_and_quote_choice() -> Result<()> {
        for name in ["Print_Area", "Print_Titles", "_FilterDatabase", "Database"] {
            let alias = format!(
                r#"<definedName name="{name}" localSheetId="0" hidden="1" comment="keep">Sheet1!$A$1</definedName>"#
            );
            let xml = format!(
                r#"<workbook><definedNames>{alias}
                    <definedName comment='keep' hidden='1' localSheetId='0' name='_xlnm.{name}'>Sheet1!$A$1</definedName>
                </definedNames></workbook>"#
            );
            assert_eq!(
                clean_workbook(xml.as_bytes())?,
                xml.replace(&alias, "").as_bytes()
            );
        }
        Ok(())
    }

    #[test]
    fn aliases_on_different_sheets_are_not_duplicates_when_scope_precedes_name() -> Result<()> {
        let xml = br#"<workbook><definedNames><definedName localSheetId="1" name="Print_Area">Second!$A$1</definedName><definedName localSheetId="0" name="_xlnm.Print_Area">First!$A$1</definedName></definedNames></workbook>"#;
        assert_eq!(clean_workbook(xml)?, xml);
        Ok(())
    }

    #[test]
    fn equivalent_alias_scope_is_independent_of_attribute_order_and_quotes() -> Result<()> {
        let xml = br#"<workbook><definedNames><definedName localSheetId='0' name='Print_Area'>First!$A$1</definedName><definedName name="_xlnm.Print_Area" localSheetId="0">First!$A$1</definedName></definedNames></workbook>"#;
        let expected = br#"<workbook><definedNames><definedName name="_xlnm.Print_Area" localSheetId="0">First!$A$1</definedName></definedNames></workbook>"#;
        assert_eq!(clean_workbook(xml)?, expected);
        Ok(())
    }

    #[test]
    fn a_self_closing_name_does_not_consume_a_following_element() -> Result<()> {
        let xml = br#"<workbook><definedNames><definedName name="Print_Area" localSheetId="0"/><definedName name="Other">A1</definedName><definedName name="_xlnm.Print_Area" localSheetId="0">First!$A$1</definedName></definedNames></workbook>"#;
        assert_eq!(clean_workbook(xml)?, xml);
        Ok(())
    }
}

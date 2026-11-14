//! Recognize inactive list-validation metadata without qualifying other extensions.
use super::{
    conditional_formatting::{self, Rect},
    ole_metadata::namespaces::Namespaces,
};
use crate::regression::{
    streaming_xml::Event,
    xml_views::{Attributes, Kind, Tag},
};
use anyhow::Result;
use regex::bytes::Regex;
use std::sync::OnceLock;

const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const X14: &str = "http://schemas.microsoft.com/office/spreadsheetml/2009/9/main";
const XM: &str = "http://schemas.microsoft.com/office/excel/2006/main";
const REVISION: &str = "http://schemas.microsoft.com/office/spreadsheetml/2014/revision";

#[derive(Default)]
struct Rule {
    formulas: usize,
    values: usize,
    references: usize,
    areas: Vec<Rect>,
}

pub(super) struct ValidationExtensions {
    namespaces: Namespaces,
    supported: bool,
    extension_roots: usize,
    extensions: usize,
    containers: usize,
    declared_rules: usize,
    rules: usize,
    standard_containers: usize,
    standard_declared_rules: usize,
    standard_rules: usize,
    path: Vec<String>,
    text: Vec<u8>,
    current: Option<Rule>,
    areas: Vec<Rect>,
    selections: Vec<Rect>,
    selections_supported: bool,
}

impl Default for ValidationExtensions {
    fn default() -> Self {
        Self {
            namespaces: Namespaces::default(),
            supported: true,
            extension_roots: 0,
            extensions: 0,
            containers: 0,
            declared_rules: 0,
            rules: 0,
            standard_containers: 0,
            standard_declared_rules: 0,
            standard_rules: 0,
            path: Vec::new(),
            text: Vec::new(),
            current: None,
            areas: Vec::new(),
            selections: Vec::new(),
            selections_supported: true,
        }
    }
}

impl ValidationExtensions {
    pub fn observe(&mut self, event: &Event<'_>) -> Result<()> {
        if !self.supported {
            return Ok(());
        }
        let Event::Tag(tag) = event else {
            if self.path.is_empty() {
                return Ok(());
            }
            let bytes = match event {
                Event::Text(bytes) | Event::Cdata(bytes) => bytes,
                _ => unreachable!(),
            };
            if matches!(self.path.last().map(String::as_str), Some("f" | "sqref"))
                || (self.path.first().map(String::as_str) == Some("dataValidations")
                    && self.path.last().map(String::as_str) == Some("formula1"))
            {
                if self.text.len() + bytes.len() > 8192 {
                    self.supported = false;
                } else {
                    self.text.extend_from_slice(bytes);
                }
            } else if bytes.iter().any(|byte| !byte.is_ascii_whitespace()) {
                self.supported = false;
            }
            return Ok(());
        };
        self.namespaces.observe(*tag)?;
        if tag.kind == Kind::End {
            if !self.path.is_empty() {
                self.close(tag.local());
            }
            return Ok(());
        }
        if self.path.is_empty() {
            if tag.local() == b"selection" && tag.depth == 3 {
                let selection = tag
                    .attr(b"activeCell")?
                    // MS-OE376 2.1.677 specifies Excel's A1 default.
                    .map_or(Some("A1"), |value| std::str::from_utf8(value).ok())
                    .and_then(conditional_formatting::application_areas);
                if self.namespaces.element(tag.name)?.as_deref() != Some(MAIN)
                    || !selection.as_ref().is_some_and(|areas| {
                        areas.len() == 1
                            && areas[0].top == areas[0].bottom
                            && areas[0].left == areas[0].right
                    })
                    || self.selections.len() >= 16
                {
                    self.selections_supported = false;
                } else {
                    self.selections.extend(selection.unwrap());
                }
            }
            if !matches!(
                tag.local(),
                b"dataValidations" | b"extLst" | b"ext" | b"AlternateContent"
            ) {
                return Ok(());
            }
            if tag.depth != 1
                || (tag.local() == b"dataValidations" && self.standard_containers != 0)
                || (tag.local() != b"dataValidations"
                    && (tag.local() != b"extLst" || self.extension_roots != 0))
            {
                self.supported = false;
                return Ok(());
            }
            if tag.local() == b"extLst" {
                self.extension_roots += 1;
            }
        }
        self.path.push(std::str::from_utf8(tag.local())?.to_owned());
        let path = self.path.join("/");
        let expected_namespace = match path.as_str() {
            "extLst"
            | "extLst/ext"
            | "dataValidations"
            | "dataValidations/dataValidation"
            | "dataValidations/dataValidation/formula1" => MAIN,
            "extLst/ext/dataValidations"
            | "extLst/ext/dataValidations/dataValidation"
            | "extLst/ext/dataValidations/dataValidation/formula1" => X14,
            "extLst/ext/dataValidations/dataValidation/formula1/f"
            | "extLst/ext/dataValidations/dataValidation/sqref" => XM,
            _ => {
                self.supported = false;
                return Ok(());
            }
        };
        if self.namespaces.element(tag.name)?.as_deref() != Some(expected_namespace) {
            self.supported = false;
            return Ok(());
        }
        self.supported &= match path.as_str() {
            "dataValidations" => {
                self.standard_containers += 1;
                self.standard_declared_rules = tag
                    .attr(b"count")?
                    .and_then(|value| std::str::from_utf8(value).ok())
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(0);
                self.standard_containers == 1
                    && (1..=64).contains(&self.standard_declared_rules)
                    && self.standard_declared_rules + self.declared_rules <= 64
                    && allowed_attributes(*tag, &[b"count"])?
            }
            "dataValidations/dataValidation" => {
                let areas = tag
                    .attr(b"sqref")?
                    .and_then(|value| std::str::from_utf8(value).ok())
                    .and_then(conditional_formatting::application_areas)
                    .filter(|areas| !areas.is_empty() && areas.len() <= 32);
                let has_areas = areas.is_some();
                self.current = Some(Rule {
                    references: 1,
                    areas: areas.unwrap_or_default(),
                    ..Rule::default()
                });
                has_areas && self.list_attributes(*tag)?
            }
            "dataValidations/dataValidation/formula1" => {
                self.text.clear();
                let rule = self.current.as_mut().unwrap();
                rule.formulas += 1;
                rule.values += 1;
                rule.formulas == 1 && allowed_attributes(*tag, &[])?
            }
            "extLst" => allowed_attributes(*tag, &[])?,
            "extLst/ext" => {
                self.extensions += 1;
                self.extensions == 1
                    && allowed_attributes(*tag, &[b"uri"])?
                    && tag.attr(b"uri")?
                        == Some(b"{CCE6A557-97BC-4b89-ADB6-D9C93CAAB3DF}".as_slice())
            }
            "extLst/ext/dataValidations" => {
                self.containers += 1;
                self.declared_rules = tag
                    .attr(b"count")?
                    .and_then(|value| std::str::from_utf8(value).ok())
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(0);
                self.containers == 1
                    && (1..=64).contains(&self.declared_rules)
                    && self.standard_declared_rules + self.declared_rules <= 64
                    && allowed_attributes(*tag, &[b"count"])?
            }
            "extLst/ext/dataValidations/dataValidation" => {
                self.current = Some(Rule::default());
                self.list_attributes(*tag)?
            }
            "extLst/ext/dataValidations/dataValidation/formula1" => {
                self.current.as_mut().unwrap().formulas += 1;
                self.current.as_ref().unwrap().formulas == 1 && allowed_attributes(*tag, &[])?
            }
            _ => {
                self.text.clear();
                if tag.local() == b"f" {
                    self.current.as_mut().unwrap().values += 1;
                } else {
                    self.current.as_mut().unwrap().references += 1;
                }
                let rule = self.current.as_ref().unwrap();
                rule.values <= 1 && rule.references <= 1 && allowed_attributes(*tag, &[])?
            }
        };
        if tag.kind == Kind::Empty {
            self.close(tag.local());
        }
        Ok(())
    }

    fn list_attributes(&self, tag: Tag<'_>) -> Result<bool> {
        if tag.attr(b"type")? != Some(b"list".as_slice()) {
            return Ok(false);
        }
        for attribute in Attributes::new(tag.attrs) {
            let (key, value) = attribute?;
            match key {
                b"type" => {}
                b"sqref" if self.path.first().map(String::as_str) == Some("dataValidations") => {}
                b"allowBlank" | b"showInputMessage" | b"showErrorMessage"
                    if matches!(value, b"0" | b"1" | b"false" | b"true") => {}
                b"xr:uid"
                    if self.namespaces.element(key)?.as_deref() == Some(REVISION)
                        && value.len() == 38
                        && value[0] == b'{'
                        && value[37] == b'}'
                        && value[1..37]
                            .iter()
                            .all(|byte| byte.is_ascii_hexdigit() || *byte == b'-') => {}
                _ if key == b"xmlns" || key.starts_with(b"xmlns:") => {}
                _ => return Ok(false),
            }
        }
        Ok(true)
    }

    fn close(&mut self, local: &[u8]) {
        match local {
            b"f" => self.supported &= list_source_is_reference(&self.text),
            b"formula1" if self.path.first().map(String::as_str) == Some("dataValidations") => {
                self.supported &= list_source_is_reference(&self.text)
                    || local_list_source_is_reference(&self.text);
            }
            b"sqref" => {
                let areas = std::str::from_utf8(&self.text)
                    .ok()
                    .and_then(conditional_formatting::application_areas);
                if let Some(areas) = areas.filter(|areas| !areas.is_empty() && areas.len() <= 32) {
                    self.current.as_mut().unwrap().areas = areas;
                } else {
                    self.supported = false;
                }
            }
            b"dataValidation" => {
                let rule = self.current.take().unwrap();
                self.supported &= rule.formulas == 1
                    && rule.values == 1
                    && rule.references == 1
                    && !rule.areas.is_empty();
                self.areas.extend(rule.areas);
                if self.path.first().map(String::as_str) == Some("dataValidations") {
                    self.standard_rules += 1;
                    self.supported &= self.standard_rules <= self.standard_declared_rules;
                } else {
                    self.rules += 1;
                    self.supported &= self.rules <= self.declared_rules;
                }
            }
            _ => {}
        }
        self.path.pop();
    }

    /// Range image capture preserves the recorded active cell. A list outside
    /// every active selection contributes no visible dropdown or input prompt.
    /// Keep its metadata in layout comparisons and retain the rebuild blockers.
    pub fn background_supported(&self) -> bool {
        self.supported
            && self.path.is_empty()
            && ((self.extension_roots == 0 && self.standard_containers == 0)
                || ((self.extension_roots == 0
                    || (self.extensions == 1
                        && self.containers == 1
                        && self.rules == self.declared_rules))
                    && (self.standard_containers == 0
                        || (self.standard_containers == 1
                            && self.standard_rules == self.standard_declared_rules))
                    && self.selections_supported
                    && !self.selections.is_empty()
                    && self.selections.iter().all(|cell| {
                        self.areas.iter().all(|area| {
                            cell.top < area.top
                                || cell.top > area.bottom
                                || cell.left < area.left
                                || cell.left > area.right
                        })
                    })))
    }

    pub fn qualified_extensions(&self) -> bool {
        self.extension_roots > 0 && self.background_supported()
    }

    pub fn qualified_standard(&self) -> bool {
        self.standard_containers > 0 && self.background_supported()
    }
}

fn local_list_source_is_reference(bytes: &[u8]) -> bool {
    let bytes = bytes.trim_ascii();
    let bytes = bytes.strip_prefix(b"=").unwrap_or(bytes);
    std::str::from_utf8(bytes)
        .ok()
        .and_then(conditional_formatting::application_areas)
        .is_some_and(|areas| areas.len() == 1)
}

fn allowed_attributes(tag: Tag<'_>, allowed: &[&[u8]]) -> Result<bool> {
    for attribute in Attributes::new(tag.attrs) {
        let (key, _) = attribute?;
        if key != b"xmlns" && !key.starts_with(b"xmlns:") && !allowed.contains(&key) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Keep this family to direct, in-workbook A1 list sources.
fn list_source_is_reference(bytes: &[u8]) -> bool {
    if bytes.contains(&b'&') {
        return false;
    }
    static SOURCE: OnceLock<Regex> = OnceLock::new();
    let pattern = SOURCE.get_or_init(|| Regex::new(
        r"\A=?(?:[A-Za-z_][A-Za-z0-9_.]*|'(?:[^'\[\]]|'')+')!(?P<area>\$?[A-Z]{1,3}\$?[1-9][0-9]*(?::\$?[A-Z]{1,3}\$?[1-9][0-9]*)?)\z",
    ).unwrap());
    pattern
        .captures(bytes.trim_ascii())
        .and_then(|captures| {
            std::str::from_utf8(captures.name("area")?.as_bytes())
                .ok()
                .and_then(conditional_formatting::application_areas)
        })
        .is_some_and(|areas| areas.len() == 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHEET: &str = r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"
        xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main"
        xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main"
        xmlns:xr="http://schemas.microsoft.com/office/spreadsheetml/2014/revision">
      <sheetViews><sheetView workbookViewId="0"><selection activeCell="D42" sqref="D42"/></sheetView></sheetViews>
      <sheetData/>
      <extLst><ext uri="{CCE6A557-97BC-4b89-ADB6-D9C93CAAB3DF}">
        <x14:dataValidations count="1"><x14:dataValidation type="list" allowBlank="1"
          showInputMessage="1" showErrorMessage="1" xr:uid="{00000000-0002-0000-0200-000000000000}">
          <x14:formula1><xm:f>Lookups!$B$29:$B$30</xm:f></x14:formula1>
          <xm:sqref>B26:C27</xm:sqref>
        </x14:dataValidation></x14:dataValidations>
      </ext></extLst></worksheet>"#;

    fn inspect(xml: &str) -> Result<ValidationExtensions> {
        let mut result = ValidationExtensions::default();
        crate::regression::streaming_xml::scan(xml.as_bytes(), |event| result.observe(&event))?;
        Ok(result)
    }

    #[test]
    fn inactive_list_validation_accepts_native_metadata_and_namespace_aliases() -> Result<()> {
        assert!(inspect(SHEET)?.qualified_extensions());
        let aliases = SHEET
            .replace("xmlns:x14", "xmlns:dv")
            .replace("x14:", "dv:")
            .replace("xmlns:xm", "xmlns:m")
            .replace("xm:", "m:");
        assert!(inspect(&aliases)?.qualified_extensions());
        Ok(())
    }

    const STANDARD: &str = r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"
      xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main"
      xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main"
      xmlns:xr="http://schemas.microsoft.com/office/spreadsheetml/2014/revision">
      <sheetViews><sheetView workbookViewId="0"><selection activeCell="A1" sqref="A1"/></sheetView></sheetViews>
      <sheetData/>
      <dataValidations count="1"><dataValidation type="list" allowBlank="1"
        showInputMessage="1" showErrorMessage="1" sqref="B2:B1048576">
        <formula1>$E$1:$E$2</formula1>
      </dataValidation></dataValidations></worksheet>"#;

    #[test]
    fn full_height_lists_require_inactivity_in_both_metadata_families() -> Result<()> {
        assert!(inspect(STANDARD)?.qualified_standard());
        assert!(!inspect(STANDARD)?.qualified_extensions());
        assert!(
            !inspect(&STANDARD.replace("activeCell=\"A1\"", "activeCell=\"B3\""))?
                .background_supported()
        );
        let extended = SHEET.replace("B26:C27", "C2:C1048576");
        assert!(inspect(&extended)?.qualified_extensions());
        assert!(inspect(&SHEET.replace("B26:C27", "B:B"))?.qualified_extensions());
        assert!(
            !inspect(&extended.replace("activeCell=\"D42\"", "activeCell=\"C3\""))?
                .background_supported()
        );
        let extension =
            &extended[extended.find("<extLst>").unwrap()..extended.rfind("</worksheet>").unwrap()];
        let combined = STANDARD.replace("</worksheet>", &format!("{extension}</worksheet>"));
        assert!(inspect(&combined)?.qualified_standard());
        assert!(inspect(&combined)?.qualified_extensions());
        for active in ["B3", "C3"] {
            assert!(!inspect(
                &combined.replace("activeCell=\"A1\"", &format!("activeCell=\"{active}\""))
            )?
            .background_supported());
        }
        Ok(())
    }

    #[test]
    fn standard_validation_rejects_unknown_or_ambiguous_rules() -> Result<()> {
        for (from, to) in [
            ("type=\"list\"", "type=\"custom\""),
            ("count=\"1\"", "count=\"2\""),
            ("B2:B1048576", "B2:B1048577"),
            ("B2:B1048576", "A1:XFD1048576"),
            ("$E$1:$E$2", "ListName"),
            ("$E$1:$E$2", "A1junk"),
            ("$E$1:$E$2", "INDIRECT(\"ListName\")"),
            ("$E$1:$E$2", "[Book.xlsx]Lookups!$A$1"),
            ("allowBlank=\"1\"", "allowBlank=\"1\" prompt=\"Message\""),
            ("<formula1>", "<formula1 xmlns=\"urn:future\">"),
            ("</dataValidation>", "<futureFeature/></dataValidation>"),
        ] {
            assert!(
                !inspect(&STANDARD.replace(from, to))?.background_supported(),
                "{from} -> {to}"
            );
        }
        let duplicate = STANDARD.replace(
            "</worksheet>",
            &STANDARD[STANDARD.find("<dataValidations").unwrap()..],
        );
        assert!(!inspect(&duplicate)?.background_supported());
        Ok(())
    }

    #[test]
    fn missing_active_cell_uses_excels_documented_a1_default() -> Result<()> {
        let xml = SHEET.replace("activeCell=\"D42\"", "");
        assert!(inspect(&xml)?.qualified_extensions());
        let active_target = xml.replace("B26:C27", "A1:B2");
        assert!(!inspect(&active_target)?.qualified_extensions());
        Ok(())
    }

    #[test]
    fn inactive_list_validation_rejects_active_or_unknown_features() -> Result<()> {
        for (from, to) in [
            ("activeCell=\"D42\"", "activeCell=\"B26\""),
            ("activeCell=\"D42\"", "activeCell=\"\""),
            ("type=\"list\"", "type=\"custom\""),
            (
                "allowBlank=\"1\"",
                "allowBlank=\"1\" prompt=\"Open message\"",
            ),
            ("count=\"1\"", "count=\"2\""),
            ("B26:C27", "A1:XFD1048576"),
            ("Lookups!$B$29:$B$30", ""),
            ("Lookups!$B$29:$B$30", "INDIRECT(\"ListName\")"),
            ("Lookups!$B$29:$B$30", "[Book.xlsx]Lookups!$B$29:$B$30"),
            (
                "Lookups!$B$29:$B$30",
                "'&#91;Book.xlsx&#93;Lookups'!$B$29:$B$30",
            ),
            ("{CCE6A557-97BC-4b89-ADB6-D9C93CAAB3DF}", "{UNKNOWN}"),
            ("2009/9/main", "2099/9/main"),
            ("excel/2006/main", "excel/2099/main"),
            ("2014/revision", "2099/revision"),
            ("</ext>", "<futureFeature/></ext>"),
            (
                "<x14:dataValidations",
                "<x14:dataValidations xmlns:x14=\"urn:future\"",
            ),
        ] {
            assert!(
                !inspect(&SHEET.replace(from, to))?.background_supported(),
                "{from} -> {to}"
            );
        }
        Ok(())
    }

    #[test]
    fn missing_selection_keeps_existing_no_extension_background_proofs() -> Result<()> {
        let sheet = r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetViews><sheetView><selection/></sheetView></sheetViews><sheetData/></worksheet>"#;
        let result = inspect(sheet)?;
        assert!(result.background_supported());
        assert!(!result.qualified_extensions());
        Ok(())
    }

    #[test]
    fn duplicate_validation_attributes_are_rejected_by_the_xml_scanner() {
        for (from, to) in [
            ("count=\"1\"", "count=\"1\" count=\"1\""),
            ("type=\"list\"", "type=\"list\" type=\"custom\""),
        ] {
            assert!(inspect(&SHEET.replace(from, to)).is_err());
        }
    }

    #[test]
    fn incorrect_rule_counts_bound_retained_metadata() -> Result<()> {
        let start = SHEET.find("<x14:dataValidation type=").unwrap();
        let end = SHEET.find("</x14:dataValidation>").unwrap() + "</x14:dataValidation>".len();
        let rule = &SHEET[start..end];
        let result = inspect(&SHEET.replace(rule, &rule.repeat(1000)))?;
        assert!(!result.background_supported());
        assert!(result.rules <= 2);
        assert!(result.areas.len() <= 2);
        Ok(())
    }
}

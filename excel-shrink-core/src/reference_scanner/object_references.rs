use super::*;
use std::borrow::Cow;

static FORMULAS: OnceLock<Regex> = OnceLock::new();
static LINKS: OnceLock<Regex> = OnceLock::new();
static PIVOT_SOURCES: OnceLock<Regex> = OnceLock::new();
static PIVOT_LOCATIONS: OnceLock<Regex> = OnceLock::new();
static PIVOT_CHART_SOURCE: OnceLock<Regex> = OnceLock::new();

impl PreparedReferenceScanner<'_> {
    /// Ordinary charts can derive an axis format from the first source cell.
    /// PivotCharts also consume blank-cell formats throughout their source ranges.
    /// Keep those ranges as sparse rectangles, without enumerating their cells.
    /// Call this only for chart parts.
    pub fn scan_chart_format_anchors(&self, xml: &[u8]) -> ProtectedWorkbookRefs {
        let mut anchors = ProtectedWorkbookRefs::default();
        let pivot_chart = PIVOT_CHART_SOURCE
            .get_or_init(|| Regex::new(r"<(?:[\w.-]+:)?pivotSource\b").unwrap())
            .is_match(xml);
        let formulas = FORMULAS.get_or_init(|| {
            Regex::new(r"(?is)<(?:[\w.-]+:)?(?:f|FmlaLink|FmlaRange)\b[^>]*>([^<]*)</").unwrap()
        });
        for captures in formulas.captures_iter(xml) {
            let formula = decode_entities(captures.get(1).unwrap().as_bytes());
            for token in formula_reference_pattern().find_iter(&formula) {
                let (sheet, reference) = split_sheet_prefix_bytes(token.as_bytes());
                let Some(sheet) =
                    sheet.and_then(|name| resolve_sheet_name(name, &self.sheet_name_to_file))
                else {
                    continue;
                };
                if pivot_chart {
                    extract_reference_token_for_sheet_bytes(
                        reference,
                        Some(sheet),
                        &self.sheet_name_to_file,
                        &mut anchors,
                    );
                    continue;
                }
                let first = match parse_reference_token(reference) {
                    Some(
                        ParsedReferenceToken::Single(first) | ParsedReferenceToken::Range(first, _),
                    ) => first,
                    None => continue,
                };
                anchors.refs_for_sheet_mut(sheet).insert_cell(
                    first.col.unwrap_or(1),
                    first.row.unwrap_or(1),
                );
            }
        }
        anchors
    }

    /// GETPIVOTDATA refers to the pivot anchor, but consumes values throughout
    /// its result area. Those cells can reside on a hidden worksheet.
    pub fn scan_pivot_result_references(
        &self,
        xml: &[u8],
        sheet_file: Option<&str>,
        protected: &mut ProtectedWorkbookRefs,
    ) {
        let locations = PIVOT_LOCATIONS
            .get_or_init(|| Regex::new(r"(?s)<(?:[\w.-]+:)?location\b([^>]*)>").unwrap());
        for captures in locations.captures_iter(xml) {
            if let Some(reference) =
                extract_quoted_attr_value(captures.get(1).unwrap().as_bytes(), b"ref")
            {
                extract_reference_token_for_sheet_bytes(
                    reference,
                    sheet_file,
                    &self.sheet_name_to_file,
                    protected,
                );
            }
        }
    }

    /// Only data consumers belong here. Drawing anchors, worksheet dimensions and
    /// filter ranges describe layout; they do not make a cell's value necessary.
    pub fn scan_object_references(
        &self,
        xml: &[u8],
        protected: &mut ProtectedWorkbookRefs,
    ) -> ScanResult {
        let formulas = FORMULAS.get_or_init(|| {
            Regex::new(r"(?is)<(?:[\w.-]+:)?(?:f|FmlaLink|FmlaRange)\b[^>]*>([^<]*)</").unwrap()
        });
        let links = LINKS.get_or_init(|| {
            Regex::new(r#"(?i)\b(?:textlink|fmlaLink|fmlaRange)\s*=\s*(?:"([^"]*)"|'([^']*)')"#)
                .unwrap()
        });
        for captures in formulas.captures_iter(xml) {
            if let ScanResult::Unsafe(reason) =
                self.scan_object_formula(captures.get(1).unwrap().as_bytes(), protected)
            {
                return ScanResult::Unsafe(reason);
            }
        }
        for captures in links.captures_iter(xml) {
            let formula = captures.get(1).or_else(|| captures.get(2)).unwrap();
            if let ScanResult::Unsafe(reason) =
                self.scan_object_formula(formula.as_bytes(), protected)
            {
                return ScanResult::Unsafe(reason);
            }
        }
        let sources = PIVOT_SOURCES
            .get_or_init(|| Regex::new(r"(?s)<(?:[\w.-]+:)?worksheetSource\b([^>]*)>").unwrap());
        for captures in sources.captures_iter(xml) {
            let attrs = captures.get(1).unwrap().as_bytes();
            let Some(reference) = extract_quoted_attr_value(attrs, b"ref") else {
                // A source name can refer to a defined name or a table. Until the
                // latter is resolved, its values must not be called unreferenced.
                if extract_quoted_attr_value(attrs, b"name").is_some() {
                    return ScanResult::Unsafe("named pivot source".into());
                }
                continue;
            };
            let sheet = extract_quoted_attr_value(attrs, b"sheet").map(decode_entities);
            let target = sheet
                .as_deref()
                .and_then(|name| self.sheet_name_to_file.get(name).map(String::as_str));
            extract_reference_token_for_sheet_bytes(
                reference,
                target,
                &self.sheet_name_to_file,
                protected,
            );
        }
        ScanResult::Safe
    }

    fn scan_object_formula(
        &self,
        formula: &[u8],
        protected: &mut ProtectedWorkbookRefs,
    ) -> ScanResult {
        let formula = decode_entities(formula);
        if let Some(function) = reference_scan_blocker(&formula, self.patterns.unsafe_function) {
            return ScanResult::Unsafe(function);
        }
        // Object formulas normally carry a sheet name. For an unresolved owner,
        // conservatively protect these coordinates on every sheet.
        extract_tokens_for_sheet(
            &formula,
            None,
            &self.sheet_name_to_file,
            protected,
            formula_reference_pattern(),
        );
        ScanResult::Safe
    }
}

/// Decode XML character references once, preserving unrecognized references.
pub fn decode_entities(value: &[u8]) -> Cow<'_, [u8]> {
    if !value.contains(&b'&') {
        return Cow::Borrowed(value);
    }
    let mut decoded = Vec::with_capacity(value.len());
    let mut remaining = value;
    while let Some(start) = remaining.iter().position(|byte| *byte == b'&') {
        decoded.extend_from_slice(&remaining[..start]);
        remaining = &remaining[start..];
        let Some(end) = remaining.iter().position(|byte| *byte == b';') else {
            break;
        };
        let entity = &remaining[1..end];
        let character = match entity {
            b"amp" => Some('&'),
            b"apos" => Some('\''),
            b"quot" => Some('"'),
            b"lt" => Some('<'),
            b"gt" => Some('>'),
            _ => std::str::from_utf8(entity).ok().and_then(|text| {
                text.strip_prefix("#x")
                    .and_then(|digits| u32::from_str_radix(digits, 16).ok())
                    .or_else(|| {
                        text.strip_prefix('#')
                            .and_then(|digits| digits.parse().ok())
                    })
                    .and_then(char::from_u32)
            }),
        };
        if let Some(character) = character {
            decoded.extend_from_slice(character.encode_utf8(&mut [0; 4]).as_bytes());
        } else {
            decoded.extend_from_slice(&remaining[..=end]);
        }
        remaining = &remaining[end + 1..];
    }
    decoded.extend_from_slice(remaining);
    Cow::Owned(decoded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chart_format_anchors_keep_each_series_first_cell() {
        let names = HashMap::from([("Payoffs & MR Analysis".into(), "sheet1".into())]);
        let scanner = PreparedReferenceScanner::new(&[], Some(&names), None);
        let anchors = scanner.scan_chart_format_anchors(
            br#"<c:f>'Payoffs &amp; MR Analysis'!$D$4:$D$263</c:f><c:f>'Payoffs &amp; MR Analysis'!$E$4:$E$263</c:f><c:f>'Payoffs &amp; MR Analysis'!$F$4:$F$263</c:f>"#,
        );
        for column in [4, 5, 6] {
            assert!(anchors.contains("sheet1", column, 4));
        }
    }

    #[test]
    fn chart_format_anchors_keep_only_the_first_source_cell() {
        let names = HashMap::from([("Pre-Retrofit".into(), "sheet1".into())]);
        let scanner = PreparedReferenceScanner::new(&[], Some(&names), None);
        let anchors = scanner.scan_chart_format_anchors(
            br#"<c:numRef><c:f>'Pre-Retrofit'!$C$7:$C$18</c:f></c:numRef>"#,
        );
        assert!(anchors.contains("sheet1", 3, 7));
        assert!(!anchors.contains("sheet1", 3, 8));
        assert!(!anchors.contains("sheet1", 3, 18));
        assert!(!anchors.contains("sheet2", 3, 7));
        assert_eq!(anchors.by_sheet["sheet1"].cell_ref_count(), 1);
        assert_eq!(anchors.by_sheet["sheet1"].range_ref_count(), 0);
    }

    /// DoublingBy2020 - ProjectDatabase - public final_811742c0ca71.xlsx:
    /// missing blank formats D6, C9:C12, D14 and C15:C16 changed PivotChart labels
    /// on C&G (Chart 5) and C&G for report (Chart 1) from integers to decimals.
    /// Restoring only these eight blank cells removed both native differences.
    #[test]
    fn pivot_chart_format_anchors_preserve_the_source_range_without_expanding_cells() {
        let names = HashMap::from([("Pvt_byLocation".into(), "sheet20".into())]);
        let scanner = PreparedReferenceScanner::new(&[], Some(&names), None);
        let anchors = scanner.scan_chart_format_anchors(
            br#"<c:chartSpace><c:pivotSource/><c:numRef><c:f>Pvt_byLocation!$D$5:$D$25</c:f></c:numRef></c:chartSpace>"#,
        );
        assert!(anchors.contains("sheet20", 4, 5));
        assert!(anchors.contains("sheet20", 4, 6));
        assert!(anchors.contains("sheet20", 4, 25));
        assert!(!anchors.contains("sheet20", 3, 6));
        assert!(!anchors.contains("sheet20", 4, 26));
        assert_eq!(anchors.by_sheet["sheet20"].cell_ref_count(), 0);
        assert_eq!(anchors.by_sheet["sheet20"].range_ref_count(), 1);

        let whole_column = scanner.scan_chart_format_anchors(
            br#"<pivotSource/><f>Pvt_byLocation!D:D</f>"#,
        );
        assert!(whole_column.contains("sheet20", 4, 1));
        assert!(whole_column.contains("sheet20", 4, 1_048_576));
        assert_eq!(whole_column.by_sheet["sheet20"].cell_ref_count(), 0);
        assert_eq!(whole_column.by_sheet["sheet20"].range_ref_count(), 1);
    }

    #[test]
    fn chart_format_anchors_decode_sheet_names_and_preserve_range_order() {
        let names = HashMap::from([("O'Brien & Sons".into(), "sheet2".into())]);
        let scanner = PreparedReferenceScanner::new(&[], Some(&names), None);
        let anchors = scanner.scan_chart_format_anchors(
            br#"<c:f>'O''Brien &amp; Sons'!$D$18:$D$7</c:f><c:f>Unknown!A1:A9</c:f>"#,
        );
        assert!(anchors.contains("sheet2", 4, 18));
        assert!(!anchors.contains("sheet2", 4, 7));
        assert_eq!(anchors.by_sheet.len(), 1);
        assert_eq!(anchors.global_or_unknown.cell_ref_count(), 0);
    }

    fn scan(xml: &[u8]) -> ProtectedWorkbookRefs {
        let names = HashMap::from([
            ("Basic Interface".into(), "sheet1".into()),
            ("O'Brien & Sons".into(), "sheet2".into()),
        ]);
        let scanner = PreparedReferenceScanner::new(&[], Some(&names), None);
        let mut protected = ProtectedWorkbookRefs::default();
        assert!(matches!(
            scanner.scan_object_references(xml, &mut protected),
            ScanResult::Safe
        ));
        protected
    }

    #[test]
    fn chart_series_keep_hidden_data_without_protecting_other_cells() {
        let refs = scan(
            br#"<c:numRef><c:f>'Basic Interface'!$A$13:$Y$14</c:f></c:numRef>
            <cx:f>'Basic Interface'!$A$19:$U$21</cx:f>
            <dimension ref="A1:XFD1048576"/><xdr:from><xdr:row>900</xdr:row></xdr:from>"#,
        );
        assert!(refs.contains("sheet1", 25, 14));
        assert!(refs.contains("sheet1", 21, 21));
        assert!(!refs.contains("sheet1", 26, 14));
        assert!(!refs.contains("sheet2", 25, 14));
        assert!(!refs.contains("sheet1", 1, 900));
    }

    #[test]
    fn linked_drawing_text_and_controls_decode_sheet_names() {
        let refs = scan(
            br#"<xdr:sp textlink="'O''Brien &amp; Sons'!$C$7"/>
            <x:FmlaLink>'Basic Interface'!$D$4</x:FmlaLink>
            <formControlPr fmlaRange="'Basic Interface'!$A$2:$A$8"/>"#,
        );
        assert!(refs.contains("sheet2", 3, 7));
        assert!(!refs.contains("sheet1", 3, 7));
        assert!(refs.contains("sheet1", 4, 4));
        assert!(refs.contains("sheet1", 1, 8));
    }

    #[test]
    fn pivot_sources_protect_the_input_range_only() {
        let refs = scan(
            br#"<worksheetSource ref="B2:D9" sheet="Basic Interface"/>
            <location ref="A1:Z200"/>"#,
        );
        assert!(refs.contains("sheet1", 3, 8));
        assert!(!refs.contains("sheet1", 1, 1));
        assert!(!refs.contains("sheet1", 3, 10));
        assert!(!refs.contains("sheet2", 3, 8));
    }

    #[test]
    fn pivot_results_are_scoped_to_the_owning_sheet() {
        let scanner = PreparedReferenceScanner::new(&[], None, None);
        let mut refs = ProtectedWorkbookRefs::default();
        scanner.scan_pivot_result_references(
            br#"<pivotTableDefinition><location ref="A7:B94"/></pivotTableDefinition>"#,
            Some("sheet1"),
            &mut refs,
        );
        assert!(refs.contains("sheet1", 2, 94));
        assert!(!refs.contains("sheet1", 3, 94));
        assert!(!refs.contains("sheet2", 2, 94));
    }

    #[test]
    fn whole_column_series_are_kept_without_expanding_every_cell() {
        let refs = scan(br#"<c:f>'Basic Interface'!$B:$D</c:f>"#);
        assert!(refs.contains("sheet1", 3, 1048576));
        assert!(!refs.contains("sheet1", 5, 1));
    }

    #[test]
    fn dynamic_object_references_disable_reference_based_removal() {
        let scanner = PreparedReferenceScanner::new(&[], None, None);
        assert!(matches!(
            scanner.scan_object_references(
                br#"<c:f>OFFSET(Sheet1!A1,1,0)</c:f>"#,
                &mut ProtectedWorkbookRefs::default()
            ),
            ScanResult::Unsafe(_)
        ));
    }

    #[test]
    fn unresolved_named_pivot_sources_keep_candidates() {
        let scanner = PreparedReferenceScanner::new(&[], None, None);
        assert!(matches!(
            scanner.scan_object_references(
                br#"<worksheetSource name="Table1"/>"#,
                &mut ProtectedWorkbookRefs::default()
            ),
            ScanResult::Unsafe(_)
        ));
    }
}

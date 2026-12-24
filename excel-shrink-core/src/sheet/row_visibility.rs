//! Preserve explicit row visibility and thick-border padding exceptions.
use super::streaming::PreprocessedSheetXml;
use crate::xml::attributes::Attributes;

const LAST_ROW: u32 = 1_048_576;

/// Keep stored row headers through the last visibility or border-padding exception.
/// Cell cleanup remains enabled; an empty row can still affect native row geometry.
pub(super) fn boundary(sheet: &PreprocessedSheetXml) -> Option<u32> {
    let mut hidden_by_default = false;
    for chunk in [
        &sheet.before_cols_node_output_chunks,
        &sheet.before_sheet_data_node_output_chunks,
    ] {
        if visit_tags(chunk, |name, attributes| {
            if name != b"sheetFormatPr" {
                return Ok(());
            }
            for attribute in Attributes::new(attributes) {
                let attribute = attribute.map_err(|_| ())?;
                if attribute.name == b"zeroHeight" {
                    match attribute.value {
                        b"1" | b"true" => hidden_by_default = true,
                        b"0" | b"false" => {}
                        _ => return Err(()),
                    }
                }
            }
            Ok(())
        })
        .is_err()
        {
            return Some(LAST_ROW);
        }
    }
    let mut maximum = None;
    if visit_tags(&sheet.sheet_data, |name, attributes| {
        if name != b"row" {
            return Ok(());
        }
        let mut number = None;
        let mut hidden = false;
        let mut border_padding = false;
        for attribute in Attributes::new(attributes) {
            let attribute = attribute.map_err(|_| ())?;
            match attribute.name {
                b"r" => number = crate::utils::parse_unsigned_bytes::<u32>(attribute.value),
                b"hidden" => {
                    hidden = match attribute.value {
                        b"1" | b"true" => true,
                        b"0" | b"false" => false,
                        _ => return Err(()),
                    }
                }
                b"thickTop" | b"thickBot" => {
                    // Excel reserves vertical space for these border flags even
                    // on a cell-free row without an explicit custom height.
                    match attribute.value {
                        b"1" | b"true" => border_padding = true,
                        b"0" | b"false" => {}
                        _ => return Err(()),
                    }
                }
                _ => {}
            }
        }
        let number = number
            .filter(|row| (1..=LAST_ROW).contains(row))
            .ok_or(())?;
        if hidden != hidden_by_default || border_padding {
            maximum = Some(maximum.unwrap_or(0).max(number));
        }
        Ok(())
    })
    .is_err()
    {
        return Some(LAST_ROW);
    }
    maximum
}

/// Inspect start tags without decoding cell strings or treating comment text as XML.
fn visit_tags(
    bytes: &[u8],
    mut visit: impl FnMut(&[u8], &[u8]) -> Result<(), ()>,
) -> Result<(), ()> {
    let mut offset = 0;
    while let Some(relative) = memchr::memchr(b'<', &bytes[offset..]) {
        let start = offset + relative;
        if bytes[start..].starts_with(b"<!--") {
            let end = memchr::memmem::find(&bytes[start + 4..], b"-->").ok_or(())?;
            offset = start + 4 + end + 3;
            continue;
        }
        let mut quote = None;
        let mut end = start + 1;
        while end < bytes.len() {
            match (quote, bytes[end]) {
                (Some(expected), found) if expected == found => quote = None,
                (None, b'\'' | b'"') => quote = Some(bytes[end]),
                (None, b'>') => break,
                _ => {}
            }
            end += 1;
        }
        if end == bytes.len() {
            return Err(());
        }
        if !matches!(bytes.get(start + 1), Some(b'/' | b'?' | b'!')) {
            let name_end = (start + 1..end)
                .find(|&index| bytes[index].is_ascii_whitespace() || bytes[index] == b'/')
                .unwrap_or(end);
            let name = bytes[start + 1..name_end]
                .rsplit(|&byte| byte == b':')
                .next()
                .ok_or(())?;
            let attributes = bytes[name_end..end].trim_ascii_end();
            visit(name, attributes.strip_suffix(b"/").unwrap_or(attributes))?;
        }
        offset = end + 1;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thick_border_padding_keeps_cell_free_rows() {
        for attribute in ["thickTop", "thickBot"] {
            for value in ["1", "true"] {
                let sheet = PreprocessedSheetXml {
                    sheet_data: format!("<row r='34' {attribute}='{value}'/><row r='35'/>")
                        .into_bytes(),
                    ..Default::default()
                };
                assert_eq!(boundary(&sheet), Some(34));
            }
        }
    }

    #[test]
    fn disabled_border_padding_does_not_keep_empty_rows() {
        for value in ["0", "false"] {
            let sheet = PreprocessedSheetXml {
                sheet_data: format!("<row r='34' thickTop='{value}' thickBot='{value}'/>")
                    .into_bytes(),
                ..Default::default()
            };
            assert_eq!(boundary(&sheet), None);
        }
    }

    #[test]
    fn unknown_border_padding_preserves_stored_layout() {
        let sheet = PreprocessedSheetXml {
            sheet_data: b"<row r='34' thickTop='unknown'/>".to_vec(),
            ..Default::default()
        };
        assert_eq!(boundary(&sheet), Some(LAST_ROW));
    }

    #[test]
    fn hidden_empty_rows_override_visible_default() {
        for flag in ["1", "true"] {
            let sheet = PreprocessedSheetXml {
                before_sheet_data_node_output_chunks: b"<sheetFormatPr/><sheetData>".to_vec(),
                sheet_data: format!("<row r='1'/><row r='8' hidden='{flag}'/><row r='10'/>")
                    .into_bytes(),
                ..Default::default()
            };
            assert_eq!(boundary(&sheet), Some(8));
        }
    }

    #[test]
    fn visible_empty_rows_override_hidden_default_but_hidden_tail_does_not() {
        for value in ["1", "true"] {
            let sheet = PreprocessedSheetXml {
                before_sheet_data_node_output_chunks: format!("<sheetFormatPr zeroHeight='{value}'/><sheetData>").into_bytes(),
                sheet_data: br#"<row r='1'><c r='A1'><v>1</v></c></row><row r='8'/><row r='10' hidden='true'/>"#.to_vec(),
                ..Default::default()
            };
            assert_eq!(boundary(&sheet), Some(8));
        }
    }

    #[test]
    fn ordinary_default_and_commented_metadata_do_not_preserve_empty_rows() {
        for header in [
            "<sheetFormatPr/>",
            "<sheetFormatPr zeroHeight='0'/>",
            "<sheetFormatPr zeroHeight='false'/>",
            "<!-- <sheetFormatPr zeroHeight='1'/> -->",
        ] {
            let sheet = PreprocessedSheetXml {
                before_cols_node_output_chunks: header.as_bytes().to_vec(),
                sheet_data: b"<row r='8'/>".to_vec(),
                ..Default::default()
            };
            assert_eq!(boundary(&sheet), None);
        }
    }

    #[test]
    fn malformed_visibility_or_row_reference_preserves_stored_layout() {
        for rows in ["<row/>", "<row r='8' hidden='unknown'/>"] {
            let sheet = PreprocessedSheetXml {
                before_cols_node_output_chunks: b"<sheetFormatPr zeroHeight='1'/>".to_vec(),
                sheet_data: rows.as_bytes().to_vec(),
                ..Default::default()
            };
            assert_eq!(boundary(&sheet), Some(LAST_ROW));
        }
    }
}

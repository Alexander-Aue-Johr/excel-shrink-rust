//! Exclude closed editing-only namespace metadata from the shared style identity.
use crate::regression::xml_views::{Attributes, Kind, Reader};
use anyhow::{ensure, Result};
use std::{collections::BTreeMap, ops::Range};

pub(super) struct SharedContext {
    pub bytes: Vec<u8>,
    pub qualifications: Vec<&'static str>,
}

struct Edit {
    range: Range<usize>,
    replacement: Vec<u8>,
}

/// Called only after the style tables and their index links have qualified.
/// Named-style revision IDs are already excluded by that table analysis. Keep
/// their namespace binding from making every otherwise identical format differ.
pub(super) fn qualify(styles: &[u8], shared: Vec<u8>) -> Result<SharedContext> {
    let Some(edits) = root_edits(styles)? else {
        return Ok(SharedContext {
            bytes: shared,
            qualifications: Vec::new(),
        });
    };
    if !namespace_uses_supported(styles)? {
        return Ok(SharedContext {
            bytes: shared,
            qualifications: Vec::new(),
        });
    }
    apply_edits(styles, shared, edits)
}

struct RootEdits {
    root_end: usize,
    changes: Vec<Edit>,
    qualifications: Vec<&'static str>,
}

fn root_edits(styles: &[u8]) -> Result<Option<RootEdits>> {
    let mut reader = Reader::<128>::new(styles)?;
    let Some(root) = reader.next()? else {
        return Ok(None);
    };
    if root.name != b"styleSheet" || root.kind != Kind::Start {
        return Ok(None);
    }
    let mut attributes = BTreeMap::new();
    for attribute in Attributes::new(root.attrs) {
        let (name, value) = attribute?;
        if attributes.insert(name, value).is_some() || !known_root_attribute(name, value) {
            return Ok(None);
        }
    }
    if attributes.get(b"xmlns".as_slice()).copied()
        != Some(b"http://schemas.openxmlformats.org/spreadsheetml/2006/main".as_slice())
    {
        return Ok(None);
    }

    let mut edits = Vec::new();
    let mut qualifications = Vec::new();
    for (name, qualification) in [
        (b"xmlns:xr".as_slice(), "stylesheet_xr_editor_namespace"),
        (b"xmlns:x16r2", "unused_stylesheet_x16r2_namespace"),
    ] {
        if let Some((&name, &value)) = attributes.get_key_value(name) {
            edits.push(Edit {
                range: attribute_range(styles, name, value),
                replacement: Vec::new(),
            });
            qualifications.push(qualification);
        }
    }
    if edits.is_empty() {
        return Ok(None);
    }

    if let Some((&name, &value)) = attributes.get_key_value(b"mc:Ignorable".as_slice()) {
        if !attributes.contains_key(b"xmlns:mc".as_slice()) {
            return Ok(None);
        }
        let tokens: Vec<_> = value
            .split(u8::is_ascii_whitespace)
            .filter(|s| !s.is_empty())
            .collect();
        let mut retained = Vec::new();
        for &token in &tokens {
            let declaration = match token {
                b"x14ac" => b"xmlns:x14ac".as_slice(),
                b"xr" => b"xmlns:xr".as_slice(),
                b"x16r2" => b"xmlns:x16r2".as_slice(),
                _ => return Ok(None),
            };
            if !attributes.contains_key(declaration) {
                return Ok(None);
            }
            if token == b"x14ac" {
                retained.push(token);
            }
        }
        if tokens
            .iter()
            .any(|token| matches!(*token, b"xr" | b"x16r2"))
        {
            let replacement = retained.join(b" ".as_slice());
            edits.push(if replacement.is_empty() {
                Edit {
                    range: attribute_range(styles, name, value),
                    replacement,
                }
            } else {
                let start = value.as_ptr() as usize - styles.as_ptr() as usize;
                Edit {
                    range: start..start + value.len(),
                    replacement,
                }
            });
        }
    }

    Ok(Some(RootEdits {
        root_end: root.end,
        changes: edits,
        qualifications,
    }))
}

fn namespace_uses_supported(styles: &[u8]) -> Result<bool> {
    let mut reader = Reader::<128>::new(styles)?;
    while let Some(tag) = reader.next()? {
        if tag.name.starts_with(b"xr:") || tag.name.starts_with(b"x16r2:") {
            return Ok(false);
        }
        if tag.kind == Kind::End {
            continue;
        }
        for attribute in Attributes::new(tag.attrs) {
            let (name, _) = attribute?;
            if name.starts_with(b"x16r2:")
                || name.starts_with(b"xr:")
                    && !(name == b"xr:uid" && tag.name == b"cellStyle" && tag.depth == 2)
            {
                return Ok(false);
            }
        }
    }

    Ok(true)
}

fn apply_edits(styles: &[u8], shared: Vec<u8>, mut edits: RootEdits) -> Result<SharedContext> {
    ensure!(
        shared.starts_with(&styles[..edits.root_end]),
        "Shared style context lost its root header"
    );
    edits.changes.sort_by_key(|edit| edit.range.start);
    let mut bytes = Vec::with_capacity(shared.len());
    let mut copied = 0;
    for edit in edits.changes {
        ensure!(
            edit.range.start >= copied && edit.range.end <= edits.root_end,
            "Overlapping style metadata edits"
        );
        bytes.extend_from_slice(&shared[copied..edit.range.start]);
        bytes.extend_from_slice(&edit.replacement);
        copied = edit.range.end;
    }
    bytes.extend_from_slice(&shared[copied..]);
    Ok(SharedContext {
        bytes,
        qualifications: edits.qualifications,
    })
}

fn attribute_range(styles: &[u8], name: &[u8], value: &[u8]) -> Range<usize> {
    let mut start = name.as_ptr() as usize - styles.as_ptr() as usize;
    while start > 0 && styles[start - 1].is_ascii_whitespace() {
        start -= 1;
    }
    let end = value.as_ptr() as usize - styles.as_ptr() as usize + value.len() + 1;
    start..end
}

pub(super) fn known_root_attribute(name: &[u8], value: &[u8]) -> bool {
    match name {
        b"xmlns" => value == b"http://schemas.openxmlformats.org/spreadsheetml/2006/main",
        b"xmlns:mc" => value == b"http://schemas.openxmlformats.org/markup-compatibility/2006",
        b"xmlns:x14ac" => value == b"http://schemas.microsoft.com/office/spreadsheetml/2009/9/ac",
        b"xmlns:xr" => value == b"http://schemas.microsoft.com/office/spreadsheetml/2014/revision",
        b"xmlns:x16r2" => {
            value == b"http://schemas.microsoft.com/office/spreadsheetml/2015/02/main"
        }
        b"mc:Ignorable" => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::super::StyleIdentity;
    use anyhow::Result;

    fn original_styles() -> String {
        concat!(
            "<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" ",
            "xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\" ",
            "mc:Ignorable=\"x14ac\" ",
            "xmlns:x14ac=\"http://schemas.microsoft.com/office/spreadsheetml/2009/9/ac\">",
            "<fonts count=\"1\" x14ac:knownFonts=\"1\"><font><sz val=\"11\"/>",
            "<name val=\"Calibri\"/></font></fonts>",
            "<fills count=\"1\"><fill><patternFill patternType=\"none\"/></fill></fills>",
            "<borders count=\"1\"><border/></borders>",
            "<cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs>",
            "<cellXfs count=\"2\">",
            "<xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/>",
            "<xf numFmtId=\"11\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyNumberFormat=\"1\"/>",
            "</cellXfs><cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/></cellStyles>",
            "</styleSheet>"
        ).into()
    }

    fn with_editor_metadata(styles: &str) -> String {
        styles
            .replace(
                "<styleSheet ",
                concat!(
                    "<styleSheet xmlns:xr=\"http://schemas.microsoft.com/office/spreadsheetml/2014/revision\" ",
                    "xmlns:x16r2=\"http://schemas.microsoft.com/office/spreadsheetml/2015/02/main\" "
                ),
            )
            .replace("mc:Ignorable=\"x14ac\"", "mc:Ignorable=\"x14ac x16r2 xr\"")
            .replace("<cellStyle name=", "<cellStyle xr:uid=\"{00000000-0000-0000-0000-000000000001}\" name=")
    }

    #[test]
    fn editing_namespaces_do_not_change_resolved_formats_or_default_context() -> Result<()> {
        for single_quotes in [false, true] {
            let mut original = original_styles();
            let mut saved = with_editor_metadata(&original);
            if single_quotes {
                original = original.replace('"', "'");
                saved = saved.replace('"', "'");
            }
            let before = StyleIdentity::read(original.as_bytes())?;
            let after = StyleIdentity::read(saved.as_bytes())?;
            assert_eq!(before.formats.len(), 2);
            assert_eq!(before.formats, after.formats);
            assert_eq!(before.context, after.context);
            assert_eq!(before.conditional_context, after.conditional_context);
            assert!(before.editor_metadata_qualifications.is_empty());
            assert_eq!(after.editor_metadata_qualifications.len(), 2);
        }
        Ok(())
    }

    #[test]
    fn actual_font_and_number_format_changes_remain_distinct() -> Result<()> {
        let original = original_styles();
        let saved = with_editor_metadata(&original);
        let before = StyleIdentity::read(original.as_bytes())?;
        for changed in [
            saved.replace("<sz val=\"11\"/>", "<sz val=\"12\"/>"),
            saved.replace("numFmtId=\"11\"", "numFmtId=\"2\""),
            saved.replace("x14ac:knownFonts=\"1\"", "x14ac:knownFonts=\"0\""),
        ] {
            let after = StyleIdentity::read(changed.as_bytes())?;
            assert_eq!(after.editor_metadata_qualifications.len(), 2);
            assert_ne!(before.formats, after.formats);
            assert_ne!(before.context, after.context);
        }
        Ok(())
    }

    #[test]
    fn unknown_namespace_bindings_tokens_and_uses_keep_raw_context() -> Result<()> {
        let original = original_styles();
        let saved = with_editor_metadata(&original);
        let before = StyleIdentity::read(original.as_bytes())?;
        for changed in [
            saved.replace("<styleSheet ", "<styleSheet future=\"1\" "),
            saved.replace("2014/revision\"", "2014/unknown\""),
            saved.replace("x14ac x16r2 xr\"", "x14ac x16r2 xr future\""),
            saved.replace("<font>", "<font xr:uid=\"unexpected\">"),
            saved.replace("<font>", "<font x16r2:future=\"1\">"),
            saved.replace("</styleSheet>", "<x16r2:future/></styleSheet>"),
            saved.replace("</styleSheet>", "<xr:future/></styleSheet>"),
        ] {
            let after = StyleIdentity::read(changed.as_bytes())?;
            assert!(after.editor_metadata_qualifications.is_empty());
            assert_ne!(before.context, after.context);
        }
        Ok(())
    }

    #[test]
    fn cache_reports_each_qualified_version_once() -> Result<()> {
        use super::super::super::snapshot_cache::Snapshots;
        use std::{fs, io::Write};

        let directory =
            std::env::temp_dir().join(format!("style-root-report-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&directory)?;
        let path = directory.join("input.xlsx");
        let mut zip = zip::ZipWriter::new(fs::File::create(&path)?);
        let styles = with_editor_metadata(&original_styles());
        for (name, data) in [
            ("xl/workbook.xml", "<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets><sheet name=\"Data\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>"),
            ("xl/_rels/workbook.xml.rels", "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet1.xml\"/></Relationships>"),
            ("xl/worksheets/sheet1.xml", "<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData><row r=\"1\"><c r=\"A1\" s=\"1\"><v>1</v></c></row></sheetData></worksheet>"),
            ("xl/styles.xml", styles.as_str()),
        ] {
            zip.start_file(name, zip::write::FileOptions::default())?;
            zip.write_all(data.as_bytes())?;
        }
        zip.finish()?;
        {
            let mut cache = Snapshots::new(directory.join("scratch"));
            cache.read(&path)?;
            cache.read(&path)?;
            let statistics = cache.statistics();
            assert_eq!(statistics.parsed_versions, 1);
            assert_eq!(statistics.reused_versions, 1);
            assert_eq!(
                statistics.stylesheet_editor_metadata_qualifications.len(),
                2
            );
            assert!(statistics
                .stylesheet_editor_metadata_qualifications
                .values()
                .all(|count| *count == 1));
            let report = serde_json::to_value(statistics)?;
            assert_eq!(
                report["stylesheet_editor_metadata_qualifications"]
                    ["stylesheet_xr_editor_namespace"],
                1
            );
        }
        fs::remove_dir_all(directory)?;
        Ok(())
    }
}

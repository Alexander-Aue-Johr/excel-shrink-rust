//! Compare a current empty fill without mistaking its editing-inheritance flag for paint.
use super::tables::Table;
use crate::regression::xml_views::{Attributes, Kind, Reader};
use anyhow::{Context, Result};
use std::collections::BTreeSet;

/// This concerns the current render only. A later named-style edit can distinguish
/// applyFill=1 from its default. The base-format identity remains in the cell key,
/// so changing that base is never hidden by this qualification.
pub(super) fn without_redundant_flag(
    styles: &[u8],
    entry: &[u8],
    bases: Option<&Table>,
    components: &[Table],
) -> Result<Option<Vec<u8>>> {
    if !known_stylesheet_root(styles)? {
        return Ok(None);
    }
    let Some(fills) = components.iter().find(|table| table.name == b"fills") else {
        return Ok(None);
    };
    let Some(first_fill) = fills.entries.first() else {
        return Ok(None);
    };
    if !explicit_empty_fill(&styles[first_fill.clone()])? {
        return Ok(None);
    }
    let opening = Reader::<128>::new(entry)?
        .next()?
        .context("Missing cell format")?;
    if opening.attr(b"fillId")? != Some(b"0")
        || !matches!(opening.attr(b"applyFill")?, Some(b"1" | b"true"))
        || !unique_attributes(opening.attrs)?
    {
        return Ok(None);
    }
    let Some(bases) = bases else {
        return Ok(None);
    };
    let index = opening.attr(b"xfId")?.unwrap_or(b"0");
    let index: usize = std::str::from_utf8(index)?.parse()?;
    let base_range = bases.entries.get(index).context("Missing base format")?;
    let base = Reader::<128>::new(&styles[base_range.clone()])?
        .next()?
        .context("Missing base format element")?;
    if base.attr(b"fillId")? != Some(b"0") || !unique_attributes(base.attrs)? {
        return Ok(None);
    }

    let mut output = Vec::with_capacity(entry.len());
    let mut copied = 0;
    for attribute in Attributes::new(opening.attrs) {
        let (name, value) = attribute?;
        if name != b"applyFill" {
            continue;
        }
        let mut start = name.as_ptr() as usize - entry.as_ptr() as usize;
        while start > 0 && entry[start - 1].is_ascii_whitespace() {
            start -= 1;
        }
        let end = value.as_ptr() as usize - entry.as_ptr() as usize + value.len() + 1;
        output.extend_from_slice(&entry[copied..start]);
        copied = end;
    }
    output.extend_from_slice(&entry[copied..]);
    Ok(Some(output))
}

fn unique_attributes(bytes: &[u8]) -> Result<bool> {
    let mut seen = BTreeSet::new();
    for attribute in Attributes::new(bytes) {
        if !seen.insert(attribute?.0) {
            return Ok(false);
        }
    }
    Ok(true)
}

fn known_stylesheet_root(bytes: &[u8]) -> Result<bool> {
    let Some(root) = Reader::<128>::new(bytes)?.next()? else {
        return Ok(false);
    };
    if root.name != b"styleSheet"
        || root.attr(b"xmlns")?
            != Some(b"http://schemas.openxmlformats.org/spreadsheetml/2006/main")
        || !unique_attributes(root.attrs)?
    {
        return Ok(false);
    }
    for attribute in Attributes::new(root.attrs) {
        let (name, value) = attribute?;
        if !super::editor_metadata::known_root_attribute(name, value) {
            return Ok(false);
        }
    }
    if let Some(tokens) = root.attr(b"mc:Ignorable")? {
        if root.attr(b"xmlns:mc")?.is_none() {
            return Ok(false);
        }
        for token in tokens
            .split(u8::is_ascii_whitespace)
            .filter(|token| !token.is_empty())
        {
            let binding = match token {
                b"x14ac" => b"xmlns:x14ac".as_slice(),
                b"xr" => b"xmlns:xr".as_slice(),
                b"x16r2" => b"xmlns:x16r2".as_slice(),
                _ => return Ok(false),
            };
            if root.attr(binding)?.is_none() {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

fn explicit_empty_fill(bytes: &[u8]) -> Result<bool> {
    let mut reader = Reader::<32>::new(bytes)?;
    let mut stage = 0;
    let mut previous_end = 0;
    while let Some(tag) = reader.next()? {
        if !bytes[previous_end..tag.start]
            .iter()
            .all(u8::is_ascii_whitespace)
        {
            return Ok(false);
        }
        previous_end = tag.end;
        match (stage, tag.depth, tag.name, tag.kind) {
            (0, 0, b"fill", Kind::Start) if tag.attrs.iter().all(u8::is_ascii_whitespace) => {
                stage = 1
            }
            (1, 1, b"patternFill", Kind::Empty) => {
                let attributes = Attributes::new(tag.attrs).collect::<Result<Vec<_>>>()?;
                if attributes.as_slice() != [(b"patternType".as_slice(), b"none".as_slice())] {
                    return Ok(false);
                }
                stage = 2;
            }
            (2, 0, b"fill", Kind::End) => stage = 3,
            _ => return Ok(false),
        }
    }
    Ok(stage == 3 && bytes[previous_end..].iter().all(u8::is_ascii_whitespace))
}

#[cfg(test)]
mod tests {
    use super::super::StyleIdentity;
    use super::*;

    fn styles(flag: &str, base_fill: u32, fill: &str) -> Vec<u8> {
        let flag = if flag.is_empty() {
            String::new()
        } else {
            format!(" {flag}")
        };
        format!(
            r#"<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fills count="2">{fill}<fill><patternFill patternType="solid"/></fill></fills><cellStyleXfs count="1"><xf fillId="{base_fill}"/></cellStyleXfs><cellXfs count="1"><xf fillId="0" xfId="0"{flag}/></cellXfs></styleSheet>"#
        ).into_bytes()
    }

    #[test]
    fn current_empty_fill_survives_apply_flag_serialization() -> Result<()> {
        let fill = r#"<fill><patternFill patternType="none"/></fill>"#;
        let omitted = StyleIdentity::read(&styles("", 0, fill))?;
        for flag in [r#"applyFill="1""#, "applyFill='true'"] {
            let explicit = StyleIdentity::read(&styles(flag, 0, fill))?;
            assert_eq!(explicit.formats, omitted.formats);
            assert_eq!(explicit.context, omitted.context);
            assert!(explicit
                .editor_metadata_qualifications
                .contains(&"redundant_empty_fill_apply_flag"));
        }
        Ok(())
    }

    #[test]
    fn different_parent_or_painted_fill_retains_apply_flag() -> Result<()> {
        let empty = r#"<fill><patternFill patternType="none"/></fill>"#;
        let solid = r#"<fill><patternFill patternType="solid"/></fill>"#;
        for (base, fill) in [(1, empty), (0, solid)] {
            let explicit = StyleIdentity::read(&styles(r#"applyFill="1""#, base, fill))?;
            let omitted = StyleIdentity::read(&styles("", base, fill))?;
            assert_ne!(explicit.formats, omitted.formats);
            assert!(!explicit
                .editor_metadata_qualifications
                .contains(&"redundant_empty_fill_apply_flag"));
        }
        let explicit = StyleIdentity::read(&styles(r#"applyFill="1""#, 0, empty))?;
        let changed_parent = StyleIdentity::read(&styles("", 1, empty))?;
        assert_ne!(explicit.formats, changed_parent.formats);
        Ok(())
    }

    #[test]
    fn foreign_or_unknown_stylesheet_context_cannot_qualify() -> Result<()> {
        let fill = r#"<fill><patternFill patternType="none"/></fill>"#;
        let source = String::from_utf8(styles(r#"applyFill="1""#, 0, fill))?;
        for modified in [
            source.replace(
                "http://schemas.openxmlformats.org/spreadsheetml/2006/main",
                "urn:foreign",
            ),
            source.replace("<styleSheet ", "<styleSheet unknown=\"1\" "),
            source.replace("<styleSheet ", "<styleSheet mc:Ignorable=\"unknown\" "),
        ] {
            let identity = StyleIdentity::read(modified.as_bytes())?;
            assert!(!identity
                .editor_metadata_qualifications
                .contains(&"redundant_empty_fill_apply_flag"));
        }
        Ok(())
    }

    #[test]
    fn empty_fill_has_a_closed_shape() -> Result<()> {
        assert!(explicit_empty_fill(
            br#"<fill><patternFill patternType="none"/></fill>"#
        )?);
        for bytes in [
            br#"<fill><patternFill patternType="solid"/></fill>"#.as_slice(),
            br#"<fill><patternFill patternType="none"><fgColor rgb="FFFF0000"/></patternFill></fill>"#,
            br#"<fill><patternFill patternType="none"/><extLst/></fill>"#,
            br#"<fill>text<patternFill patternType="none"/></fill>"#,
            br#"<fill><patternFill/></fill>"#,
        ] {
            assert!(!explicit_empty_fill(bytes)?);
        }
        Ok(())
    }
}

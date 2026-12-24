//! Hash-bound ordinary notes cannot supply chart definitions or formulas.
use crate::regression::xml_views::{Attributes, Kind, Reader};
use anyhow::{ensure, Result};
use std::collections::BTreeSet;

pub(super) fn is_part(name: &str) -> bool {
    name.strip_prefix("xl/comments")
        .and_then(|tail| tail.strip_suffix(".xml"))
        .is_some_and(|index| !index.is_empty() && index.bytes().all(|byte| byte.is_ascii_digit()))
}

/// The complete payload remains in the shared fingerprint. This recognizer
/// admits only the ordinary note/text vocabulary, not threaded or extended notes.
pub(super) fn validate(bytes: &[u8]) -> Result<()> {
    let mut reader = Reader::<128>::new(bytes)?;
    let mut parents: Vec<&[u8]> = Vec::new();
    let mut root_seen = false;
    let mut revision = false;
    let mut compatibility = false;
    while let Some(tag) = reader.next()? {
        if tag.kind == Kind::End {
            ensure!(
                parents.pop() == Some(tag.name),
                "Mismatched comment element"
            );
            continue;
        }
        ensure!(tag.depth == parents.len(), "Unexpected comment nesting");
        let parent = parents.last().copied();
        let known = match (parent, tag.name) {
            (None, b"comments") => !root_seen,
            (Some(b"comments"), b"authors" | b"commentList") => true,
            (Some(b"authors"), b"author") => true,
            (Some(b"commentList"), b"comment") => true,
            (Some(b"comment"), b"text") => true,
            (Some(b"text"), b"t" | b"r") => true,
            (Some(b"r"), b"rPr" | b"t") => true,
            (
                Some(b"rPr"),
                b"b" | b"i" | b"u" | b"strike" | b"sz" | b"color" | b"rFont" | b"family"
                | b"charset" | b"vertAlign" | b"scheme" | b"outline" | b"shadow" | b"condense"
                | b"extend",
            ) => true,
            _ => false,
        };
        ensure!(known, "Unsupported comment dependency element");
        if parent.is_none() {
            root_seen = true;
            ensure!(
                tag.attr(b"xmlns")?
                    == Some(b"http://schemas.openxmlformats.org/spreadsheetml/2006/main"),
                "Unknown comment namespace"
            );
            revision = tag.attr(b"xmlns:xr")?
                == Some(b"http://schemas.microsoft.com/office/spreadsheetml/2014/revision");
            compatibility = tag.attr(b"xmlns:mc")?
                == Some(b"http://schemas.openxmlformats.org/markup-compatibility/2006");
        }
        let mut attributes = BTreeSet::new();
        for attribute in Attributes::new(tag.attrs) {
            let (name, value) = attribute?;
            ensure!(attributes.insert(name), "Duplicate comment attribute");
            let supported = match (tag.name, name) {
                (b"comments", b"xmlns") => {
                    value == b"http://schemas.openxmlformats.org/spreadsheetml/2006/main"
                }
                (b"comments", b"xmlns:xr") => revision,
                (b"comments", b"xmlns:mc") => compatibility,
                (b"comments", b"mc:Ignorable") => compatibility && revision && value == b"xr",
                (b"comment", b"ref") => {
                    super::super::conditional_formatting::cell_address(std::str::from_utf8(value)?)
                        .is_some()
                }
                (b"comment", b"authorId" | b"shapeId") => {
                    !value.is_empty() && value.iter().all(u8::is_ascii_digit)
                }
                (b"comment", b"xr:uid") => revision && valid_guid(value),
                (b"t", b"xml:space") => value == b"preserve" || value == b"default",
                (b"color", b"rgb" | b"indexed" | b"theme" | b"tint" | b"auto") => true,
                (
                    b"b" | b"i" | b"u" | b"strike" | b"sz" | b"rFont" | b"family" | b"charset"
                    | b"vertAlign" | b"scheme" | b"outline" | b"shadow" | b"condense" | b"extend",
                    b"val",
                ) => true,
                _ => false,
            };
            ensure!(supported, "Unsupported comment dependency attribute");
        }
        if tag.kind == Kind::Start {
            parents.push(tag.name);
        }
    }
    ensure!(
        root_seen && parents.is_empty(),
        "Incomplete comment dependency document"
    );
    Ok(())
}

fn valid_guid(value: &[u8]) -> bool {
    let body = value
        .strip_prefix(b"{")
        .and_then(|value| value.strip_suffix(b"}"))
        .unwrap_or(value);
    body.len() == 36
        && body.iter().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                *byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTE: &str = r#"<comments xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><authors><author>A</author></authors><commentList><comment ref="A1" authorId="0"><text><r><rPr><b/><sz val="9"/><color indexed="81"/><rFont val="Tahoma"/></rPr><t xml:space="preserve">Note</t></r></text></comment></commentList></comments>"#;

    #[test]
    fn ordinary_note_text_is_supported_without_ignoring_its_payload() -> Result<()> {
        validate(NOTE.as_bytes())?;
        assert!(is_part("xl/comments1.xml"));
        for name in [
            "xl/comments.xml",
            "xl/comments1.xml/extra",
            "customXml/comments1.xml",
            "xl/threadedComments/threadedComment1.xml",
        ] {
            assert!(!is_part(name));
        }
        Ok(())
    }

    #[test]
    fn unknown_note_vocabularies_and_reference_attributes_fail_closed() {
        for text in [
            NOTE.replace("<t xml:space=\"preserve\">", "<t xmlns=\"urn:unknown\">"),
            NOTE.replace("authorId=\"0\"", "authorId=\"0\" sheetId=\"1\""),
            NOTE.replace("ref=\"A1\"", "ref=\"Print_Area\""),
            NOTE.replace("<text>", "<text><formula>Sheet!A1</formula>"),
            NOTE.replace("<commentList>", "<commentList><extension/>"),
            NOTE.replace("indexed=\"81\"", "indexed=\"81\" xmlns:x=\"urn:unknown\""),
            NOTE.replace("authorId=\"0\"", "authorId=\"0\" authorId=\"1\""),
        ] {
            assert!(validate(text.as_bytes()).is_err(), "{text}");
        }
    }
}

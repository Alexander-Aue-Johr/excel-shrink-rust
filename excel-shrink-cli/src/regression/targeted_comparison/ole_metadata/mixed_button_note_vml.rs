//! Lossless parser views for mixed button/note VML. These views never replace
//! workbook parts and do not qualify controls or permit excluding capture areas.
use super::namespaces::Namespaces;
use crate::regression::xml_views::{Kind, Reader};
use anyhow::{ensure, Context, Result};
use std::collections::BTreeSet;

const VML: &str = "urn:schemas-microsoft-com:vml";
const OFFICE: &str = "urn:schemas-microsoft-com:office:office";

#[derive(Debug)]
pub(super) struct Views {
    pub buttons: Vec<u8>,
    pub notes: Vec<u8>,
    pub button_ids: BTreeSet<u32>,
    pub note_ids: BTreeSet<u32>,
}

/// Partition complete top-level byte spans; keep all shared headers and reject
/// unfamiliar top-level objects instead of silently dropping them from a view.
pub(super) fn read(bytes: &[u8]) -> Result<Views> {
    ensure!(bytes.len() <= 1024 * 1024, "Oversized mixed VML");
    let mut reader = Reader::<32>::new(bytes)?;
    let mut namespaces = Namespaces::default();
    let mut root_open = None;
    let mut root_close = None;
    let mut pending = None;
    let mut spans = Vec::new();
    let mut last_end = 0;
    let mut headers = BTreeSet::new();
    let mut ids = BTreeSet::new();
    let mut button_ids = BTreeSet::new();
    let mut note_ids = BTreeSet::new();
    let mut tokens = 0;
    while let Some(tag) = reader.next()? {
        tokens += 1;
        ensure!(tokens <= 32768, "Excessive mixed VML tokens");
        namespaces.observe(tag)?;
        if tag.depth == 0 {
            ensure!(
                tag.name == b"xml" && namespaces.element(tag.name)?.as_deref() == Some(""),
                "Unknown mixed VML root"
            );
            if tag.kind == Kind::Start {
                ensure!(
                    root_open.is_none() && bytes[..tag.start].iter().all(u8::is_ascii_whitespace),
                    "Unexpected content before mixed VML root"
                );
                root_open = Some(tag.end);
                last_end = tag.end;
            } else {
                ensure!(
                    tag.kind == Kind::End && root_close.is_none() && pending.is_none(),
                    "Unexpected mixed VML root closure"
                );
                ensure!(
                    bytes[last_end..tag.start]
                        .iter()
                        .all(u8::is_ascii_whitespace),
                    "Unexpected content between VML objects"
                );
                root_close = Some(tag.start);
                ensure!(
                    bytes[tag.end..].iter().all(u8::is_ascii_whitespace),
                    "Unexpected content after mixed VML root"
                );
            }
            continue;
        }
        if tag.local() == b"shape" {
            ensure!(
                tag.depth == 1 && namespaces.element(tag.name)?.as_deref() == Some(VML),
                "Nested or foreign mixed VML shape"
            );
        }
        if tag.depth != 1 {
            continue;
        }
        if tag.kind == Kind::End {
            let (start, family) = pending.take().context("Unmatched mixed VML object")?;
            spans.push((start, tag.end, family));
            last_end = tag.end;
            continue;
        }
        ensure!(
            root_open.is_some() && root_close.is_none() && pending.is_none(),
            "Object outside mixed VML root"
        );
        ensure!(
            bytes[last_end..tag.start]
                .iter()
                .all(u8::is_ascii_whitespace),
            "Unexpected content between mixed VML objects"
        );
        ensure!(tag.kind == Kind::Start, "Empty mixed VML object");
        let uri = namespaces.element(tag.name)?;
        let family = match (uri.as_deref(), tag.local()) {
            (Some(OFFICE), b"shapelayout") => {
                ensure!(headers.insert(0), "Duplicate mixed VML layout");
                0
            }
            (Some(VML), b"shapetype") => {
                let family = match tag.attr(b"id")? {
                    Some(b"_x0000_t201") => 1,
                    Some(b"_x0000_t202") => 2,
                    _ => anyhow::bail!("Unknown mixed VML shape type"),
                };
                ensure!(headers.insert(family), "Duplicate mixed VML shape type");
                family
            }
            (Some(VML), b"shape") => {
                let raw_id = tag
                    .attr(b"id")?
                    .and_then(|id| id.strip_prefix(b"_x0000_s"))
                    .context("Missing mixed VML shape identity")?;
                ensure!(
                    !raw_id.is_empty() && raw_id.iter().all(u8::is_ascii_digit),
                    "Malformed mixed VML shape identity"
                );
                let id: u32 = std::str::from_utf8(raw_id)?.parse()?;
                ensure!(
                    id > 0 && ids.insert(id),
                    "Duplicate mixed VML shape identity"
                );
                match tag.attr(b"type")? {
                    Some(b"#_x0000_t201") => {
                        button_ids.insert(id);
                        ensure!(button_ids.len() <= 32, "Excessive mixed VML buttons");
                        1
                    }
                    Some(b"#_x0000_t202") => {
                        note_ids.insert(id);
                        ensure!(note_ids.len() <= 512, "Excessive mixed VML notes");
                        2
                    }
                    _ => anyhow::bail!("Unknown mixed VML shape reference"),
                }
            }
            _ => anyhow::bail!("Unsupported mixed VML top-level object"),
        };
        pending = Some((tag.start, family));
    }
    let opening = root_open.context("Missing mixed VML root")?;
    let closing = root_close.context("Unclosed mixed VML root")?;
    ensure!(
        headers == BTreeSet::from([0, 1, 2]) && !button_ids.is_empty() && !note_ids.is_empty(),
        "Incomplete mixed button/note family"
    );
    let project = |family| {
        let mut view = bytes[..opening].to_vec();
        for &(start, end, owner) in &spans {
            if owner == 0 || owner == family {
                view.extend_from_slice(&bytes[start..end]);
            }
        }
        view.extend_from_slice(&bytes[closing..]);
        view
    };
    Ok(Views {
        buttons: project(1),
        notes: project(2),
        button_ids,
        note_ids,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const EIGHTEEN: &[u8] = include_bytes!("fixtures/power-east-buttons-notes-18.vml");
    const SIXTEEN: &[u8] = include_bytes!("fixtures/power-east-buttons-notes-16.vml");

    #[test]
    fn actual_mixed_views_preserve_every_button_and_note_identity() -> Result<()> {
        for (source, count) in [(EIGHTEEN, 18), (SIXTEEN, 16)] {
            let views = read(source)?;
            assert_eq!(views.button_ids.len(), 2);
            assert_eq!(views.note_ids.len(), count);
            let notes = super::super::legacy_notes::vml_frames(&views.notes)?;
            assert_eq!(
                notes
                    .iter()
                    .map(|note| note.shape_id)
                    .collect::<BTreeSet<_>>(),
                views.note_ids
            );
            assert_eq!(notes.len(), count);
            assert!(std::str::from_utf8(&views.buttons)?.contains("Button"));
            assert!(!std::str::from_utf8(&views.buttons)?.contains("ObjectType=\"Note\""));
        }
        Ok(())
    }

    #[test]
    fn unknown_objects_and_lost_boundaries_are_rejected() {
        let source = std::str::from_utf8(EIGHTEEN).unwrap();
        for changed in [
            source.replacen("urn:schemas-microsoft-com:vml", "urn:foreign", 1),
            source.replacen("_x0000_t201", "_x0000_t999", 1),
            source.replacen("</xml>", "<v:group></v:group></xml>", 1),
            source.replacen("</xml>", "stray text</xml>", 1),
            source.replacen("</xml>", "</xml><xml></xml>", 1),
            source.replacen("</xml>", "<!--unowned--></xml>", 1),
        ] {
            assert!(read(changed.as_bytes()).is_err());
        }
    }
}

//! Closed legacy-note identities, requiring independent native visibility observations.
use super::{namespaces::Namespaces, read_relationships};
use crate::regression::{
    office_plan::formula_worksheet_parts,
    streaming_xml::{self, Event},
    xml_views::{Kind, Reader},
};
use anyhow::{ensure, Context, Result};
use serde::Serialize;
use std::{collections::BTreeSet, fs::File, io::Read, path::Path};
use zip::ZipArchive;

const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const RELATIONSHIPS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/";
const VML: &str = "urn:schemas-microsoft-com:vml";
const OFFICE: &str = "urn:schemas-microsoft-com:office:office";
const EXCEL: &str = "urn:schemas-microsoft-com:office:excel";
const MAX_NOTES: usize = 512;

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(in crate::regression::targeted_comparison) struct Frame {
    pub shape_id: u32,
    pub row: u32,
    pub column: u32,
}

pub(in crate::regression::targeted_comparison) fn read(
    path: &Path,
    sheet: &str,
) -> Result<Vec<Frame>> {
    read_closed_family(path, sheet, Family::Notes)
}

/// A separate picture proof must close the single DrawingML drawing.
pub(in crate::regression::targeted_comparison) fn read_with_pictures(path: &Path, sheet: &str) -> Result<Vec<Frame>> {
    read_closed_family(path, sheet, Family::PicturesAndNotes)
}

/// A separate picture reader must close the drawing and its image relationships.
pub(in crate::regression::targeted_comparison) fn require_picture_sheet(path: &Path, sheet: &str) -> Result<()> {
    read_closed_family(path, sheet, Family::PicturesOnly).map(|_| ())
}

enum Family {
    Notes,
    PicturesAndNotes,
    PicturesOnly,
}

fn read_closed_family(path: &Path, sheet: &str, family: Family) -> Result<Vec<Frame>> {
    let with_pictures = matches!(family, Family::PicturesAndNotes | Family::PicturesOnly);
    let with_notes = matches!(family, Family::Notes | Family::PicturesAndNotes);
    let mut archive = ZipArchive::new(File::open(path)?)?;
    let part = formula_worksheet_parts(&mut archive)?
        .into_iter()
        .find_map(|(name, part)| (name == sheet).then_some(part))
        .context("Legacy-note worksheet missing")?;
    let relationships = read_relationships(&mut archive, &part)?;
    let hyperlinks = super::passive_cell_hyperlinks::read(&mut archive, &part, &relationships)?;
    ensure!(
        relationships.iter().all(|(id, relation)| {
            !relation.external
                && relation.element_namespace.as_deref()
                    == Some("http://schemas.openxmlformats.org/package/2006/relationships")
                && ["printerSettings"]
                    .iter()
                    .any(|kind| relation.kind == format!("{RELATIONSHIPS}{kind}"))
                || (with_notes && !relation.external
                    && relation.element_namespace.as_deref()
                        == Some("http://schemas.openxmlformats.org/package/2006/relationships")
                    && ["comments", "vmlDrawing"].iter()
                        .any(|kind| relation.kind == format!("{RELATIONSHIPS}{kind}")))
                || (with_pictures && !relation.external
                    && relation.element_namespace.as_deref()
                        == Some("http://schemas.openxmlformats.org/package/2006/relationships")
                    && relation.kind == format!("{RELATIONSHIPS}drawing"))
                || hyperlinks.contains(id)
        }),
        "Worksheet has relationships outside the closed note family"
    );
    let comments: Vec<_> = relationships
        .values()
        .filter(|relation| relation.kind == format!("{RELATIONSHIPS}comments"))
        .collect();
    let drawings: Vec<_> = relationships
        .iter()
        .filter(|(_, relation)| relation.kind == format!("{RELATIONSHIPS}vmlDrawing"))
        .collect();
    ensure!(
        comments.len() == usize::from(with_notes) && drawings.len() == usize::from(with_notes),
        "Unexpected note or VML part count for the closed family"
    );
    let mut namespace = Namespaces::default();
    let mut references = 0;
    let picture_drawings: Vec<_> = relationships.iter()
        .filter(|(_, relation)| relation.kind == format!("{RELATIONSHIPS}drawing"))
        .collect();
    ensure!(picture_drawings.len() == usize::from(with_pictures), "Ambiguous mixed picture drawing");
    let mut picture_references = 0;
    streaming_xml::scan(archive.by_name(&part)?, |event| {
        if let Event::Tag(tag) = event {
            namespace.observe(tag)?;
            if tag.kind == Kind::End {
                return Ok(());
            }
            ensure!(
                !matches!(
                    tag.local(),
                    b"oleObjects" | b"controls" | b"legacyDrawingHF" | b"picture"
                ),
                "Mixed worksheet drawing objects"
            );
            if tag.local() == b"drawing" {
                ensure!(with_pictures && tag.depth == 1
                    && namespace.element(tag.name)?.as_deref() == Some(MAIN)
                    && namespace.element(b"r:id")?.as_deref() == Some(RELATIONSHIPS.trim_end_matches('/'))
                    && tag.attr(b"r:id")? == Some(picture_drawings[0].0.as_bytes()),
                    "Unresolved mixed picture drawing");
                picture_references += 1;
            }
            if tag.local() == b"legacyDrawing" {
                ensure!(
                    with_notes && tag.depth == 1
                        && tag.name == b"legacyDrawing"
                        && namespace.element(tag.name)?.as_deref() == Some(MAIN)
                        && namespace.element(b"r:id")?.as_deref()
                            == Some(RELATIONSHIPS.trim_end_matches('/'))
                        && tag.attr(b"r:id")? == Some(drawings[0].0.as_bytes()),
                    "Unresolved legacy-note drawing reference"
                );
                references += 1;
            }
        }
        Ok(())
    })?;
    ensure!(references == usize::from(with_notes), "Ambiguous legacy-note drawing references");
    ensure!(picture_references == usize::from(with_pictures), "Ambiguous mixed picture drawing references");
    if !with_notes {
        return Ok(Vec::new());
    }
    let mut load = |name: &str| -> Result<Vec<u8>> {
        let mut entry = archive.by_name(name)?;
        ensure!(
            entry.size() <= 1024 * 1024,
            "Oversized legacy-note metadata"
        );
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes)?;
        Ok(bytes)
    };
    let anchors = comment_anchors(&load(&comments[0].target)?)?;
    let frames = vml_frames(&load(&drawings[0].1.target)?)?;
    ensure!(
        read_relationships(&mut archive, &drawings[0].1.target)?.is_empty(),
        "VML note has additional relationships"
    );
    ensure!(
        frames
            .iter()
            .map(|frame| (frame.row, frame.column))
            .collect::<BTreeSet<_>>()
            == anchors,
        "Note cells and VML anchors do not correspond"
    );
    Ok(frames)
}

pub(super) fn comment_anchors(bytes: &[u8]) -> Result<BTreeSet<(u32, u32)>> {
    let mut reader = Reader::<128>::new(bytes)?;
    let mut namespace = Namespaces::default();
    let mut anchors = BTreeSet::new();
    let mut inside_comment_list = false;
    while let Some(tag) = reader.next()? {
        namespace.observe(tag)?;
        if tag.kind == Kind::End {
            if tag.depth == 1 {
                inside_comment_list = false;
            }
            continue;
        }
        if tag.depth == 0 {
            ensure!(
                tag.local() == b"comments" && namespace.element(tag.name)?.as_deref() == Some(MAIN),
                "Unknown comments root"
            );
        }
        if tag.depth == 1 {
            ensure!(
                matches!(tag.local(), b"authors" | b"commentList")
                    && namespace.element(tag.name)?.as_deref() == Some(MAIN),
                "Unknown comments metadata"
            );
            inside_comment_list = tag.local() == b"commentList" && tag.kind == Kind::Start;
        }
        if tag.local() == b"comment" {
            ensure!(
                tag.depth == 2
                    && inside_comment_list
                    && namespace.element(tag.name)?.as_deref() == Some(MAIN),
                "Unknown comment namespace or position"
            );
            let reference =
                std::str::from_utf8(tag.attr(b"ref")?.context("Comment cell missing")?)?;
            let area = super::super::content_bounds::Rectangle::parse(reference)?;
            ensure!(
                area.top == area.bottom
                    && area.left == area.right
                    && anchors.insert((area.top, area.left))
                    && anchors.len() <= MAX_NOTES,
                "Ambiguous or excessive note anchors"
            );
        }
    }
    ensure!(!anchors.is_empty(), "No legacy notes");
    Ok(anchors)
}

pub(super) fn vml_frames(bytes: &[u8]) -> Result<Vec<Frame>> {
    let mut namespace = Namespaces::default();
    let mut frames = Vec::new();
    let mut active: Option<(u32, Option<u32>, Option<u32>, usize)> = None;
    let mut coordinate: Option<(bool, Vec<u8>)> = None;
    let mut inside_client_data = false;
    streaming_xml::scan(bytes, |event| {
        match event {
            Event::Tag(tag) => {
                namespace.observe(tag)?;
                if tag.depth == 0 && tag.kind != Kind::End {
                    ensure!(
                        tag.name == b"xml" && namespace.element(tag.name)?.as_deref() == Some(""),
                        "Unknown VML root"
                    );
                }
                if tag.kind != Kind::End && tag.depth == 1 {
                    let uri = namespace.element(tag.name)?;
                    ensure!(
                        (matches!(tag.local(), b"shape" | b"shapetype")
                            && uri.as_deref() == Some(VML))
                            || (tag.local() == b"shapelayout" && uri.as_deref() == Some(OFFICE)),
                        "VML contains an unsupported top-level object"
                    );
                }
                if tag.local() == b"shape" {
                    ensure!(
                        tag.depth == 1 && namespace.element(tag.name)?.as_deref() == Some(VML),
                        "Nested or foreign VML shape"
                    );
                    if tag.kind == Kind::End {
                        let (id, row, column, clients) =
                            active.take().context("Unmatched note shape")?;
                        ensure!(
                            clients == 1 && !inside_client_data && coordinate.is_none(),
                            "Ambiguous note client data"
                        );
                        frames.push(Frame {
                            shape_id: id,
                            row: row.context("Note row missing")?,
                            column: column.context("Note column missing")?,
                        });
                        ensure!(frames.len() <= MAX_NOTES, "Excessive VML notes");
                    } else {
                        ensure!(
                            active.is_none() && tag.kind == Kind::Start,
                            "Empty or nested note shape"
                        );
                        let id = tag
                            .attr(b"id")?
                            .and_then(|value| value.strip_prefix(b"_x0000_s"))
                            .context("Unknown note shape identity")?;
                        let id = std::str::from_utf8(id)?.parse()?;
                        ensure!(id > 0, "Invalid note shape identity");
                        active = Some((id, None, None, 0));
                    }
                }
                if let Some((_, row, column, clients)) = active.as_mut() {
                    if tag.local() == b"ClientData" && tag.kind != Kind::End {
                        ensure!(
                            tag.depth == 2
                                && namespace.element(tag.name)?.as_deref() == Some(EXCEL)
                                && tag.attr(b"ObjectType")? == Some(b"Note"),
                            "Non-note VML client data"
                        );
                        *clients += 1;
                        inside_client_data = tag.kind == Kind::Start;
                    } else if tag.local() == b"ClientData" && tag.kind == Kind::End {
                        ensure!(
                            inside_client_data && tag.depth == 2,
                            "Unmatched note client data"
                        );
                        inside_client_data = false;
                    }
                    if matches!(tag.local(), b"Row" | b"Column") {
                        ensure!(
                            inside_client_data
                                && tag.depth == 3
                                && namespace.element(tag.name)?.as_deref() == Some(EXCEL),
                            "Unknown note coordinate"
                        );
                        if tag.kind == Kind::Start {
                            ensure!(coordinate.is_none(), "Nested note coordinates");
                            coordinate = Some((tag.local() == b"Row", Vec::new()));
                        } else if tag.kind == Kind::End {
                            let (is_row, text) =
                                coordinate.take().context("Note coordinate text missing")?;
                            let value: u32 = std::str::from_utf8(&text)?.trim().parse()?;
                            ensure!(
                                value < if is_row { 1_048_576 } else { 16_384 },
                                "Note outside worksheet"
                            );
                            let destination = if is_row { row } else { column };
                            ensure!(
                                destination.replace(value + 1).is_none(),
                                "Duplicate note coordinate"
                            );
                        }
                    }
                }
            }
            Event::Text(bytes) | Event::Cdata(bytes) => {
                if let Some((_, text)) = coordinate.as_mut() {
                    ensure!(text.len() + bytes.len() <= 32, "Oversized note coordinate");
                    text.extend_from_slice(bytes);
                } else if active.is_none() {
                    ensure!(
                        bytes.iter().all(u8::is_ascii_whitespace),
                        "Text outside a VML note shape"
                    );
                }
            }
        }
        Ok(())
    })?;
    let ids: BTreeSet<_> = frames.iter().map(|frame| frame.shape_id).collect();
    let cells: BTreeSet<_> = frames
        .iter()
        .map(|frame| (frame.row, frame.column))
        .collect();
    ensure!(
        !frames.is_empty()
            && active.is_none()
            && coordinate.is_none()
            && ids.len() == frames.len()
            && cells.len() == frames.len(),
        "Ambiguous VML note identities"
    );
    Ok(frames)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(client: &str) -> String {
        format!(
            r#"<xml xmlns:v="urn:schemas-microsoft-com:vml" xmlns:x="urn:schemas-microsoft-com:office:excel"><v:shape id="_x0000_s1026"><x:ClientData ObjectType="{client}"><x:Row>2</x:Row><x:Column>2</x:Column></x:ClientData></v:shape></xml>"#
        )
    }

    #[test]
    fn closed_note_identity_preserves_its_cell() -> Result<()> {
        assert_eq!(
            vml_frames(fixture("Note").as_bytes())?,
            vec![Frame {
                shape_id: 1026,
                row: 3,
                column: 3
            }]
        );
        assert!(vml_frames(fixture("Button").as_bytes()).is_err());
        assert!(vml_frames(
            fixture("Note")
                .replace("<x:Row>", "<x:Row xmlns:x=\"foreign\">")
                .as_bytes()
        )
        .is_err());
        assert!(vml_frames(
            fixture("Note")
                .replace("</xml>", "<v:background/></xml>")
                .as_bytes()
        )
        .is_err());
        Ok(())
    }

    #[test]
    fn comments_require_unique_single_cell_anchors() -> Result<()> {
        let xml = format!(
            r#"<comments xmlns="{MAIN}"><authors/><commentList><comment ref="C3"/></commentList></comments>"#
        );
        assert_eq!(comment_anchors(xml.as_bytes())?, [(3, 3)].into());
        assert!(comment_anchors(xml.replace("C3", "C3:D4").as_bytes()).is_err());
        assert!(comment_anchors(
            format!(
                r#"<comments xmlns="{MAIN}"><authors><comment ref="C3"/></authors></comments>"#
            )
            .as_bytes()
        )
        .is_err());
        assert!(comment_anchors(
            xml.replace(
                "<comment ref=\"C3\"/>",
                "<comment ref=\"C3\"/><comment ref=\"C3\"/>"
            )
            .as_bytes()
        )
        .is_err());
        Ok(())
    }

    #[test]
    #[ignore = "Requires LEGACY_NOTE_WORKBOOK and LEGACY_NOTE_SHEET retained native fixture"]
    fn retained_legacy_note_package_has_closed_anchors() -> Result<()> {
        let path = std::env::var("LEGACY_NOTE_WORKBOOK")?;
        let sheet = std::env::var("LEGACY_NOTE_SHEET")?;
        let frames = read(Path::new(&path), &sheet)?;
        assert!(!frames.is_empty());
        assert!(frames.len() <= MAX_NOTES);
        Ok(())
    }
}

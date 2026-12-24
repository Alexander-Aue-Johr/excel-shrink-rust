//! Read the closed Radio/GroupBox/Scroll VML templates without granting coverage.
//!
//! Point styles are only source observations: native group/grid placement can
//! differ. Package closure and native correspondence must qualify them later.
use super::{attributes, namespaces::Namespaces, vml_geometry};
use crate::regression::{
    streaming_xml::{self, Event},
    targeted_comparison::capture_layout::Geometry,
    xml_views::Kind,
};
use anyhow::{ensure, Context, Result};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const TEMPLATE: &[u8] = include_bytes!("fixtures/raspberry-legacy-controls.vml");

mod metadata;
pub(super) mod native;
pub(super) mod package;
mod properties;

#[derive(Debug, Serialize)]
pub(in crate::regression::targeted_comparison) struct Frame {
    pub shape_id: u32,
    pub object_type: String,
    pub geometry: Geometry,
    pub source_style: String,
    pub anchor: [u32; 8],
    pub caption: Option<String>,
    pub linked_cell: Option<String>,
    pub client_data: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Token {
    name: String,
    depth: usize,
    kind: Kind,
    attrs: BTreeMap<String, String>,
    text: String,
}

pub(super) fn read(bytes: &[u8]) -> Result<Vec<Frame>> {
    let (header, shapes) = split(bytes)?;
    let (template_header, prototypes) = split(TEMPLATE)?;
    ensure!(
        header == template_header,
        "Unknown legacy-control VML header"
    );
    let templates = prototypes
        .into_iter()
        .map(normalize)
        .collect::<Result<Vec<_>>>()?;
    let mut ids = BTreeSet::new();
    shapes
        .into_iter()
        .map(|shape| {
            let (frame, normalized) = normalize(shape)?;
            ensure!(
                ids.insert(frame.shape_id),
                "Duplicate legacy-control shape identity"
            );
            ensure!(
                templates
                    .iter()
                    .any(|(_, expected)| *expected == normalized),
                "VML is outside the closed legacy-control templates"
            );
            Ok(frame)
        })
        .collect()
}

fn require_namespace(name: &str, scope: &Namespaces) -> Result<()> {
    let expected = match name.split_once(':') {
        Some(("v", _)) => "urn:schemas-microsoft-com:vml",
        Some(("o", _)) => "urn:schemas-microsoft-com:office:office",
        Some(("x", _)) => "urn:schemas-microsoft-com:office:excel",
        None => "",
        _ => anyhow::bail!("Unknown legacy-control namespace prefix"),
    };
    ensure!(
        scope.element(name.as_bytes())?.as_deref() == Some(expected),
        "Foreign legacy-control namespace"
    );
    Ok(())
}

fn split(bytes: &[u8]) -> Result<(Vec<Token>, Vec<Vec<Token>>)> {
    ensure!(
        bytes.len() <= 1024 * 1024,
        "Legacy-control VML exceeds byte budget"
    );
    super::super::shared_string_append::require_known_processing_instructions(bytes)?;
    let mut scope = Namespaces::default();
    let mut tokens = Vec::<Token>::new();
    let mut stack = Vec::<usize>::new();
    streaming_xml::scan(bytes, |event| {
        match event {
            Event::Tag(tag) => {
                scope.observe(tag)?;
                let name = std::str::from_utf8(tag.name)?.to_owned();
                if tag.kind == Kind::End {
                    let start = stack.pop().context("Legacy-control end without start")?;
                    ensure!(
                        tokens[start].name == name && tag.depth == stack.len(),
                        "Unbalanced legacy-control VML"
                    );
                } else {
                    ensure!(
                        tag.depth == stack.len() && tag.depth <= 16,
                        "Invalid legacy-control depth"
                    );
                    require_namespace(&name, &scope)?;
                }
                let mut attrs = BTreeMap::new();
                for (key, value) in attributes(tag.attrs)? {
                    if key == "xmlns" || key.starts_with("xmlns:") {
                        continue;
                    }
                    if key.contains(':') {
                        require_namespace(&key, &scope)?;
                    }
                    ensure!(
                        attrs.insert(key, value).is_none(),
                        "Duplicate legacy-control attribute"
                    );
                }
                ensure!(tokens.len() < 4096, "Legacy-control node budget exceeded");
                if tag.kind == Kind::Start {
                    stack.push(tokens.len());
                }
                tokens.push(Token {
                    name,
                    depth: tag.depth,
                    kind: tag.kind,
                    attrs,
                    text: String::new(),
                });
            }
            Event::Text(text) => {
                if let Some(index) = stack.last() {
                    ensure!(
                        tokens[*index].text.len() + text.len() <= 2048,
                        "Legacy-control text budget exceeded"
                    );
                    tokens[*index].text.push_str(std::str::from_utf8(text)?);
                } else {
                    ensure!(
                        text.iter().all(u8::is_ascii_whitespace),
                        "Text outside legacy-control root"
                    );
                }
            }
            Event::Cdata(_) => anyhow::bail!("Legacy-control CDATA is unsupported"),
        }
        Ok(())
    })?;
    ensure!(stack.is_empty(), "Incomplete legacy-control VML");
    let mut header = Vec::new();
    let mut shapes = Vec::new();
    let mut index = 0;
    while index < tokens.len() {
        let token = &tokens[index];
        if token.name == "v:shape" && token.depth == 1 && token.kind == Kind::Start {
            let end = (index + 1..tokens.len())
                .find(|&end| {
                    tokens[end].name == "v:shape"
                        && tokens[end].depth == 1
                        && tokens[end].kind == Kind::End
                })
                .context("Incomplete legacy-control shape")?;
            ensure!(shapes.len() < 64, "Too many legacy controls");
            shapes.push(tokens[index..=end].to_vec());
            index = end + 1;
        } else {
            let mut token = token.clone();
            ensure!(
                token.text.trim().is_empty(),
                "Unexpected legacy-control header text"
            );
            token.text.clear();
            if token.name == "o:idmap" && token.kind != Kind::End {
                token
                    .attrs
                    .get("data")
                    .context("Missing legacy ID map")?
                    .parse::<u32>()?;
                token.attrs.insert("data".into(), "<id-map>".into());
            }
            header.push(token);
            index += 1;
        }
    }
    ensure!(!shapes.is_empty(), "No legacy controls");
    Ok((header, shapes))
}

fn normalize(mut tokens: Vec<Token>) -> Result<(Frame, Vec<Token>)> {
    let shape = tokens.first_mut().context("Missing legacy control")?;
    let shape_id = shape
        .attrs
        .get("id")
        .and_then(|value| value.strip_prefix("_x0000_s"))
        .context("Invalid legacy-control ID")?
        .parse::<u32>()?;
    ensure!(shape_id > 0, "Zero legacy-control ID");
    shape.attrs.insert("id".into(), "<shape-id>".into());
    let source_style = shape
        .attrs
        .get("style")
        .context("Missing legacy-control style")?
        .clone();
    let geometry = match vml_geometry::observe(Some(&source_style)) {
        vml_geometry::Observation::ParsedPoints { geometry } => geometry,
        _ => anyhow::bail!("Unsupported legacy-control point style"),
    };
    ensure!(!geometry.empty(), "Empty legacy-control source rectangle");
    shape.attrs.insert("style".into(), "<point-style>".into());
    if let Some(value) = shape.attrs.get_mut("alt") {
        ensure!(
            value.len() <= 2048,
            "Excessive legacy-control alternative text"
        );
        *value = "<alternative-text>".into();
    }
    let mut object_type = None;
    let mut anchor = None;
    let mut caption = None;
    let mut linked_cell = None;
    let mut client_data = BTreeMap::new();
    for token in &mut tokens {
        if token.kind == Kind::End {
            continue;
        }
        let text = super::decode_attr(token.text.trim().as_bytes())?;
        if token.name.starts_with("x:") && token.name != "x:ClientData" {
            ensure!(
                client_data
                    .insert(token.name[2..].to_owned(), text.clone())
                    .is_none(),
                "Repeated legacy-control client field"
            );
        }
        match token.name.as_str() {
            "x:ClientData" => {
                let kind = token
                    .attrs
                    .get("ObjectType")
                    .context("Missing legacy-control type")?;
                ensure!(
                    matches!(kind.as_str(), "Radio" | "GBox" | "Scroll"),
                    "Unsupported legacy-control type"
                );
                ensure!(
                    object_type.replace(kind.clone()).is_none(),
                    "Repeated control client data"
                );
            }
            "x:Anchor" => {
                let values = text
                    .split(',')
                    .map(|value| value.trim().parse::<u32>().map_err(anyhow::Error::from))
                    .collect::<Result<Vec<_>>>()?;
                let coordinates: [u32; 8] = values
                    .try_into()
                    .map_err(|_| anyhow::anyhow!("Invalid legacy anchor length"))?;
                ensure!(
                    coordinates[0] <= coordinates[4]
                        && coordinates[2] <= coordinates[6]
                        && coordinates[4] < 16_384
                        && coordinates[6] < 1_048_576
                        && coordinates.iter().all(|value| *value <= 1_048_576),
                    "Invalid legacy-control anchor"
                );
                ensure!(
                    anchor.replace(coordinates).is_none(),
                    "Repeated legacy-control anchor"
                );
                token.text = "<cell-anchor>".into();
                continue;
            }
            "font" => {
                let raw_caption = super::decode_attr(token.text.as_bytes())?;
                ensure!(
                    caption.replace(raw_caption).is_none(),
                    "Repeated legacy-control caption"
                );
                token.text = "<caption>".into();
                continue;
            }
            "x:FmlaLink" => {
                ensure!(
                    !text.is_empty() && text.len() <= 256,
                    "Invalid legacy-control linked cell"
                );
                ensure!(
                    linked_cell.replace(text.clone()).is_none(),
                    "Repeated legacy-control link"
                );
                token.text = "<linked-cell>".into();
                continue;
            }
            _ => {}
        }
        token.text = text;
    }
    Ok((
        Frame {
            shape_id,
            object_type: object_type.context("Missing legacy-control type")?,
            geometry,
            source_style,
            anchor: anchor.context("Missing legacy-control anchor")?,
            caption,
            linked_cell,
            client_data,
        },
        tokens,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_actual_control_kinds_without_claiming_native_placement() -> Result<()> {
        let frames = read(TEMPLATE)?;
        assert_eq!(frames.len(), 18);
        assert_eq!(
            frames
                .iter()
                .filter(|frame| frame.object_type == "Radio")
                .count(),
            14
        );
        let scroll = frames
            .iter()
            .find(|frame| frame.object_type == "Scroll")
            .unwrap();
        assert_eq!(scroll.shape_id, 1049);
        assert_eq!(scroll.linked_cell.as_deref(), Some("underlying!$J$29"));
        assert_eq!(scroll.geometry.top, 72.0);
        Ok(())
    }

    #[test]
    fn rejects_unknown_behavior_effects_namespace_and_duplicate_ids() {
        let source = std::str::from_utf8(TEMPLATE).unwrap();
        for altered in [
            source.replace("ObjectType=\"Radio\"", "ObjectType=\"Checkbox\""),
            source.replace(
                "<x:NoThreeD/>",
                "<x:NoThreeD/><x:FmlaMacro>Run</x:FmlaMacro>",
            ),
            source.replace("<v:shape ", "<v:shape unknown=\"1\" "),
            source.replace("urn:schemas-microsoft-com:vml", "urn:foreign"),
            source.replace("_x0000_s1031", "_x0000_s1029"),
            source.replace("width:65.25pt", "width:65.25pt;rotation:20"),
            source.replace("<x:Max>2020</x:Max>", "<x:Max>9999</x:Max>"),
        ] {
            assert_ne!(altered, source);
            assert!(read(altered.as_bytes()).is_err());
        }
    }
}

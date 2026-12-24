//! Match the complete closed compatibility template, preserving every variable display field.
//!
//! The retained XML fixture defines the exact standard button styling and tree.
//! Only validated identities, captions, coordinates and editor creation IDs vary.
//! Unknown nodes, attributes, formatting, actions and relationships retain fallback.
use super::{attributes, exact_attributes, Node, MAX_BUTTONS, MAX_BYTES};
use crate::regression::{
    streaming_xml::{self, Event},
    targeted_comparison::ole_metadata::namespaces::Namespaces,
    xml_views::Kind,
};
use anyhow::{ensure, Context, Result};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const XDR: &str = "http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing";
const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const A14: &str = "http://schemas.microsoft.com/office/drawing/2010/main";
const A16: &str = "http://schemas.microsoft.com/office/drawing/2014/main";
const MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";
const TEMPLATE: &[u8] = include_bytes!("../fixtures/acropora-form-button-drawing.xml");

pub(super) mod selection;
pub(in crate::regression::targeted_comparison::ole_metadata) use selection::read as read_selection;

#[derive(Debug, Serialize)]
pub(in crate::regression::targeted_comparison) struct Frame {
    pub shape_id: u32,
    pub name: String,
    pub caption: String,
    pub creation_id: String,
    /// col, colOff, row, rowOff for each endpoint; all are zero-based source coordinates.
    pub from: [u32; 4],
    pub to: [u32; 4],
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Token {
    name: String,
    kind: Kind,
    depth: usize,
    attrs: BTreeMap<String, String>,
    text: String,
}

enum Endpoint {
    From,
    To,
}

pub(super) fn read(bytes: &[u8]) -> Result<Vec<Frame>> {
    read_against_template(bytes, TEMPLATE)
}

/// The zero-size hidden compatibility proxy is not a native visibility proof.
/// Native button bounds and the independent VML representation remain required.
pub(in crate::regression::targeted_comparison::ole_metadata) fn read_external_arial(
    bytes: &[u8],
) -> Result<Vec<Frame>> {
    read_against_template(
        bytes,
        include_bytes!("../fixtures/power-east-button-drawing-1.xml"),
    )
}

fn read_against_template(bytes: &[u8], template: &[u8]) -> Result<Vec<Frame>> {
    let prototype = anchors(template)?
        .into_iter()
        .next()
        .context("Button template anchor missing")?;
    let (_, expected) = normalize(prototype).context("Invalid closed button DrawingML template")?;
    let mut frames = Vec::new();
    let mut ids = BTreeSet::new();
    let mut names = BTreeSet::new();
    for anchor in anchors(bytes)? {
        let (frame, normalized) = normalize(anchor)?;
        ensure!(
            normalized == expected,
            "DrawingML is outside the closed button template"
        );
        ensure!(
            ids.insert(frame.shape_id) && names.insert(frame.name.clone()),
            "Duplicate DrawingML button identity"
        );
        frames.push(frame);
    }
    Ok(frames)
}

fn expanded(scope: &Namespaces, name: &[u8], attribute: bool) -> Result<String> {
    let raw = std::str::from_utf8(name)?;
    if attribute && !raw.contains(':') {
        return Ok(raw.into());
    }
    let namespace = scope
        .element(name)?
        .context("Undeclared button DrawingML prefix")?;
    let local = raw.rsplit(':').next().unwrap();
    Ok(format!("{{{namespace}}}{local}"))
}

fn key(namespace: &str, local: &str) -> String {
    format!("{{{namespace}}}{local}")
}

fn anchors(bytes: &[u8]) -> Result<Vec<Vec<Token>>> {
    anchors_with_budget(bytes, 256)
}

fn anchors_with_budget(bytes: &[u8], maximum_nodes: usize) -> Result<Vec<Vec<Token>>> {
    ensure!(
        bytes.len() <= MAX_BYTES,
        "Button DrawingML exceeds byte budget"
    );
    super::super::super::shared_string_append::require_known_processing_instructions(bytes)?;
    let mut scope = Namespaces::default();
    let mut stack = Vec::<(Vec<u8>, String)>::new();
    let mut root_seen = false;
    let mut wrapper = false;
    let mut choices = 0;
    let mut fallbacks = 0;
    let mut wrapper_anchors = 0;
    let mut anchor_depth = None;
    let mut current = Vec::new();
    let mut result = Vec::new();
    streaming_xml::scan(bytes, |event| {
        match event {
            Event::Tag(tag) => {
                scope.observe(tag)?;
                if tag.kind == Kind::End {
                    let (raw, name) = stack.pop().context("DrawingML end without start")?;
                    ensure!(
                        raw == tag.name && stack.len() == tag.depth,
                        "Unbalanced button DrawingML"
                    );
                    if let Some(depth) = anchor_depth {
                        current.push(Token {
                            name,
                            kind: Kind::End,
                            depth: tag.depth - depth,
                            attrs: BTreeMap::new(),
                            text: String::new(),
                        });
                        if tag.depth == depth {
                            result.push(std::mem::take(&mut current));
                            anchor_depth = None;
                        }
                    } else if tag.depth == 1 && name == key(MC, "AlternateContent") {
                        ensure!(
                            wrapper && choices == 1 && fallbacks == 1 && wrapper_anchors == 1,
                            "Incomplete button compatibility alternatives"
                        );
                        wrapper = false;
                    }
                    return Ok(());
                }
                ensure!(
                    tag.depth == stack.len(),
                    "Unexpected button DrawingML depth"
                );
                let name = expanded(&scope, tag.name, false)?;
                let mut attrs = BTreeMap::new();
                for (raw, value) in attributes(tag.attrs)? {
                    if raw == "xmlns" || raw.starts_with("xmlns:") {
                        continue;
                    }
                    ensure!(
                        attrs
                            .insert(expanded(&scope, raw.as_bytes(), true)?, value)
                            .is_none(),
                        "Duplicate expanded DrawingML attribute"
                    );
                }
                if anchor_depth.is_none() {
                    if tag.depth == 0 {
                        ensure!(
                            !root_seen
                                && name == key(XDR, "wsDr")
                                && attrs.is_empty()
                                && tag.kind == Kind::Start,
                            "Unknown button DrawingML root"
                        );
                        root_seen = true;
                    } else if tag.depth == 1 && name == key(MC, "AlternateContent") {
                        ensure!(
                            !wrapper && attrs.is_empty() && tag.kind == Kind::Start,
                            "Unknown button compatibility wrapper"
                        );
                        wrapper = true;
                        choices = 0;
                        fallbacks = 0;
                        wrapper_anchors = 0;
                    } else if tag.depth == 2 && wrapper && name == key(MC, "Choice") {
                        choices += 1;
                        ensure!(
                            choices == 1 && fallbacks == 0 && tag.kind == Kind::Start,
                            "Ambiguous button compatibility choice"
                        );
                        exact_attributes(
                            &Node {
                                attrs: attrs.clone(),
                                text: String::new(),
                            },
                            &[("Requires", "a14")],
                        )?;
                        ensure!(
                            scope.element(b"a14:compatExt")?.as_deref() == Some(A14),
                            "Foreign button compatibility feature"
                        );
                    } else if tag.depth == 2 && wrapper && name == key(MC, "Fallback") {
                        fallbacks += 1;
                        ensure!(
                            fallbacks == 1
                                && choices == 1
                                && wrapper_anchors == 1
                                && tag.kind == Kind::Empty
                                && attrs.is_empty(),
                            "Nonempty or misplaced button compatibility fallback"
                        );
                    } else if name == key(XDR, "twoCellAnchor") {
                        let inside_choice = tag.depth == 3
                            && wrapper
                            && choices == 1
                            && stack
                                .last()
                                .is_some_and(|(_, name)| *name == key(MC, "Choice"));
                        ensure!(
                            (tag.depth == 1 && !wrapper) || inside_choice,
                            "Button anchor outside its closed container"
                        );
                        ensure!(
                            result.len() < MAX_BUTTONS && tag.kind == Kind::Start,
                            "Empty or excessive button anchors"
                        );
                        if wrapper {
                            wrapper_anchors += 1;
                            ensure!(
                                wrapper_anchors == 1,
                                "Multiple button anchors in one choice"
                            );
                        }
                        anchor_depth = Some(tag.depth);
                    } else {
                        anyhow::bail!("Unknown object in button DrawingML");
                    }
                }
                if let Some(depth) = anchor_depth {
                    ensure!(
                        current.len() < maximum_nodes,
                        "Button DrawingML node budget exceeded"
                    );
                    current.push(Token {
                        name: name.clone(),
                        kind: tag.kind,
                        depth: tag.depth - depth,
                        attrs,
                        text: String::new(),
                    });
                }
                if tag.kind == Kind::Start {
                    stack.push((tag.name.to_vec(), name));
                }
            }
            Event::Text(bytes) if anchor_depth.is_some() => {
                let token = current
                    .last_mut()
                    .context("DrawingML text outside anchor")?;
                ensure!(
                    token.text.len() + bytes.len() <= 2048,
                    "Button DrawingML text exceeds budget"
                );
                token.text.push_str(std::str::from_utf8(bytes)?);
            }
            Event::Text(bytes) => ensure!(
                bytes.iter().all(u8::is_ascii_whitespace),
                "Unexpected DrawingML wrapper text"
            ),
            Event::Cdata(_) => anyhow::bail!("Unsupported button DrawingML CDATA"),
        }
        Ok(())
    })?;
    ensure!(
        root_seen && stack.is_empty() && anchor_depth.is_none() && !wrapper && !result.is_empty(),
        "Incomplete button DrawingML"
    );
    Ok(result)
}

fn unique(tokens: &[Token], name: &str) -> Result<usize> {
    let positions: Vec<_> = tokens
        .iter()
        .enumerate()
        .filter_map(|(index, token)| {
            (token.kind != Kind::End && token.name == name).then_some(index)
        })
        .collect();
    ensure!(
        positions.len() == 1,
        "Missing or repeated button DrawingML property {name}"
    );
    Ok(positions[0])
}

fn normalize(mut tokens: Vec<Token>) -> Result<(Frame, Vec<Token>)> {
    let identity = unique(&tokens, &key(XDR, "cNvPr"))?;
    let id = tokens[identity]
        .attrs
        .get("id")
        .context("Button DrawingML ID missing")?
        .parse::<u32>()?;
    let name = tokens[identity]
        .attrs
        .get("name")
        .context("Button DrawingML name missing")?
        .clone();
    ensure!(
        id > 0 && !name.is_empty() && name.len() <= 256,
        "Invalid DrawingML button identity"
    );
    exact_attributes(
        &Node {
            attrs: tokens[identity].attrs.clone(),
            text: String::new(),
        },
        &[("id", &id.to_string()), ("name", &name), ("hidden", "1")],
    )?;
    tokens[identity].attrs.insert("id".into(), "ID".into());
    tokens[identity].attrs.insert("name".into(), "NAME".into());

    let compatibility = unique(&tokens, &key(A14, "compatExt"))?;
    exact_attributes(
        &Node {
            attrs: tokens[compatibility].attrs.clone(),
            text: String::new(),
        },
        &[("spid", &format!("_x0000_s{id}"))],
    )?;
    tokens[compatibility]
        .attrs
        .insert("spid".into(), "SHAPE-ID".into());
    let creation = unique(&tokens, &key(A16, "creationId"))?;
    let creation_id = tokens[creation]
        .attrs
        .get("id")
        .context("Button creation ID missing")?
        .clone();
    ensure!(
        tokens[creation].attrs.len() == 1 && uuid::Uuid::parse_str(&creation_id).is_ok(),
        "Invalid button creation ID"
    );
    tokens[creation]
        .attrs
        .insert("id".into(), "EDITOR-GUID".into());

    let caption_index = unique(&tokens, &key(A, "t"))?;
    let caption = super::super::decode_attr(tokens[caption_index].text.as_bytes())?;
    ensure!(
        !caption.is_empty() && caption.len() <= 256,
        "Unknown DrawingML button caption length"
    );
    tokens[caption_index].text = "CAPTION".into();
    ensure!(
        tokens[0].name == key(XDR, "twoCellAnchor") && tokens[0].kind == Kind::Start,
        "Unknown button anchor kind"
    );
    ensure!(
        tokens[0].attrs.is_empty()
            || tokens[0].attrs == BTreeMap::from([("editAs".into(), "oneCell".into())]),
        "Unknown button anchor edit mode"
    );
    tokens[0].attrs.clear();
    let mut from = [None; 4];
    let mut to = [None; 4];
    let mut endpoint = None;
    for (index, token) in tokens.iter_mut().enumerate() {
        if token.name == key(XDR, "from") && token.kind == Kind::Start {
            endpoint = Some(Endpoint::From);
        }
        if token.name == key(XDR, "to") && token.kind == Kind::Start {
            endpoint = Some(Endpoint::To);
        }
        let coordinate = ["col", "colOff", "row", "rowOff"]
            .iter()
            .position(|local| token.name == key(XDR, local));
        if let Some(coordinate) = coordinate.filter(|_| token.kind != Kind::End) {
            ensure!(
                token.kind == Kind::Start && token.attrs.is_empty(),
                "Unknown DrawingML anchor coordinate"
            );
            let value = token.text.trim().parse::<u32>()?;
            let maximum = match coordinate {
                0 => 16_383,
                2 => 1_048_575,
                _ => 1_000_000_000,
            };
            ensure!(value <= maximum, "DrawingML button anchor exceeds bounds");
            let target = match endpoint {
                Some(Endpoint::From) => &mut from,
                Some(Endpoint::To) => &mut to,
                None => anyhow::bail!("DrawingML coordinate outside endpoint"),
            };
            ensure!(
                target[coordinate].replace(value).is_none(),
                "Duplicate DrawingML anchor coordinate"
            );
            token.text = "0".into();
        } else if index != caption_index {
            ensure!(
                token.text.trim().is_empty(),
                "Unexpected DrawingML button text"
            );
            token.text.clear();
        }
        if token.kind == Kind::End
            && (token.name == key(XDR, "from") || token.name == key(XDR, "to"))
        {
            endpoint = None;
        }
    }
    let from = from
        .map(|value| value.context("DrawingML from coordinate missing"))
        .into_iter()
        .collect::<Result<Vec<_>>>()?;
    let to = to
        .map(|value| value.context("DrawingML to coordinate missing"))
        .into_iter()
        .collect::<Result<Vec<_>>>()?;
    let from: [u32; 4] = from.try_into().unwrap();
    let to: [u32; 4] = to.try_into().unwrap();
    ensure!(
        (from[0], from[1]) <= (to[0], to[1]) && (from[2], from[3]) <= (to[2], to[3]),
        "Reversed DrawingML button anchor"
    );
    Ok((
        Frame {
            shape_id: id,
            name,
            caption,
            creation_id,
            from,
            to,
        },
        tokens,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn complete_template_keeps_names_captions_and_source_anchors() -> Result<()> {
        let frames = read(TEMPLATE)?;
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].shape_id, 7180);
        assert_eq!(frames[0].name, "Button 12");
        assert_eq!(frames[0].caption, "View Data");
        assert_eq!(frames[0].from, [4, 552450, 9, 66675]);
        assert_eq!(frames[1].to, [4, 3228975, 15, 66675]);
        let changed = std::str::from_utf8(TEMPLATE)?.replace("View Data", "WRONG LABEL");
        assert_eq!(read(changed.as_bytes())?[0].caption, "WRONG LABEL");
        Ok(())
    }

    #[test]
    fn unknown_ink_actions_objects_and_ambiguous_alternatives_fail() {
        let original = std::str::from_utf8(TEMPLATE).unwrap();
        for changed in [
            original.replace("hidden=\"1\"", "hidden=\"0\""),
            original.replace("macro=\"\"", "macro=\"[0]!Run\""),
            original.replace("val=\"000000\"", "val=\"FF0000\""),
            original.replace("<a:noFill/>", "<a:noFill/><a:effectLst/>"),
            original.replace("<mc:Fallback/>", "<mc:Fallback><xdr:sp/></mc:Fallback>"),
            original.replace("_x0000_s7180", "_x0000_s9999"),
            original.replace("name=\"Button 13\"", "name=\"Button 12\""),
            original.replace(A16, "urn:foreign"),
            original.replace("</xdr:wsDr>", "<xdr:graphicFrame/></xdr:wsDr>"),
        ] {
            assert_ne!(changed, original, "Counterexample must change the source");
            assert!(read(changed.as_bytes()).is_err());
        }
    }
}

#[cfg(test)]
mod external_arial_tests {
    use super::*;
    const ACTUAL: &[u8] = include_bytes!("../fixtures/power-east-button-drawing-1.xml");

    #[test]
    fn actual_arial_compatibility_template_keeps_both_identities_and_anchors() -> Result<()> {
        let frames = read_external_arial(ACTUAL)?;
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].shape_id, 1027);
        assert_eq!(frames[0].caption, "Publish Power East P&L");
        assert_eq!(frames[0].from, [21, 428625, 2, 28575]);
        assert_eq!(frames[1].shape_id, 1028);
        assert_eq!(frames[1].caption, "East link Macro");
        assert_eq!(frames[1].to, [18, 38100, 2, 161925]);
        assert!(read(ACTUAL).is_err());
        assert!(read_external_arial(TEMPLATE).is_err());
        Ok(())
    }

    #[test]
    fn unfamiliar_arial_ink_actions_and_proxy_shapes_are_rejected() {
        let actual = std::str::from_utf8(ACTUAL).unwrap();
        for changed in [
            actual.replace("hidden=\"1\"", "hidden=\"0\""),
            actual.replace("macro=\"\"", "macro=\"[2]!Button23_Click\""),
            actual.replace("typeface=\"Arial\"", "typeface=\"Calibri\""),
            actual.replace("sz=\"1000\"", "sz=\"1100\""),
            actual.replace("lang=\"en-DE\"", "lang=\"en-US\""),
            actual.replace("cx=\"0\"", "cx=\"1\""),
            actual.replace("val=\"000000\"", "val=\"FF0000\""),
            actual.replace("_x0000_s1027", "_x0000_s9999"),
            actual.replace("<a:noFill/>", "<a:noFill/><a:effectLst/>"),
            actual.replace("<mc:Fallback/>", "<mc:Fallback><xdr:sp/></mc:Fallback>"),
            actual.replace("name=\"Button 4\"", "name=\"Button 3\""),
            actual.replace("</xdr:wsDr>", "<xdr:graphicFrame/></xdr:wsDr>"),
        ] {
            assert_ne!(changed, actual);
            assert!(read_external_arial(changed.as_bytes()).is_err());
        }
    }
}

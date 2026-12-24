//! Closed legacy-button metadata; native correspondence and package closure are separate.
//!
//! The standard local Calibri and external-label Arial templates are separate families.
//! It never executes its macro reference and never grants capture coverage by itself.
use super::{attributes, namespaces::Namespaces, vml_geometry};
use crate::regression::{
    streaming_xml::{self, Event},
    targeted_comparison::capture_layout::Geometry,
    xml_views::Kind,
};
use anyhow::{ensure, Context, Result};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

mod drawing;
pub(super) use drawing::read_external_arial as read_external_arial_drawing;
pub(super) use drawing::read_selection as read_selection_drawing;
pub(super) use drawing::selection::Anchor as SelectionDrawingAnchor;
mod package;
mod mixed_notes;
pub(in crate::regression::targeted_comparison) use mixed_notes::{
    read as read_external_button_note_package, Package as ExternalButtonNotePackage,
};
pub(in crate::regression::targeted_comparison) use package::{
    read as read_package, Frame as PackageFrame,
};
mod worksheet;
pub(super) use worksheet::read_selection_controls;

const MAX_BYTES: usize = 1024 * 1024;
const MAX_BUTTONS: usize = 32;

#[derive(Debug, Serialize)]
pub(in crate::regression::targeted_comparison) struct Frame {
    pub shape_id: u32,
    pub geometry: Geometry,
    pub caption: String,
    pub macro_reference: String,
    pub anchor: [u32; 8],
    pub anchor_last_row: u32,
    pub anchor_last_column: u32,
}

#[derive(Default)]
struct Node {
    attrs: BTreeMap<String, String>,
    text: String,
}

type Nodes = BTreeMap<String, Node>;

#[derive(Clone, Copy)]
enum Template<'a> {
    LocalCalibri,
    ExternalArial(&'a super::empty_external_cache_graph::Graph),
}

pub(super) fn read_vml(bytes: &[u8]) -> Result<Vec<Frame>> {
    read_template(bytes, Template::LocalCalibri)
}

/// Observe inert labels only after the external cache graph has been closed.
/// This does not authorize macro execution, package admission or capture bounds.
pub(super) fn read_external_arial_vml(
    bytes: &[u8],
    graph: &super::empty_external_cache_graph::Graph,
) -> Result<Vec<Frame>> {
    read_template(bytes, Template::ExternalArial(graph))
}

fn read_template(bytes: &[u8], template: Template<'_>) -> Result<Vec<Frame>> {
    ensure!(bytes.len() <= MAX_BYTES, "Button VML exceeds byte budget");
    super::super::shared_string_append::require_known_processing_instructions(bytes)?;
    let mut namespaces = Namespaces::default();
    let mut path = Vec::<String>::new();
    let mut header = Nodes::new();
    let mut button = Nodes::new();
    let mut frames = Vec::new();
    let mut inside_button = false;
    streaming_xml::scan(bytes, |event| {
        match event {
            Event::Tag(tag) => {
                namespaces.observe(tag)?;
                if tag.kind == Kind::End {
                    ensure!(
                        path.last().is_some_and(|name| name.as_bytes() == tag.name),
                        "Unbalanced button metadata"
                    );
                    if path.len() == 2 && path[1] == "v:shape" {
                        frames.push(qualify_button(std::mem::take(&mut button), template)?);
                        inside_button = false;
                    }
                    path.pop();
                    return Ok(());
                }
                ensure!(tag.depth == path.len(), "Unexpected button metadata depth");
                let name = std::str::from_utf8(tag.name)?.to_owned();
                require_namespace(&name, &namespaces)?;
                path.push(name);
                if path.len() == 2 && path[1] == "v:shape" {
                    ensure!(
                        !inside_button && frames.len() < MAX_BUTTONS,
                        "Nested or excessive legacy buttons"
                    );
                    ensure!(tag.kind == Kind::Start, "Empty button shape");
                    inside_button = true;
                }
                let key = if inside_button {
                    path[1..].join("/")
                } else {
                    path.join("/")
                };
                let attrs: BTreeMap<_, _> = attributes(tag.attrs)?
                    .into_iter()
                    .filter(|(key, _)| key != "xmlns" && !key.starts_with("xmlns:"))
                    .collect();
                for key in attrs.keys().filter(|key| key.contains(':')) {
                    require_namespace(key, &namespaces)?;
                }
                let nodes = if inside_button {
                    &mut button
                } else {
                    &mut header
                };
                ensure!(
                    nodes.len() < 32
                        && nodes
                            .insert(
                                key,
                                Node {
                                    attrs,
                                    text: String::new()
                                }
                            )
                            .is_none(),
                    "Repeated or excessive button metadata node"
                );
                if tag.kind == Kind::Empty {
                    path.pop();
                }
            }
            Event::Text(bytes) => {
                let nodes = if inside_button {
                    &mut button
                } else {
                    &mut header
                };
                let key = if inside_button {
                    path[1..].join("/")
                } else {
                    path.join("/")
                };
                if let Some(node) = nodes.get_mut(&key) {
                    ensure!(
                        node.text.len() + bytes.len() <= 2048,
                        "Button text exceeds budget"
                    );
                    node.text.push_str(std::str::from_utf8(bytes)?);
                } else {
                    ensure!(
                        bytes.iter().all(u8::is_ascii_whitespace),
                        "Text outside button document"
                    );
                }
            }
            Event::Cdata(_) => anyhow::bail!("Unsupported button CDATA"),
        }
        Ok(())
    })?;
    ensure!(
        path.is_empty() && !inside_button && !frames.is_empty(),
        "Incomplete button VML"
    );
    qualify_header(&header)?;
    let mut identities = BTreeSet::new();
    ensure!(
        frames.iter().all(|frame| identities.insert(frame.shape_id)),
        "Duplicate button shape ID"
    );
    Ok(frames)
}

fn require_namespace(name: &str, scope: &Namespaces) -> Result<()> {
    let expected = match name.split_once(':') {
        Some(("v", _)) => "urn:schemas-microsoft-com:vml",
        Some(("o", _)) => "urn:schemas-microsoft-com:office:office",
        Some(("x", _)) => "urn:schemas-microsoft-com:office:excel",
        None => "",
        _ => anyhow::bail!("Unknown button metadata prefix"),
    };
    ensure!(
        scope.element(name.as_bytes())?.as_deref() == Some(expected),
        "Foreign button namespace"
    );
    Ok(())
}

fn node<'a>(nodes: &'a Nodes, name: &str) -> Result<&'a Node> {
    nodes
        .get(name)
        .with_context(|| format!("Missing button metadata {name}"))
}

fn exact_attributes(node: &Node, expected: &[(&str, &str)]) -> Result<()> {
    ensure!(
        node.attrs.len() == expected.len()
            && expected
                .iter()
                .all(|(key, value)| node.attrs.get(*key).map(String::as_str) == Some(*value)),
        "Unknown button metadata attribute or value"
    );
    Ok(())
}

fn qualify_header(nodes: &Nodes) -> Result<()> {
    let expected = [
        ("xml", vec![]),
        ("xml/o:shapelayout", vec![("v:ext", "edit")]),
        (
            "xml/v:shapetype",
            vec![
                ("id", "_x0000_t201"),
                ("coordsize", "21600,21600"),
                ("o:spt", "201"),
                ("path", "m,l,21600r21600,l21600,xe"),
            ],
        ),
        ("xml/v:shapetype/v:stroke", vec![("joinstyle", "miter")]),
        (
            "xml/v:shapetype/v:path",
            vec![
                ("shadowok", "f"),
                ("o:extrusionok", "f"),
                ("strokeok", "f"),
                ("fillok", "f"),
                ("o:connecttype", "rect"),
            ],
        ),
        (
            "xml/v:shapetype/o:lock",
            vec![("v:ext", "edit"), ("shapetype", "t")],
        ),
    ];
    ensure!(
        nodes.len() == expected.len() + 1,
        "Additional or missing button VML header"
    );
    for (name, attrs) in expected {
        exact_attributes(node(nodes, name)?, &attrs)?;
    }
    let idmap = node(nodes, "xml/o:shapelayout/o:idmap")?;
    ensure!(
        idmap.attrs.len() == 2 && idmap.attrs.get("v:ext").map(String::as_str) == Some("edit"),
        "Unknown button ID map"
    );
    idmap
        .attrs
        .get("data")
        .context("Button ID map missing")?
        .parse::<u32>()?;
    ensure!(
        nodes.values().all(|node| node.text.trim().is_empty()),
        "Unexpected button header text"
    );
    Ok(())
}

fn qualify_button(nodes: Nodes, template: Template<'_>) -> Result<Frame> {
    let (textbox_attributes, font_attributes) = match template {
        Template::LocalCalibri => (
            vec![("style", "mso-direction-alt:auto"), ("o:singleclick", "f")],
            vec![("face", "Calibri"), ("size", "220"), ("color", "#000000")],
        ),
        Template::ExternalArial(_) => (
            vec![("o:singleclick", "f")],
            vec![("face", "Arial"), ("size", "200"), ("color", "#000000")],
        ),
    };
    let expected = [
        (
            "v:shape/v:fill",
            vec![("color2", "buttonFace [67]"), ("o:detectmouseclick", "t")],
        ),
        ("v:shape/o:lock", vec![("v:ext", "edit"), ("rotation", "t")]),
        ("v:shape/v:textbox", textbox_attributes),
        (
            "v:shape/v:textbox/div",
            vec![("style", "text-align:center")],
        ),
        ("v:shape/v:textbox/div/font", font_attributes),
        ("v:shape/x:ClientData", vec![("ObjectType", "Button")]),
        ("v:shape/x:ClientData/x:SizeWithCells", vec![]),
        ("v:shape/x:ClientData/x:Anchor", vec![]),
        ("v:shape/x:ClientData/x:PrintObject", vec![]),
        ("v:shape/x:ClientData/x:AutoFill", vec![]),
        ("v:shape/x:ClientData/x:FmlaMacro", vec![]),
        ("v:shape/x:ClientData/x:TextHAlign", vec![]),
        ("v:shape/x:ClientData/x:TextVAlign", vec![]),
    ];
    ensure!(
        nodes.len() == expected.len() + 1,
        "Unknown or missing button child"
    );
    for (name, attrs) in expected {
        exact_attributes(node(&nodes, name)?, &attrs)?;
    }
    let shape = node(&nodes, "v:shape")?;
    ensure!(shape.attrs.len() == 7, "Unknown button shape attribute");
    for (key, value) in [
        ("type", "#_x0000_t201"),
        ("o:button", "t"),
        ("fillcolor", "buttonFace [67]"),
        ("strokecolor", "windowText [64]"),
        ("o:insetmode", "auto"),
    ] {
        ensure!(
            shape.attrs.get(key).map(String::as_str) == Some(value),
            "Unsupported button shape template"
        );
    }
    let shape_id = shape
        .attrs
        .get("id")
        .and_then(|id| id.strip_prefix("_x0000_s"))
        .context("Invalid button shape identity")?
        .parse::<u32>()?;
    ensure!(shape_id > 0, "Zero button shape identity");
    let geometry = match vml_geometry::observe(shape.attrs.get("style").map(String::as_str)) {
        vml_geometry::Observation::ParsedPoints { geometry } => geometry,
        _ => anyhow::bail!("Unsupported button point geometry"),
    };
    ensure!(
        !geometry.empty()
            && geometry.left + geometry.width <= 1e9
            && geometry.top + geometry.height <= 1e9,
        "Invalid button extent"
    );
    let text = |leaf: &str| -> Result<String> {
        let value = &node(&nodes, &format!("v:shape/x:ClientData/{leaf}"))?.text;
        super::decode_attr(value.trim().as_bytes())
    };
    let coordinates: Vec<u32> = text("x:Anchor")?
        .split(',')
        .map(|value| value.trim().parse().map_err(anyhow::Error::from))
        .collect::<Result<_>>()?;
    ensure!(
        coordinates.len() == 8
            && coordinates[0] <= coordinates[4]
            && coordinates[2] <= coordinates[6]
            && coordinates[4] < 16_384
            && coordinates[6] < 1_048_576
            && coordinates.iter().all(|value| *value <= 1_048_576),
        "Invalid button cell anchor"
    );
    for (leaf, expected) in [
        ("x:PrintObject", "False"),
        ("x:AutoFill", "False"),
        ("x:TextHAlign", "Center"),
        ("x:TextVAlign", "Center"),
    ] {
        ensure!(text(leaf)? == expected, "Unsupported button behavior flag");
    }
    let macro_reference = text("x:FmlaMacro")?;
    require_macro_label(&macro_reference, template)?;
    let caption = super::decode_attr(node(&nodes, "v:shape/v:textbox/div/font")?.text.as_bytes())?;
    ensure!(
        !caption.is_empty() && caption.len() <= 256,
        "Unsupported button caption length"
    );
    for (name, value) in &nodes {
        let may_have_text = name == "v:shape/v:textbox/div/font"
            || matches!(
                name.strip_prefix("v:shape/x:ClientData/"),
                Some(
                    "x:Anchor"
                        | "x:PrintObject"
                        | "x:AutoFill"
                        | "x:FmlaMacro"
                        | "x:TextHAlign"
                        | "x:TextVAlign"
                )
            );
        ensure!(
            may_have_text || value.text.trim().is_empty(),
            "Unexpected button metadata text"
        );
    }
    let anchor: [u32; 8] = coordinates
        .try_into()
        .map_err(|_| anyhow::anyhow!("Button anchor length changed"))?;
    Ok(Frame {
        shape_id,
        geometry,
        caption,
        macro_reference,
        anchor_last_row: anchor[6] + 1,
        anchor_last_column: anchor[4] + 1,
        anchor,
    })
}

fn require_macro_label(reference: &str, template: Template<'_>) -> Result<()> {
    let (index, label) = reference
        .strip_prefix('[')
        .and_then(|value| value.split_once("]!"))
        .context("Unknown button macro reference")?;
    ensure!(
        !label.is_empty()
            && label.len() <= 128
            && label
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_'),
        "Unknown button macro label"
    );
    match template {
        Template::LocalCalibri => ensure!(index == "0", "External button macro reference"),
        Template::ExternalArial(graph) => {
            let parsed: u32 = index.parse()?;
            ensure!(
                parsed > 0 && parsed.to_string() == index,
                "Noncanonical external button index"
            );
            let mut matching = graph
                .books
                .iter()
                .filter(|book| book.external_index == parsed);
            let book = matching
                .next()
                .context("External button index missing from graph")?;
            ensure!(
                matching.next().is_none() && book.cache.defined_names.contains(label),
                "External button label absent or graph index ambiguous"
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const ACTUAL: &str = include_str!("fixtures/acropora-form-buttons.vml");

    #[test]
    fn actual_button_template_preserves_both_rectangles_and_captions() -> Result<()> {
        let frames = read_vml(ACTUAL.as_bytes())?;
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].shape_id, 7180);
        assert_eq!(frames[0].caption, "View Data");
        assert_eq!(
            frames[0].geometry,
            Geometry {
                left: 243.0,
                top: 140.25,
                width: 207.75,
                height: 20.25
            }
        );
        assert_eq!(frames[1].caption, "Generate All Data Tabs");
        assert_eq!(
            (frames[1].anchor_last_row, frames[1].anchor_last_column),
            (16, 5)
        );
        let changed = read_vml(ACTUAL.replace("View Data", "WRONG LABEL").as_bytes())?;
        assert_ne!(changed[0].caption, frames[0].caption);
        assert_eq!(changed[0].geometry, frames[0].geometry);
        Ok(())
    }

    #[test]
    fn unknown_objects_effects_namespaces_and_actions_remain_errors() {
        for changed in [
            ACTUAL.replace("ObjectType=\"Button\"", "ObjectType=\"Checkbox\""),
            ACTUAL.replace("urn:schemas-microsoft-com:vml", "urn:foreign"),
            ACTUAL.replace("o:button=\"t\"", "xmlns:o=\"urn:foreign\" o:button=\"t\""),
            ACTUAL.replace("o:button=\"t\"", "o:button=\"t\" unknown=\"1\""),
            ACTUAL.replace("<x:SizeWithCells/>", "<x:SizeWithCells/><x:Visible/>"),
            ACTUAL.replace("width:207.75pt", "width:207.75pt;rotation:20"),
            ACTUAL.replace("width:207.75pt", "width:0pt"),
            ACTUAL.replace("[0]!AutoFilter_Install", "[other.xlsx]!AutoFilter_Install"),
            ACTUAL.replace("_x0000_s7181", "_x0000_s7180"),
            ACTUAL.replace(
                "<x:AutoFill>False</x:AutoFill>",
                "<x:AutoFill>True</x:AutoFill>",
            ),
            ACTUAL.replace("<v:fill", "<v:shadow/><v:fill"),
        ] {
            assert_ne!(changed, ACTUAL, "Counterexample must change the source");
            assert!(read_vml(changed.as_bytes()).is_err());
        }
    }
}

#[cfg(test)]
mod external_arial_tests;

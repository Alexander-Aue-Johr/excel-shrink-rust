//! Closed metadata for clipped rectangles/arrows and static raster-picture frames.
//!
//! This parser does not grant capture coverage. Its caller must independently
//! close image/theme relationships, match every native object, and contain the
//! padded source/native geometry in a measured reference area.
use super::{attributes, namespaces::Namespaces};
use crate::regression::{
    targeted_comparison::capture_layout::Geometry,
    xml_views::{Kind, Reader},
};
use anyhow::{ensure, Context, Result};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const XDR: &str = "http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing";
const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const A14: &str = "http://schemas.microsoft.com/office/drawing/2010/main";
const A16: &str = "http://schemas.microsoft.com/office/drawing/2014/main";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";
const EMUS_PER_POINT: f64 = 12_700.0;
const MAX_DRAWING_BYTES: usize = 1024 * 1024;
const MAX_NODES: usize = 10_000;
const MAX_OBJECTS: usize = 32;
const MAX_STROKE_EMUS: u64 = 76_200;

#[path = "mixed_static_themed_frames.rs"]
mod themed;

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub(in crate::regression::targeted_comparison) enum FrameKind {
    Picture,
    ClippedRectangle,
    ClippedUpArrow,
    Connector,
}

#[derive(Debug, Serialize)]
pub(in crate::regression::targeted_comparison) struct Frame {
    pub name: String,
    pub shape_id: u32,
    pub kind: FrameKind,
    pub geometry: Geometry,
    pub padding_points: f64,
    pub image_relationship: Option<String>,
    pub anchor_last_row: u32,
    pub anchor_last_column: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    themed: Option<themed::Details>,
}

impl Frame {
    pub fn matches_native_identity(&self, name: &str, shape_id: Option<&str>) -> bool {
        match &self.themed {
            Some(details) => shape_id.is_some_and(|id| id.eq_ignore_ascii_case(&details.creation_id)),
            None => name == self.name,
        }
    }

    pub fn native_rotation_degrees(&self) -> f64 {
        self.themed.as_ref().map_or(0.0, |details| f64::from(details.transform.rotation_degrees))
    }

    /// Apply the saved connector preset to this native pre-rotation frame.
    /// The caller still owes stroke/marker padding and measured containment.
    pub fn native_path_bounds(&self, native: Geometry) -> Result<Geometry> {
        let Some(details) = &self.themed else {
            return native.validate();
        };
        let Some(connector) = details.connector else {
            return native.validate();
        };
        super::drawing_connector_bounds::centerline_bounds(
            super::drawing_connector_bounds::Transform {
                left: native.left, top: native.top, width: native.width, height: native.height,
                ..details.transform
            },
            connector,
        )
    }
}

#[derive(Debug)]
struct Node {
    attrs: BTreeMap<String, String>,
    text: String,
}

type Nodes = BTreeMap<String, Vec<Node>>;

struct Anchor {
    one_cell: bool,
    nodes: Nodes,
}

pub(super) fn read(bytes: &[u8]) -> Result<Vec<Frame>> {
    super::super::shared_string_append::require_known_processing_instructions(bytes)?;
    ensure!(
        bytes.len() <= MAX_DRAWING_BYTES,
        "Mixed drawing exceeds byte budget"
    );
    let anchors = read_anchors(bytes, false)?;
    let mut frames = Vec::new();
    let mut names = BTreeSet::new();
    let mut ids = BTreeSet::new();
    for anchor in anchors {
        let frame = qualify_frame(anchor)?;
        ensure!(
            names.insert(frame.name.clone()) && ids.insert(frame.shape_id),
            "Ambiguous mixed object identity"
        );
        frames.push(frame);
    }
    ensure!(!frames.is_empty(), "No closed mixed objects");
    Ok(frames)
}

pub(super) fn read_with_theme(
    bytes: &[u8],
    theme: &super::drawing_style_bounds::ThemeBounds,
) -> Result<Vec<Frame>> {
    themed::read(bytes, theme)
}

fn read_anchors(bytes: &[u8], themed: bool) -> Result<Vec<Anchor>> {
    let mut reader = Reader::<64>::new(bytes)?;
    let mut namespaces = Namespaces::default();
    let mut path = Vec::new();
    let mut anchors = Vec::new();
    let mut nodes = Nodes::new();
    let mut one_cell = false;
    let mut root_seen = false;
    let mut count = 0;
    while let Some(tag) = reader.next()? {
        namespaces.observe(tag)?;
        if tag.kind == Kind::End {
            if tag.depth == 1 {
                ensure!(
                    anchors.len() < MAX_OBJECTS,
                    "Mixed object count exceeds budget"
                );
                anchors.push(Anchor {
                    one_cell,
                    nodes: std::mem::take(&mut nodes),
                });
            }
            path.pop();
            continue;
        }
        count += 1;
        ensure!(count <= MAX_NODES, "Mixed drawing node budget exceeded");
        let local = std::str::from_utf8(tag.local())?;
        let mut attrs = attributes(tag.attrs)?;
        attrs.retain(|name, _| name != "xmlns" && !name.starts_with("xmlns:"));
        if tag.depth == 0 {
            ensure!(
                !root_seen
                    && local == "wsDr"
                    && attrs.is_empty()
                    && tag.kind == Kind::Start
                    && namespaces.element(tag.name)?.as_deref() == Some(XDR),
                "Expected one mixed drawing root"
            );
            root_seen = true;
        } else if tag.depth == 1 {
            ensure!(
                root_seen
                    && matches!(local, "oneCellAnchor" | "twoCellAnchor")
                    && tag.kind == Kind::Start
                    && (attrs.is_empty()
                        || (local == "twoCellAnchor"
                            && attrs == BTreeMap::from([("editAs".into(), "oneCell".into())])))
                    && namespaces.element(tag.name)?.as_deref() == Some(XDR),
                "Unsupported mixed anchor"
            );
            // editAs changes later editing behavior, not the stored from/to
            // representation. Native correspondence still qualifies each state.
            one_cell = local == "oneCellAnchor";
        } else {
            let mut key = path.iter().skip(2).cloned().collect::<Vec<_>>().join("/");
            if !key.is_empty() {
                key.push('/');
            }
            key.push_str(local);
            validate_namespace(&key, tag.name, &namespaces)?;
            normalize_palette_hint(&key, &mut attrs, &namespaces)?;
            if themed {
                self::themed::validate_attributes(&key, &attrs)?;
            } else {
                validate_attributes(&key, &attrs, &namespaces)?;
            }
            let text = if tag.kind == Kind::Start {
                let rest = &bytes[tag.end..];
                let end = rest
                    .iter()
                    .position(|byte| *byte == b'<')
                    .context("Unterminated mixed drawing text")?;
                std::str::from_utf8(&rest[..end])?.to_owned()
            } else {
                String::new()
            };
            let textual =
                key.ends_with("/t") || matches!(local, "row" | "col" | "rowOff" | "colOff");
            ensure!(
                textual || text.trim().is_empty(),
                "Unexpected mixed drawing text"
            );
            nodes.entry(key).or_default().push(Node { attrs, text });
        }
        path.push(local.to_owned());
        if tag.kind == Kind::Empty {
            path.pop();
        }
    }
    ensure!(
        root_seen && path.is_empty() && nodes.is_empty(),
        "Incomplete mixed drawing"
    );
    Ok(anchors)
}

fn validate_namespace(path: &str, name: &[u8], namespaces: &Namespaces) -> Result<()> {
    let local = path.rsplit('/').next().unwrap();
    let expected = match local {
        "from" | "to" | "row" | "col" | "rowOff" | "colOff" | "clientData" | "pic" | "sp"
        | "nvPicPr" | "nvSpPr" | "cNvPr" | "cNvPicPr" | "cNvSpPr" | "spPr" | "blipFill"
        | "txBody" | "style" | "cxnSp" | "nvCxnSpPr" | "cNvCxnSpPr" => XDR,
        "ext" if path == "ext" => XDR,
        "creationId" => A16,
        "useLocalDpi" | "hiddenEffects" => A14,
        _ => A,
    };
    ensure!(
        namespaces.element(name)?.as_deref() == Some(expected),
        "Unsupported mixed drawing namespace at {path}"
    );
    Ok(())
}

fn normalize_palette_hint(
    path: &str,
    attrs: &mut BTreeMap<String, String>,
    ns: &Namespaces,
) -> Result<()> {
    if attrs.contains_key("a14:legacySpreadsheetColorIndex") {
        ensure!(
            path.ends_with("/srgbClr")
                && ns.element(b"a14:legacySpreadsheetColorIndex")?.as_deref() == Some(A14)
                && ns.element(b"mc:Ignorable")?.as_deref() == Some(MC)
                && attrs.get("mc:Ignorable").map(String::as_str) == Some("a14")
                && attrs["a14:legacySpreadsheetColorIndex"]
                    .parse::<u8>()
                    .is_ok_and(|v| v <= 65),
            "Unsupported mixed palette metadata"
        );
        attrs.remove("a14:legacySpreadsheetColorIndex");
        attrs.remove("mc:Ignorable");
    }
    Ok(())
}

fn allowed_attributes(path: &str) -> Result<&'static [&'static str]> {
    ensure!(
        !(path.starts_with("pic/nvSpPr")
            || path.starts_with("sp/nvPicPr")
            || path.starts_with("sp/blipFill")
            || path.starts_with("pic/txBody")
            || path.starts_with("pic/style")
            || path.starts_with("pic/spPr/extLst")),
        "Mixed node belongs to a different object kind"
    );
    let common = path
        .strip_prefix("pic/")
        .or_else(|| path.strip_prefix("sp/"));
    if let Some(path) = common {
        let allowed: &[&str] = match path {
            "nvPicPr" | "nvSpPr" | "nvPicPr/cNvPicPr" | "nvSpPr/cNvSpPr" => &["txBox"],
            "nvPicPr/cNvPr" | "nvSpPr/cNvPr" => &["id", "name"],
            "nvPicPr/cNvPr/extLst" | "nvSpPr/cNvPr/extLst" => &[],
            "nvPicPr/cNvPr/extLst/ext" | "nvSpPr/cNvPr/extLst/ext" => &["uri"],
            "nvPicPr/cNvPr/extLst/ext/creationId" | "nvSpPr/cNvPr/extLst/ext/creationId" => &["id"],
            "nvPicPr/cNvPicPr/picLocks" => &["noChangeAspect"],
            "spPr" => &["bwMode"],
            "spPr/xfrm" | "spPr/prstGeom/avLst" | "spPr/noFill" | "spPr/solidFill" => &[],
            "spPr/xfrm/off" => &["x", "y"],
            "spPr/xfrm/ext" => &["cx", "cy"],
            "spPr/prstGeom" => &["prst"],
            _ => return shape_or_picture_attributes(path),
        };
        return Ok(allowed);
    }
    Ok(match path {
        "pic" => &[],
        "sp" => &["macro", "textlink"],
        "from" | "to" | "from/row" | "from/col" | "from/rowOff" | "from/colOff" | "to/row"
        | "to/col" | "to/rowOff" | "to/colOff" | "clientData" => &[],
        "ext" => &["cx", "cy"],
        _ => anyhow::bail!("Unsupported mixed drawing node {path}"),
    })
}

fn shape_or_picture_attributes(path: &str) -> Result<&'static [&'static str]> {
    Ok(match path {
        "blipFill" | "blipFill/blip/extLst" | "blipFill/stretch" | "blipFill/stretch/fillRect" => {
            &[]
        }
        "blipFill/blip" => &["r:embed"],
        "blipFill/blip/extLst/ext" => &["uri"],
        "blipFill/blip/extLst/ext/useLocalDpi" => &["val"],
        "spPr/solidFill/srgbClr"
        | "spPr/solidFill/schemeClr"
        | "spPr/ln/solidFill/srgbClr"
        | "spPr/ln/solidFill/schemeClr" => &["val"],
        "spPr/ln" => &["w", "cap", "cmpd", "algn"],
        "spPr/ln/solidFill" | "spPr/ln/noFill" | "spPr/ln/round" => &[],
        "spPr/ln/prstDash" => &["val"],
        "spPr/ln/headEnd" | "spPr/ln/tailEnd" => &["type", "w", "len"],
        "spPr/effectLst" | "spPr/extLst" => &[],
        "spPr/extLst/ext" => &["uri"],
        "spPr/extLst/ext/hiddenEffects" | "spPr/extLst/ext/hiddenEffects/effectLst" => &[],
        "spPr/extLst/ext/hiddenEffects/effectLst/outerShdw" => {
            &["dist", "dir", "algn", "rotWithShape"]
        }
        "spPr/extLst/ext/hiddenEffects/effectLst/outerShdw/srgbClr" => &["val"],
        "style" | "txBody" | "txBody/lstStyle" | "txBody/p" | "txBody/p/r" | "txBody/p/r/t" => &[],
        "style/lnRef" | "style/fillRef" | "style/effectRef" | "style/fontRef" => &["idx"],
        "style/lnRef/scrgbClr" | "style/fillRef/scrgbClr" | "style/effectRef/scrgbClr" => {
            &["r", "g", "b"]
        }
        "style/fontRef/schemeClr" => &["val"],
        "txBody/bodyPr" => &[
            "vertOverflow",
            "horzOverflow",
            "wrap",
            "rtlCol",
            "anchor",
            "upright",
            "lIns",
            "tIns",
            "rIns",
            "bIns",
        ],
        "txBody/p/pPr" => &["algn"],
        "txBody/p/r/rPr" | "txBody/p/endParaRPr" => &["lang", "sz", "baseline"],
        "txBody/p/r/rPr/latin"
        | "txBody/p/r/rPr/cs"
        | "txBody/p/endParaRPr/latin"
        | "txBody/p/endParaRPr/cs" => &["typeface", "charset", "pitchFamily", "panose"],
        _ => anyhow::bail!("Unsupported mixed object child {path}"),
    })
}

fn validate_attributes(
    path: &str,
    attrs: &BTreeMap<String, String>,
    ns: &Namespaces,
) -> Result<()> {
    let allowed = allowed_attributes(path)?;
    ensure!(
        attrs.keys().all(|key| allowed.contains(&key.as_str())),
        "Unknown mixed object attribute at {path}"
    );
    for key in ["macro", "textlink"] {
        ensure!(
            attrs.get(key).is_none_or(String::is_empty),
            "Actionable or linked mixed object"
        );
    }
    if attrs.contains_key("r:embed") {
        ensure!(
            ns.element(b"r:embed")?.as_deref() == Some(REL),
            "Foreign mixed image relationship"
        );
    }
    if path.ends_with("/ext") && path.contains("extLst") {
        let expected = if path.ends_with("blip/extLst/ext") {
            "{28A0092B-C50C-407E-A947-70E740481C1C}"
        } else if path.ends_with("spPr/extLst/ext") {
            "{AF507438-7753-43E0-B8FC-AC1667EBCBE1}"
        } else {
            "{FF2B5EF4-FFF2-40B4-BE49-F238E27FC236}"
        };
        ensure!(
            attrs.get("uri").map(String::as_str) == Some(expected),
            "Unknown mixed extension owner"
        );
    }
    Ok(())
}

fn one<'a>(nodes: &'a Nodes, path: &str) -> Result<&'a Node> {
    let items = nodes
        .get(path)
        .with_context(|| format!("Missing mixed node {path}"))?;
    ensure!(items.len() == 1, "Ambiguous mixed node {path}");
    Ok(&items[0])
}

fn number(node: &Node, key: &str) -> Result<u64> {
    let text = node
        .attrs
        .get(key)
        .context("Missing mixed numeric attribute")?;
    ensure!(
        !text.is_empty() && text.bytes().all(|v| v.is_ascii_digit()),
        "Invalid mixed number"
    );
    Ok(text.parse()?)
}

fn marker(nodes: &Nodes, owner: &str, axis: &str, limit: u32) -> Result<u32> {
    let node = one(nodes, &format!("{owner}/{axis}"))?;
    let value = node.text.trim().parse::<u32>()?;
    ensure!(value < limit, "Out-of-range mixed marker");
    for offset in ["colOff", "rowOff"] {
        let value = one(nodes, &format!("{owner}/{offset}"))?
            .text
            .trim()
            .parse::<u64>()?;
        ensure!(value <= (1_u64 << 52), "Oversized mixed marker offset");
    }
    Ok(value + 1)
}

fn qualify_frame(anchor: Anchor) -> Result<Frame> {
    let nodes = anchor.nodes;
    for (path, instances) in &nodes {
        let repeatable_text = path == "sp/txBody/p" || path.starts_with("sp/txBody/p/");
        ensure!(
            repeatable_text || instances.len() == 1,
            "Duplicate mixed structure at {path}"
        );
    }
    let picture = nodes.contains_key("pic");
    ensure!(
        picture != nodes.contains_key("sp"),
        "Expected exactly one mixed anchor object"
    );
    let prefix = if picture { "pic" } else { "sp" };
    one(&nodes, prefix)?;
    one(&nodes, "clientData")?;
    let owner = if picture { "nvPicPr" } else { "nvSpPr" };
    let identity = one(&nodes, &format!("{prefix}/{owner}/cNvPr"))?;
    let name = identity
        .attrs
        .get("name")
        .context("Mixed object name missing")?
        .clone();
    ensure!(
        !name.is_empty() && name.len() <= 512,
        "Invalid mixed object name"
    );
    let shape_id = u32::try_from(number(identity, "id")?)?;
    ensure!(shape_id > 0, "Mixed shape ID must be positive");
    let transform = format!("{prefix}/spPr/xfrm");
    one(&nodes, &transform)?;
    let off = one(&nodes, &(transform.clone() + "/off"))?;
    let extent = one(&nodes, &(transform + "/ext"))?;
    let emus = [
        number(off, "x")?,
        number(off, "y")?,
        number(extent, "cx")?,
        number(extent, "cy")?,
    ];
    ensure!(
        emus.iter().all(|v| *v <= (1_u64 << 52)) && emus[2] > 0 && emus[3] > 0,
        "Invalid mixed object extent"
    );
    let geometry = quarter_turn_bounds(emus.map(|value| value as i64), 0)?;
    let from_row = marker(&nodes, "from", "row", 1_048_576)?;
    let from_column = marker(&nodes, "from", "col", 16_384)?;
    let (anchor_last_row, anchor_last_column) = if anchor.one_cell {
        ensure!(
            picture
                && !nodes
                    .keys()
                    .any(|key| key == "to" || key.starts_with("to/")),
            "Unsupported one-cell shape"
        );
        let size = one(&nodes, "ext")?;
        ensure!(
            number(size, "cx")? == emus[2] && number(size, "cy")? == emus[3],
            "Picture extents disagree"
        );
        (from_row, from_column)
    } else {
        let row = marker(&nodes, "to", "row", 1_048_576)?;
        let column = marker(&nodes, "to", "col", 16_384)?;
        ensure!(
            row >= from_row && column >= from_column && !nodes.contains_key("ext"),
            "Reversed mixed anchor"
        );
        (row, column)
    };
    let preset = one(&nodes, &format!("{prefix}/spPr/prstGeom"))?
        .attrs
        .get("prst")
        .context("Preset missing")?;
    let kind;
    let image_relationship;
    let mut padding_points = 2.0;
    if picture {
        ensure!(
            preset == "rect"
                && !nodes.keys().any(|key| key.starts_with("pic/spPr/ln")
                    || key.starts_with("pic/spPr/effect")
                    || key.starts_with("pic/style")
                    || key.starts_with("pic/txBody")),
            "Unsupported picture appearance"
        );
        image_relationship = Some(
            one(&nodes, "pic/blipFill/blip")?
                .attrs
                .get("r:embed")
                .context("Image ID missing")?
                .clone(),
        );
        ensure!(
            !image_relationship.as_ref().unwrap().is_empty(),
            "Empty image ID"
        );
        kind = FrameKind::Picture;
    } else {
        let body = one(&nodes, "sp/txBody/bodyPr")?;
        for (key, value) in [
            ("vertOverflow", "clip"),
            ("horzOverflow", "clip"),
            ("wrap", "square"),
        ] {
            ensure!(
                body.attrs.get(key).map(String::as_str) == Some(value),
                "Unclosed textbox clipping"
            );
        }
        let insets = ["lIns", "tIns", "rIns", "bIns"];
        let inset_count = insets
            .iter()
            .filter(|key| body.attrs.contains_key(**key))
            .count();
        ensure!(
            inset_count == 0 || inset_count == 4,
            "Partial textbox inset profile"
        );
        if inset_count == 4 {
            let left = number(body, "lIns")?;
            let right = number(body, "rIns")?;
            let top = number(body, "tIns")?;
            let bottom = number(body, "bIns")?;
            ensure!(
                left <= emus[2]
                    && right <= emus[2] - left
                    && top <= emus[3]
                    && bottom <= emus[3] - top,
                "Textbox clip insets exceed its frame"
            );
        }
        let line = one(&nodes, "sp/spPr/ln")?;
        let width = number(line, "w")?;
        ensure!(
            width <= MAX_STROKE_EMUS && line.attrs.get("cmpd").map(String::as_str) == Some("sng"),
            "Unbounded shape stroke"
        );
        padding_points += 2.0 * width as f64 / EMUS_PER_POINT;
        for end in ["headEnd", "tailEnd"] {
            if let Some(items) = nodes.get(&format!("sp/spPr/ln/{end}")) {
                ensure!(
                    items.len() == 1
                        && items[0].attrs.get("type").map(String::as_str) == Some("none"),
                    "Shape has line markers"
                );
            }
        }
        if nodes.contains_key("sp/style") {
            one(&nodes, "sp/style")?;
            for reference in ["lnRef", "fillRef", "effectRef"] {
                ensure!(
                    one(&nodes, &format!("sp/style/{reference}"))?
                        .attrs
                        .get("idx")
                        .map(String::as_str)
                        == Some("0"),
                    "Inherited shape style remains unclosed"
                );
            }
        } else {
            one(&nodes, "sp/spPr/effectLst")?;
        }
        kind = match preset.as_str() {
            "rect" => FrameKind::ClippedRectangle,
            "upArrow" => {
                one(&nodes, "sp/spPr/ln/round")?;
                FrameKind::ClippedUpArrow
            }
            _ => anyhow::bail!("Unsupported bounded shape preset"),
        };
        image_relationship = None;
    }
    Ok(Frame {
        name,
        shape_id,
        kind,
        geometry,
        padding_points,
        image_relationship,
        anchor_last_row,
        anchor_last_column,
        themed: None,
    })
}

/// Bound the stored rectangle after a supported rotation about its center.
///
/// A flip does not change this rectangle's envelope. This is geometry only:
/// preset adjustment guides, stroke, markers, clipping, package closure and
/// native correspondence still need their own checks. In particular, a bent
/// connector can extend beyond this rectangle. The current reader rejects rotations;
/// it calls this with zero until the complete rotated family is qualified.
fn quarter_turn_bounds(emus: [i64; 4], rotation: i64) -> Result<Geometry> {
    const QUARTER_TURN: i64 = 5_400_000;
    ensure!(
        (0..4 * QUARTER_TURN).contains(&rotation) && rotation % QUARTER_TURN == 0,
        "Unsupported drawing rotation"
    );
    ensure!(
        emus.iter().all(|value| value.unsigned_abs() <= (1_u64 << 52))
            && emus[2] >= 0
            && emus[3] >= 0
            && (emus[2] > 0 || emus[3] > 0),
        "Invalid drawing transform extent"
    );
    // Work in doubled EMUs, so odd extents and half-EMU centers stay exact.
    // The enforced input budget keeps these integer operations within i64.
    let center_x_twice = 2 * emus[0] + emus[2];
    let center_y_twice = 2 * emus[1] + emus[3];
    let (width, height) = if rotation / QUARTER_TURN % 2 == 0 {
        (emus[2], emus[3])
    } else {
        (emus[3], emus[2])
    };
    Geometry {
        left: (center_x_twice - width) as f64 / (2.0 * EMUS_PER_POINT),
        top: (center_y_twice - height) as f64 / (2.0 * EMUS_PER_POINT),
        width: width as f64 / EMUS_PER_POINT,
        height: height as f64 / EMUS_PER_POINT,
    }
    .validate()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires hash-bound diagnostic XML fixture"]
    fn recorded_mixed_drawing_has_four_closed_frames() -> Result<()> {
        let path = std::env::var("DELTASIEVE_MIXED_STATIC_DRAWING_FIXTURE")?;
        let frames = read(&std::fs::read(path)?)?;
        assert_eq!(frames.len(), 4);
        assert_eq!(
            frames
                .iter()
                .filter(|frame| matches!(frame.kind, FrameKind::Picture))
                .count(),
            1
        );
        Ok(())
    }
}

#[cfg(test)]
#[path = "mixed_static_frames_tests.rs"]
mod guard_tests;

//! Candidate frames for clipped rectangles and the two observed connector presets.
//!
//! The package reader must close theme defaults and relationships first.
//! Stroke/marker containment, complete native GUID correspondence and independent
//! native controls remain prerequisites for admitting these candidate bounds.
use super::super::{
    drawing_connector_bounds::{self, Connector, Transform},
    drawing_style_bounds::ThemeBounds,
};
use super::*;

// This proposed margin is not admitted until independent native marker controls pass.
const CANDIDATE_PADDING_POINTS: f64 = 14.0;

#[derive(Debug, Serialize)]
pub(super) struct Details {
    pub(super) creation_id: String,
    pub(super) transform: Transform,
    pub(super) connector: Option<Connector>,
    connections: Vec<u32>,
}

pub(super) fn read(bytes: &[u8], theme: &ThemeBounds) -> Result<Vec<Frame>> {
    super::super::super::shared_string_append::require_known_processing_instructions(bytes)?;
    ensure!(
        bytes.len() <= MAX_DRAWING_BYTES,
        "Themed drawing exceeds byte budget"
    );
    let anchors = read_anchors(bytes, true)?;
    let mut frames = Vec::new();
    let mut names = BTreeSet::new();
    let mut ids = BTreeSet::new();
    let mut creation_ids = BTreeSet::new();
    for anchor in anchors {
        let frame = qualify(anchor, theme)?;
        let details = frame.themed.as_ref().unwrap();
        ensure!(
            names.insert(frame.name.clone())
                && ids.insert(frame.shape_id)
                && creation_ids.insert(details.creation_id.clone()),
            "Ambiguous themed object identity"
        );
        frames.push(frame);
    }
    ensure!(!frames.is_empty(), "No themed objects");
    let rectangles: BTreeSet<_> = frames
        .iter()
        .filter(|frame| frame.themed.as_ref().unwrap().connector.is_none())
        .map(|frame| frame.shape_id)
        .collect();
    for frame in &frames {
        ensure!(
            frame
                .themed
                .as_ref()
                .unwrap()
                .connections
                .iter()
                .all(|id| rectangles.contains(id)),
            "Connector endpoint does not resolve to a closed rectangle"
        );
    }
    Ok(frames)
}

pub(super) fn validate_attributes(path: &str, attrs: &BTreeMap<String, String>) -> Result<()> {
    ensure!(
        !(path.starts_with("sp/nvCxnSpPr")
            || path.starts_with("cxnSp/nvSpPr")
            || path.starts_with("cxnSp/txBody")),
        "Themed child belongs to a different object kind"
    );
    let allowed = allowed_attributes(path)?;
    ensure!(
        attrs.keys().all(|key| allowed.contains(&key.as_str())),
        "Unknown themed attribute at {path}"
    );
    for key in ["macro", "textlink"] {
        ensure!(
            attrs.get(key).is_none_or(String::is_empty),
            "Actionable themed object"
        );
    }
    if path.ends_with("/ext") && path.contains("/extLst/") {
        ensure!(
            attrs.get("uri").map(String::as_str) == Some("{FF2B5EF4-FFF2-40B4-BE49-F238E27FC236}"),
            "Unknown themed extension owner"
        );
    }
    Ok(())
}

fn allowed_attributes(path: &str) -> Result<&'static [&'static str]> {
    if matches!(path, "sp" | "cxnSp") {
        return Ok(&["macro", "textlink"]);
    }
    if let Some(path) = path
        .strip_prefix("sp/")
        .or_else(|| path.strip_prefix("cxnSp/"))
    {
        return Ok(match path {
            "nvSpPr" | "nvCxnSpPr" | "nvCxnSpPr/cNvCxnSpPr" => &[],
            "nvSpPr/cNvSpPr" => &["txBox"],
            "nvSpPr/cNvPr" | "nvCxnSpPr/cNvPr" => &["id", "name"],
            "nvSpPr/cNvPr/extLst" | "nvCxnSpPr/cNvPr/extLst" => &[],
            "nvSpPr/cNvPr/extLst/ext" | "nvCxnSpPr/cNvPr/extLst/ext" => &["uri"],
            "nvSpPr/cNvPr/extLst/ext/creationId" | "nvCxnSpPr/cNvPr/extLst/ext/creationId" => {
                &["id"]
            }
            "nvCxnSpPr/cNvCxnSpPr/stCxn" | "nvCxnSpPr/cNvCxnSpPr/endCxn" => &["id", "idx"],
            "spPr"
            | "spPr/prstGeom/avLst"
            | "spPr/solidFill"
            | "spPr/ln/solidFill"
            | "spPr/effectLst"
            | "spPr/ln/effectLst" => &[],
            "spPr/xfrm" => &["rot", "flipH", "flipV"],
            "spPr/xfrm/off" => &["x", "y"],
            "spPr/xfrm/ext" => &["cx", "cy"],
            "spPr/prstGeom" => &["prst"],
            "spPr/prstGeom/avLst/gd" => &["name", "fmla"],
            "spPr/ln" => &["w", "cmpd"],
            "spPr/ln/headEnd" | "spPr/ln/tailEnd" => &["type", "w", "len"],
            "style" | "txBody" | "txBody/lstStyle" | "txBody/p" | "txBody/p/r" | "txBody/p/r/t" => {
                &[]
            }
            "style/lnRef" | "style/fillRef" | "style/effectRef" | "style/fontRef" => &["idx"],
            "txBody/bodyPr" => &["vertOverflow", "horzOverflow", "wrap", "rtlCol", "anchor"],
            "txBody/p/pPr" => &[
                "algn",
                "marL",
                "marR",
                "lvl",
                "indent",
                "defTabSz",
                "eaLnBrk",
                "fontAlgn",
                "latinLnBrk",
                "hangingPunct",
            ],
            "txBody/p/pPr/lnSpc"
            | "txBody/p/pPr/spcBef"
            | "txBody/p/pPr/spcAft"
            | "txBody/p/pPr/buClrTx"
            | "txBody/p/pPr/buSzTx"
            | "txBody/p/pPr/buFontTx"
            | "txBody/p/pPr/buNone"
            | "txBody/p/pPr/tabLst"
            | "txBody/p/pPr/defRPr" => &[],
            "txBody/p/pPr/lnSpc/spcPct"
            | "txBody/p/pPr/spcBef/spcPts"
            | "txBody/p/pPr/spcAft/spcPts" => &["val"],
            "txBody/p/r/rPr" | "txBody/p/endParaRPr" => &["lang", "sz", "baseline", "b"],
            "txBody/p/r/rPr/solidFill"
            | "txBody/p/r/rPr/effectLst"
            | "txBody/p/endParaRPr/effectLst" => &[],
            "txBody/p/r/rPr/latin" | "txBody/p/r/rPr/ea" | "txBody/p/r/rPr/cs" => &["typeface"],
            "spPr/solidFill/schemeClr"
            | "spPr/ln/solidFill/schemeClr"
            | "style/lnRef/schemeClr"
            | "style/fillRef/schemeClr"
            | "style/effectRef/schemeClr"
            | "style/fontRef/schemeClr"
            | "txBody/p/r/rPr/solidFill/schemeClr" => &["val"],
            "spPr/ln/solidFill/schemeClr/shade" | "style/lnRef/schemeClr/shade" => &["val"],
            "style/lnRef/scrgbClr" | "style/fillRef/scrgbClr" | "style/effectRef/scrgbClr" => {
                &["r", "g", "b"]
            }
            _ => anyhow::bail!("Unsupported themed drawing child {path}"),
        });
    }
    Ok(match path {
        "from" | "to" | "from/row" | "from/col" | "from/rowOff" | "from/colOff" | "to/row"
        | "to/col" | "to/rowOff" | "to/colOff" | "clientData" => &[],
        _ => anyhow::bail!("Unsupported themed drawing node {path}"),
    })
}

fn qualify(anchor: Anchor, theme: &ThemeBounds) -> Result<Frame> {
    ensure!(!anchor.one_cell, "Themed family requires two-cell anchors");
    let nodes = anchor.nodes;
    for (path, instances) in &nodes {
        ensure!(
            path == "sp/txBody/p" || path.starts_with("sp/txBody/p/") || instances.len() == 1,
            "Duplicate themed structure at {path}"
        );
    }
    let connector = nodes.contains_key("cxnSp");
    ensure!(
        connector != nodes.contains_key("sp"),
        "Expected one themed anchor object"
    );
    let prefix = if connector { "cxnSp" } else { "sp" };
    one(&nodes, prefix)?;
    one(&nodes, "clientData")?;
    let (name, shape_id, creation_id) = read_identity(&nodes, prefix, connector)?;
    let transform = transform(&nodes, prefix)?;
    let geometry_kind = qualify_preset(&nodes, prefix, connector, transform)?;
    qualify_style(&nodes, prefix, theme)?;
    let connections = read_connections(&nodes, connector)?;
    qualify_line_markers(&nodes, prefix, connector)?;
    let from_row = marker(&nodes, "from", "row", 1_048_576)?;
    let from_column = marker(&nodes, "from", "col", 16_384)?;
    let anchor_last_row = marker(&nodes, "to", "row", 1_048_576)?;
    let anchor_last_column = marker(&nodes, "to", "col", 16_384)?;
    ensure!(
        anchor_last_row >= from_row && anchor_last_column >= from_column,
        "Reversed themed anchor"
    );
    let geometry = match geometry_kind {
        Some(preset) => drawing_connector_bounds::centerline_bounds(transform, preset)?,
        None => Geometry {
            left: transform.left,
            top: transform.top,
            width: transform.width,
            height: transform.height,
        }
        .validate()?,
    };
    Ok(Frame {
        name,
        shape_id,
        kind: if connector {
            FrameKind::Connector
        } else {
            FrameKind::ClippedRectangle
        },
        geometry,
        padding_points: CANDIDATE_PADDING_POINTS,
        image_relationship: None,
        anchor_last_row,
        anchor_last_column,
        themed: Some(Details {
            creation_id,
            transform,
            connector: geometry_kind,
            connections,
        }),
    })
}

fn read_identity(nodes: &Nodes, prefix: &str, connector: bool) -> Result<(String, u32, String)> {
    let owner = if connector { "nvCxnSpPr" } else { "nvSpPr" };
    let identity_path = format!("{prefix}/{owner}/cNvPr");
    let identity = one(&nodes, &identity_path)?;
    let name = identity
        .attrs
        .get("name")
        .context("Themed name missing")?
        .clone();
    ensure!(
        !name.is_empty() && name.len() <= 512,
        "Invalid themed object name"
    );
    let shape_id = u32::try_from(number(identity, "id")?)?;
    ensure!(shape_id > 0, "Invalid themed shape ID");
    let creation_id = one(&nodes, &format!("{identity_path}/extLst/ext/creationId"))?
        .attrs
        .get("id")
        .context("Creation ID missing")?
        .clone();
    ensure!(is_guid(&creation_id), "Invalid themed creation identifier");
    let creation_id = creation_id.to_ascii_uppercase();
    Ok((name, shape_id, creation_id))
}

fn qualify_preset(
    nodes: &Nodes,
    prefix: &str,
    connector: bool,
    transform: Transform,
) -> Result<Option<Connector>> {
    let preset_path = format!("{prefix}/spPr/prstGeom");
    let preset = one(&nodes, &preset_path)?
        .attrs
        .get("prst")
        .context("Themed preset missing")?;
    let geometry_kind = if connector {
        ensure!(
            !nodes
                .keys()
                .any(|key| key.starts_with("cxnSp/txBody") || key.starts_with("cxnSp/nvSpPr")),
            "Connector contains unsupported text or identity owner"
        );
        Some(match preset.as_str() {
            "straightConnector1" => {
                ensure!(
                    !nodes.contains_key(&(preset_path.clone() + "/avLst/gd")),
                    "Unexpected straight guide"
                );
                Connector::Straight
            }
            "bentConnector3" => {
                let guide = one(&nodes, &(preset_path.clone() + "/avLst/gd"))?;
                ensure!(
                    guide.attrs.get("name").map(String::as_str) == Some("adj1"),
                    "Unknown bent guide"
                );
                let formula = guide.attrs.get("fmla").context("Guide formula missing")?;
                let value = formula
                    .strip_prefix("val ")
                    .context("Nonliteral connector guide")?;
                Connector::Bent {
                    adjustment: value.parse()?,
                }
            }
            _ => anyhow::bail!("Unsupported themed connector preset"),
        })
    } else {
        ensure!(
            preset == "rect" && !nodes.contains_key(&(preset_path + "/avLst/gd")),
            "Unsupported themed rectangle"
        );
        ensure!(
            transform.rotation_degrees == 0
                && !transform.flip_horizontal
                && !transform.flip_vertical
                && transform.width > 0.0
                && transform.height > 0.0,
            "Unsupported rectangle transform"
        );
        let body = one(&nodes, "sp/txBody/bodyPr")?;
        ensure!(
            body.attrs.get("vertOverflow").map(String::as_str) == Some("clip")
                && body.attrs.get("horzOverflow").map(String::as_str) == Some("clip")
                && body.attrs.get("wrap").is_none_or(|value| value == "square"),
            "Unclosed themed text clipping"
        );
        None
    };
    Ok(geometry_kind)
}

fn qualify_style(nodes: &Nodes, prefix: &str, theme: &ThemeBounds) -> Result<()> {
    let line_reference = reference_index(&nodes, prefix, "lnRef")?;
    let inherited = if line_reference > 0 {
        Some(theme.line_bounds(line_reference)?)
    } else {
        None
    };
    let line_path = format!("{prefix}/spPr/ln");
    let explicit = nodes
        .get(&line_path)
        .map(|_| one(&nodes, &line_path))
        .transpose()?;
    if let Some(line) = explicit {
        ensure!(
            line.attrs.get("cmpd").is_none_or(|value| value == "sng"),
            "Unsupported compound stroke"
        );
    }
    let width = match explicit.and_then(|line| line.attrs.get("w")) {
        Some(width) => width.parse::<u64>()?,
        None => {
            inherited
                .context("Unresolved themed line width")?
                .width_emus
        }
    };
    ensure!(
        width > 0 && width <= 12_700,
        "Themed stroke exceeds the checked one-point family"
    );
    if inherited.is_none() {
        ensure!(
            explicit.is_some_and(|line| line.attrs.get("cmpd").map(String::as_str) == Some("sng")),
            "Explicit stroke lacks a closed compound style"
        );
    }
    ensure!(
        theme.effect_is_empty(reference_index(&nodes, prefix, "effectRef")?),
        "Unclosed inherited effect"
    );
    reference_index(&nodes, prefix, "fillRef")?;
    ensure!(
        one(&nodes, &format!("{prefix}/style/fontRef"))?
            .attrs
            .get("idx")
            .map(String::as_str)
            == Some("minor"),
        "Unsupported themed font reference"
    );
    Ok(())
}

fn read_connections(nodes: &Nodes, connector: bool) -> Result<Vec<u32>> {
    let mut connections = Vec::new();
    if connector {
        for end in ["stCxn", "endCxn"] {
            let path = format!("cxnSp/nvCxnSpPr/cNvCxnSpPr/{end}");
            // A missing connection leaves that endpoint free. Its explicit
            // transform/path still contributes to source and native bounds.
            if !nodes.contains_key(&path) {
                continue;
            }
            let node = one(&nodes, &path)?;
            ensure!(
                number(node, "idx")? <= 3,
                "Unsupported connector endpoint site"
            );
            connections.push(u32::try_from(number(node, "id")?)?);
        }
    }
    Ok(connections)
}

fn qualify_line_markers(nodes: &Nodes, prefix: &str, connector: bool) -> Result<()> {
    let line_path = format!("{prefix}/spPr/ln");
    for end in ["headEnd", "tailEnd"] {
        let path = format!("{line_path}/{end}");
        if nodes.contains_key(&path) {
            let end = one(&nodes, &path)?;
            ensure!(
                matches!(
                    end.attrs.get("type").map(String::as_str),
                    Some("none" | "triangle")
                ) && ["w", "len"]
                    .iter()
                    .all(|key| end.attrs.get(*key).is_none_or(|value| value == "med")),
                "Unsupported line marker"
            );
            ensure!(
                connector || end.attrs.get("type").map(String::as_str) == Some("none"),
                "Unexpected rectangle line marker"
            );
        }
    }
    Ok(())
}

fn transform(nodes: &Nodes, prefix: &str) -> Result<Transform> {
    let path = format!("{prefix}/spPr/xfrm");
    let node = one(nodes, &path)?;
    let off = one(nodes, &(path.clone() + "/off"))?;
    let extent = one(nodes, &(path + "/ext"))?;
    let left: i64 = off.attrs.get("x").context("Themed x missing")?.parse()?;
    let top: i64 = off.attrs.get("y").context("Themed y missing")?.parse()?;
    ensure!(
        left.unsigned_abs() <= 1_u64 << 52 && top.unsigned_abs() <= 1_u64 << 52,
        "Oversized themed offset"
    );
    let rotation: u32 = node
        .attrs
        .get("rot")
        .map(String::as_str)
        .unwrap_or("0")
        .parse()?;
    ensure!(
        rotation % 5_400_000 == 0 && rotation < 21_600_000,
        "Unsupported themed rotation"
    );
    let flip = |key| -> Result<bool> {
        Ok(match node.attrs.get(key).map(String::as_str) {
            None | Some("0") => false,
            Some("1") => true,
            _ => anyhow::bail!("Invalid themed flip"),
        })
    };
    Ok(Transform {
        left: left as f64 / EMUS_PER_POINT,
        top: top as f64 / EMUS_PER_POINT,
        width: number(extent, "cx")? as f64 / EMUS_PER_POINT,
        height: number(extent, "cy")? as f64 / EMUS_PER_POINT,
        rotation_degrees: rotation / 60_000,
        flip_horizontal: flip("flipH")?,
        flip_vertical: flip("flipV")?,
    })
}

fn reference_index(nodes: &Nodes, prefix: &str, reference: &str) -> Result<u32> {
    Ok(u32::try_from(number(
        one(nodes, &format!("{prefix}/style/{reference}"))?,
        "idx",
    )?)?)
}

fn is_guid(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 38
        && bytes[0] == b'{'
        && bytes[37] == b'}'
        && (1..37).all(|index| {
            if matches!(index, 9 | 14 | 19 | 24) {
                bytes[index] == b'-'
            } else {
                bytes[index].is_ascii_hexdigit()
            }
        })
}

#[cfg(test)]
#[path = "mixed_static_themed_frames_tests.rs"]
mod tests;

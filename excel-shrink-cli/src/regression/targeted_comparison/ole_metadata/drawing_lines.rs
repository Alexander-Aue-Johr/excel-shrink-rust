//! Recognize effect-free horizontal line frames for independent native qualification.
use super::{attributes, namespaces::Namespaces};
use crate::regression::{
    targeted_comparison::capture_layout::Geometry,
    xml_views::{Kind, Reader},
};
use anyhow::{ensure, Context, Result};
use serde::Serialize;
use std::collections::BTreeMap;

const DRAWING: &str = "http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing";
const MAIN: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
// Six points is a bounded template limit, not a generic drawing envelope.
const MAX_LINE_STROKE_EMUS: u64 = 76_200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(in crate::regression::targeted_comparison) enum FrameKind {
    Line,
    ClippedZeroHeightTextBox,
}

#[derive(Debug, Serialize)]
pub(in crate::regression::targeted_comparison) struct Frame {
    pub kind: FrameKind,
    pub name: String,
    pub geometry: Geometry,
    pub stroke_points: f64,
}

impl Frame {
    pub fn native_kind(&self) -> &'static str {
        match self.kind {
            FrameKind::Line => "GeometricShape",
            // Excel exposes this imported rectangular textbox as a geometric shape.
            FrameKind::ClippedZeroHeightTextBox => "GeometricShape",
        }
    }

    pub fn matches_horizontal_geometry(&self, native: Geometry) -> bool {
        match self.kind {
            FrameKind::Line => native.left == self.geometry.left && native.width == self.geometry.width,
            FrameKind::ClippedZeroHeightTextBox => {
                same_emu_coordinate(native.left, self.geometry.left)
                    && same_emu_coordinate(native.width, self.geometry.width)
            }
        }
    }
}

/// The XML stores integer EMUs. PowerShell's JSON double serialization can lose
/// trailing decimals after division by 12,700. Compare in the original unit; the
/// capture envelope still contains the union of both measured representations.
fn same_emu_coordinate(left: f64, right: f64) -> bool {
    let left_emu = left * 12_700.0;
    let right_emu = right * 12_700.0;
    left_emu.is_finite() && right_emu.is_finite()
        && left_emu >= 0.0 && right_emu >= 0.0
        && left_emu <= (1_u64 << 52) as f64 && right_emu <= (1_u64 << 52) as f64
        && left_emu.round() == right_emu.round()
}

struct Node {
    attrs: BTreeMap<String, String>,
    text: String,
}

fn exact(node: &Node, expected: &[(&str, &str)]) -> Result<()> {
    ensure!(
        node.attrs.len() == expected.len()
            && expected
                .iter()
                .all(|(key, value)| { node.attrs.get(*key).map(String::as_str) == Some(*value) }),
        "Unsupported line attributes"
    );
    Ok(())
}

fn number(node: &Node, key: &str) -> Result<u64> {
    let value = node
        .attrs
        .get(key)
        .context("Missing line coordinate")?
        .parse()?;
    ensure!(value <= (1_u64 << 52), "Unrepresentable line coordinate");
    Ok(value)
}

fn frame(nodes: BTreeMap<String, Node>) -> Result<Frame> {
    if nodes.contains_key("sp/txBody") {
        return clipped_zero_height_textbox(nodes);
    }
    for (path, node) in &nodes {
        match path.as_str() {
            ""
            | "from"
            | "to"
            | "sp/nvSpPr"
            | "sp/nvSpPr/cNvSpPr"
            | "sp/spPr/xfrm"
            | "sp/spPr/prstGeom/avLst"
            | "sp/spPr/noFill"
            | "sp/spPr/ln/solidFill"
            | "sp/spPr/ln/round"
            | "clientData"
            | "sp/nvSpPr/cNvPr/extLst"
            | "sp/spPr/extLst"
            | "sp/spPr/extLst/ext/hiddenFill"
            | "sp/spPr/extLst/ext/hiddenFill/noFill" => exact(node, &[])?,
            "from/col" | "from/row" | "from/colOff" | "from/rowOff" | "to/col" | "to/row"
            | "to/colOff" | "to/rowOff" => {
                exact(node, &[])?;
                let _: u32 = node.text.trim().parse()?;
            }
            "sp" => {
                ensure!(
                    node.attrs.iter().all(|(key, value)| {
                        matches!(key.as_str(), "macro" | "textlink") && value.is_empty()
                    }),
                    "Active or unknown line shape property"
                );
            }
            "sp/nvSpPr/cNvPr" => {
                ensure!(
                    node.attrs.len() == 2
                        && node.attrs.contains_key("id")
                        && node.attrs.get("name").is_some_and(|name| !name.is_empty()),
                    "Unknown line identity property"
                );
                let _: u32 = node.attrs["id"].parse()?;
            }
            "sp/nvSpPr/cNvSpPr/spLocks" => exact(node, &[("noChangeShapeType", "1")])?,
            "sp/spPr" => {
                ensure!(
                    node.attrs.is_empty()
                        || node.attrs == BTreeMap::from([("bwMode".into(), "auto".into())]),
                    "Unknown line rendering property"
                );
            }
            "sp/spPr/xfrm/off" => {
                ensure!(node.attrs.len() == 2, "Unknown line offset property");
                number(node, "x")?;
                number(node, "y")?;
            }
            "sp/spPr/xfrm/ext" => {
                ensure!(
                    node.attrs.len() == 2 && number(node, "cy")? == 0,
                    "Expected a horizontal line"
                );
                // Zero-length lines still need the native identity check and
                // padded stroke envelope used for every other line.
                number(node, "cx")?;
            }
            "sp/spPr/prstGeom" => exact(node, &[("prst", "line")])?,
            "sp/spPr/ln" => {
                ensure!(
                    node.attrs.len() == 1 && (1..=MAX_LINE_STROKE_EMUS).contains(&number(node, "w")?),
                    "Unsupported line stroke width"
                );
            }
            "sp/spPr/ln/solidFill/srgbClr" => {
                let color = node.attrs.get("val").context("Missing line color")?;
                ensure!(
                    node.attrs.len() == 1
                        && color.len() == 6
                        && color.bytes().all(|byte| byte.is_ascii_hexdigit()),
                    "Unsupported line color"
                );
            }
            "sp/spPr/ln/headEnd" | "sp/spPr/ln/tailEnd" => {
                ensure!(
                    node.attrs.is_empty()
                        || node.attrs == BTreeMap::from([("type".into(), "none".into())]),
                    "Line arrows require a separate envelope"
                );
            }
            "sp/nvSpPr/cNvPr/extLst/ext" => {
                exact(node, &[("uri", "{FF2B5EF4-FFF2-40B4-BE49-F238E27FC236}")])?
            }
            "sp/nvSpPr/cNvPr/extLst/ext/creationId" => {
                ensure!(
                    node.attrs.len() == 1 && node.attrs.get("id").is_some_and(|id| id.len() <= 100),
                    "Unknown line creation metadata"
                );
            }
            "sp/spPr/extLst/ext" => {
                exact(node, &[("uri", "{909E8E84-426E-40DD-AFC4-6F175D3DCCD1}")])?
            }
            _ => anyhow::bail!("Unsupported line element {path}"),
        }
        ensure!(
            path.starts_with("from/") || path.starts_with("to/") || node.text.trim().is_empty(),
            "Unexpected line text"
        );
    }
    for path in [
        "from/col",
        "from/row",
        "from/colOff",
        "from/rowOff",
        "to/col",
        "to/row",
        "to/colOff",
        "to/rowOff",
        "sp/nvSpPr/cNvPr",
        "sp/nvSpPr/cNvSpPr",
        "sp/spPr/xfrm/off",
        "sp/spPr/xfrm/ext",
        "sp/spPr/prstGeom/avLst",
        "sp/spPr/noFill",
        "sp/spPr/ln/solidFill/srgbClr",
        "sp/spPr/ln/round",
        "sp/spPr/ln/headEnd",
        "sp/spPr/ln/tailEnd",
        "clientData",
    ] {
        ensure!(
            nodes.contains_key(path),
            "Missing line template element {path}"
        );
    }
    let offset = &nodes["sp/spPr/xfrm/off"];
    let extent = &nodes["sp/spPr/xfrm/ext"];
    Ok(Frame {
        kind: FrameKind::Line,
        name: nodes["sp/nvSpPr/cNvPr"].attrs["name"].clone(),
        geometry: Geometry {
            left: number(offset, "x")? as f64 / 12700.0,
            top: number(offset, "y")? as f64 / 12700.0,
            width: number(extent, "cx")? as f64 / 12700.0,
            height: 0.0,
        },
        stroke_points: number(&nodes["sp/spPr/ln"], "w")? as f64 / 12700.0,
    })
}

/// Only this effect-free, single-run textbox family is qualified. Its explicit
/// vertical clipping is essential: native controls show that zero-height text
/// with overflow enabled can still render. The caller must also match the whole
/// native inventory and capture a padded envelope around the zero-height frame.
fn clipped_zero_height_textbox(nodes: BTreeMap<String, Node>) -> Result<Frame> {
    let mut required = std::collections::BTreeSet::from([
        "",
        "from",
        "to",
        "from/col",
        "from/row",
        "from/colOff",
        "from/rowOff",
        "to/col",
        "to/row",
        "to/colOff",
        "to/rowOff",
        "sp",
        "sp/nvSpPr",
        "sp/nvSpPr/cNvPr",
        "sp/nvSpPr/cNvSpPr",
        "sp/nvSpPr/cNvSpPr/spLocks",
        "sp/spPr",
        "sp/spPr/xfrm",
        "sp/spPr/xfrm/off",
        "sp/spPr/xfrm/ext",
        "sp/spPr/prstGeom",
        "sp/spPr/prstGeom/avLst",
        "sp/spPr/solidFill",
        "sp/spPr/solidFill/srgbClr",
        "sp/spPr/ln",
        "sp/spPr/ln/noFill",
        "sp/txBody",
        "sp/txBody/bodyPr",
        "sp/txBody/lstStyle",
        "sp/txBody/p",
        "sp/txBody/p/pPr",
        "sp/txBody/p/pPr/defRPr",
        "sp/txBody/p/r",
        "sp/txBody/p/r/rPr",
        "sp/txBody/p/r/rPr/solidFill",
        "sp/txBody/p/r/rPr/solidFill/srgbClr",
        "sp/txBody/p/r/rPr/latin",
        "sp/txBody/p/r/t",
        "clientData",
    ]);
    for (path, node) in &nodes {
        required.remove(path.as_str());
        match path.as_str() {
            ""
            | "from"
            | "to"
            | "sp/nvSpPr"
            | "sp/spPr/xfrm"
            | "sp/spPr/prstGeom/avLst"
            | "sp/spPr/solidFill"
            | "sp/spPr/ln"
            | "sp/spPr/ln/noFill"
            | "sp/txBody"
            | "sp/txBody/lstStyle"
            | "sp/txBody/p"
            | "sp/txBody/p/r"
            | "sp/txBody/p/r/rPr/solidFill"
            | "sp/txBody/p/r/t"
            | "clientData"
            | "sp/nvSpPr/cNvPr/extLst"
            | "sp/spPr/extLst"
            | "sp/spPr/extLst/ext/hiddenLine/solidFill"
            | "sp/spPr/extLst/ext/hiddenLine/headEnd"
            | "sp/spPr/extLst/ext/hiddenLine/tailEnd" => exact(node, &[])?,
            "from/col" | "from/row" | "from/colOff" | "from/rowOff" | "to/col" | "to/row"
            | "to/colOff" | "to/rowOff" => {
                exact(node, &[])?;
                let _: u32 = node.text.trim().parse()?;
            }
            "sp" => exact(node, &[("macro", ""), ("textlink", "")])?,
            "sp/nvSpPr/cNvPr" => {
                ensure!(
                    node.attrs.len() == 2
                        && node.attrs.contains_key("id")
                        && node.attrs.get("name").is_some_and(|name| !name.is_empty()),
                    "Unknown clipped textbox identity"
                );
                let _: u32 = node.attrs["id"].parse()?;
            }
            "sp/nvSpPr/cNvSpPr" => exact(node, &[("txBox", "1")])?,
            "sp/nvSpPr/cNvSpPr/spLocks" => exact(node, &[("noChangeArrowheads", "1")])?,
            "sp/spPr" => exact(node, &[("bwMode", "auto")])?,
            "sp/spPr/xfrm/off" => {
                ensure!(node.attrs.len() == 2, "Unknown clipped textbox offset");
                number(node, "x")?;
                number(node, "y")?;
            }
            "sp/spPr/xfrm/ext" => {
                ensure!(
                    node.attrs.len() == 2 && number(node, "cy")? == 0,
                    "Clipped textbox must have exactly zero height"
                );
                number(node, "cx")?;
            }
            "sp/spPr/prstGeom" => exact(node, &[("prst", "rect")])?,
            "sp/spPr/solidFill/srgbClr" => exact(node, &[("val", "FFFFFF")])?,
            "sp/txBody/bodyPr" => exact(
                node,
                &[
                    ("vertOverflow", "clip"),
                    ("wrap", "square"),
                    ("lIns", "27432"),
                    ("tIns", "18288"),
                    ("rIns", "0"),
                    ("bIns", "18288"),
                    ("anchor", "ctr"),
                    ("upright", "1"),
                ],
            )?,
            "sp/txBody/p/pPr" => exact(node, &[("algn", "l"), ("rtl", "0")])?,
            "sp/txBody/p/pPr/defRPr" => exact(node, &[("sz", "1000")])?,
            "sp/txBody/p/r/rPr" => exact(
                node,
                &[
                    ("lang", "de-DE"),
                    ("sz", "750"),
                    ("b", "0"),
                    ("i", "0"),
                    ("u", "none"),
                    ("strike", "noStrike"),
                    ("baseline", "0"),
                ],
            )?,
            "sp/txBody/p/r/rPr/solidFill/srgbClr"
            | "sp/spPr/extLst/ext/hiddenLine/solidFill/srgbClr" => {
                exact(node, &[("val", "000000")])?
            }
            "sp/txBody/p/r/rPr/latin" => exact(node, &[("typeface", "MetaNormalLF-Roman")])?,
            "sp/nvSpPr/cNvPr/extLst/ext" => {
                exact(node, &[("uri", "{FF2B5EF4-FFF2-40B4-BE49-F238E27FC236}")])?
            }
            "sp/nvSpPr/cNvPr/extLst/ext/creationId" => {
                ensure!(
                    node.attrs.len() == 1 && node.attrs.get("id").is_some_and(|id| id.len() <= 100),
                    "Unknown clipped textbox creation metadata"
                );
            }
            "sp/spPr/extLst/ext" => {
                exact(node, &[("uri", "{91240B29-F687-4F45-9708-019B960494DF}")])?
            }
            "sp/spPr/extLst/ext/hiddenLine" => exact(node, &[("w", "9525")])?,
            "sp/spPr/extLst/ext/hiddenLine/miter" => exact(node, &[("lim", "800000")])?,
            _ => anyhow::bail!("Unsupported clipped textbox element {path}"),
        }
        ensure!(
            path.starts_with("from/")
                || path.starts_with("to/")
                || path == "sp/txBody/p/r/t"
                || node.text.trim().is_empty(),
            "Unexpected clipped textbox text"
        );
    }
    ensure!(
        required.is_empty(),
        "Incomplete clipped textbox template: {required:?}"
    );
    let offset = &nodes["sp/spPr/xfrm/off"];
    let extent = &nodes["sp/spPr/xfrm/ext"];
    Ok(Frame {
        kind: FrameKind::ClippedZeroHeightTextBox,
        name: nodes["sp/nvSpPr/cNvPr"].attrs["name"].clone(),
        geometry: Geometry {
            left: number(offset, "x")? as f64 / 12700.0,
            top: number(offset, "y")? as f64 / 12700.0,
            width: number(extent, "cx")? as f64 / 12700.0,
            height: 0.0,
        },
        stroke_points: 0.0,
    })
}

pub(super) fn read(bytes: &[u8]) -> Result<Vec<Frame>> {
    let mut reader = Reader::<128>::new(bytes)?;
    let mut namespaces = Namespaces::default();
    let mut path = Vec::new();
    let mut nodes = BTreeMap::new();
    let mut frames = Vec::new();
    let mut root_seen = false;
    while let Some(tag) = reader.next()? {
        namespaces.observe(tag)?;
        if tag.kind == Kind::End {
            if tag.depth == 1 {
                frames.push(frame(std::mem::take(&mut nodes))?);
            }
            path.pop();
            continue;
        }
        let local = std::str::from_utf8(tag.local())?;
        let expected_namespace = match local {
            "wsDr" | "twoCellAnchor" | "from" | "to" | "col" | "row" | "colOff" | "rowOff"
            | "sp" | "nvSpPr" | "cNvPr" | "cNvSpPr" | "spPr" | "clientData" | "txBody" => DRAWING,
            "creationId" => "http://schemas.microsoft.com/office/drawing/2014/main",
            "hiddenFill" | "hiddenLine" => "http://schemas.microsoft.com/office/drawing/2010/main",
            _ => MAIN,
        };
        ensure!(
            namespaces.element(tag.name)?.as_deref() == Some(expected_namespace),
            "Unsupported line namespace"
        );
        path.push(local.to_owned());
        let mut attrs = attributes(tag.attrs)?;
        attrs.retain(|name, _| name != "xmlns" && !name.starts_with("xmlns:"));
        if local == "srgbClr" && attrs.contains_key("a14:legacySpreadsheetColorIndex") {
            // Excel's legacy palette hint changes no line geometry. Keep the
            // explicit RGB value and require the exact ignorable extension scope.
            ensure!(
                namespaces
                    .element(b"a14:legacySpreadsheetColorIndex")?
                    .as_deref()
                    == Some("http://schemas.microsoft.com/office/drawing/2010/main")
                    && namespaces.element(b"mc:Ignorable")?.as_deref()
                        == Some("http://schemas.openxmlformats.org/markup-compatibility/2006")
                    && attrs.get("mc:Ignorable").map(String::as_str) == Some("a14")
                    && attrs["a14:legacySpreadsheetColorIndex"]
                        .parse::<u8>()
                        .is_ok_and(|index| index <= 65),
                "Unsupported legacy line color metadata"
            );
            attrs.remove("a14:legacySpreadsheetColorIndex");
            attrs.remove("mc:Ignorable");
        }
        if tag.depth == 0 {
            ensure!(
                !root_seen && local == "wsDr" && attrs.is_empty(),
                "Expected one drawing root"
            );
            root_seen = true;
        } else {
            ensure!(
                tag.depth != 1 || (local == "twoCellAnchor" && tag.kind == Kind::Start),
                "Expected two-cell line anchor"
            );
            let key = path.iter().skip(2).cloned().collect::<Vec<_>>().join("/");
            let text = if tag.kind == Kind::Start {
                let rest = &bytes[tag.end..];
                let end = rest
                    .iter()
                    .position(|byte| *byte == b'<')
                    .context("Unterminated line element")?;
                std::str::from_utf8(&rest[..end])?.to_owned()
            } else {
                String::new()
            };
            ensure!(
                nodes.insert(key, Node { attrs, text }).is_none(),
                "Duplicate line template element"
            );
        }
        if tag.kind == Kind::Empty {
            path.pop();
        }
    }
    ensure!(
        !frames.is_empty() && path.is_empty(),
        "Missing complete line anchors"
    );
    Ok(frames)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLIPPED_TEXTBOX: &str = include_str!("fixtures/clipped-zero-height-textbox.xml");
    const SIX_POINT_LINE: &str = include_str!("fixtures/energy-operations-six-point-line.xml");

    #[test]
    fn six_point_energy_line_retains_its_stroke_and_native_frame() -> Result<()> {
        let frames = read(SIX_POINT_LINE.as_bytes())?;
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].name, "Line 2");
        assert_eq!(frames[0].stroke_points, 6.0);
        assert_eq!(frames[0].geometry, Geometry {
            left: 0.75,
            top: 0.0,
            width: 729.75,
            height: 0.0,
        });
        Ok(())
    }

    #[test]
    fn wider_or_unmodeled_energy_lines_keep_the_fallback() {
        for (before, after) in [
            ("w=\"76200\"", "w=\"76201\""),
            ("w=\"76200\"", "w=\"0\""),
            ("cy=\"0\"", "cy=\"12700\""),
            ("<a:headEnd/>", "<a:headEnd type=\"triangle\"/>"),
            ("<a:round/>", "<a:round/><a:effectLst/>"),
        ] {
            assert!(SIX_POINT_LINE.contains(before), "Missing mutation {before}");
            assert!(read(SIX_POINT_LINE.replace(before, after).as_bytes()).is_err(), "{after}");
        }
    }

    #[test]
    fn clipped_zero_height_textbox_keeps_a_padded_native_frame() -> Result<()> {
        let frames = read(CLIPPED_TEXTBOX.as_bytes())?;
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].kind, FrameKind::ClippedZeroHeightTextBox);
        assert_eq!(frames[0].native_kind(), "GeometricShape");
        assert_eq!(frames[0].geometry.height, 0.0);
        assert_eq!(frames[0].geometry.width, 168.75);
        assert_eq!(frames[0].stroke_points, 0.0);
        Ok(())
    }

    #[test]
    fn clipped_textbox_rejects_overflow_positive_height_and_unmodeled_effects() {
        for (before, after) in [
            ("vertOverflow=\"clip\"", "vertOverflow=\"overflow\""),
            ("vertOverflow=\"clip\"", "vertOverflow=\"ellipsis\""),
            ("vertOverflow=\"clip\"", "unrecognized=\"clip\""),
            ("cy=\"0\"", "cy=\"1\""),
            ("<a:noFill/>", "<a:solidFill><a:srgbClr val=\"000000\"/></a:solidFill>"),
            ("<a:xfrm>", "<a:xfrm rot=\"60000\">"),
            ("<a:lstStyle/>", "<a:lstStyle/><a:effectLst/>"),
            ("drawing/2010/main", "drawing/2010/unknown"),
        ] {
            assert!(CLIPPED_TEXTBOX.contains(before), "Missing mutation {before}");
            assert!(read(CLIPPED_TEXTBOX.replace(before, after).as_bytes()).is_err(), "{after}");
        }
    }

    #[test]
    #[ignore = "Requires CLIPPED_TRAFFIC_DRAWING with retained drawing193.xml"]
    fn retained_traffic_lines_and_clipped_textbox_have_ten_frames() -> Result<()> {
        let bytes = std::fs::read(std::env::var("CLIPPED_TRAFFIC_DRAWING")?)?;
        let frames = read(&bytes)?;
        assert_eq!(frames.len(), 10);
        assert_eq!(frames.iter().filter(|frame| frame.kind == FrameKind::Line).count(), 9);
        assert_eq!(frames[9].kind, FrameKind::ClippedZeroHeightTextBox);
        Ok(())
    }

    const LINE: &str = r#"<xdr:wsDr xmlns:xdr="http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">
      <xdr:twoCellAnchor>
        <xdr:from><xdr:col>0</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>1</xdr:row><xdr:rowOff>95250</xdr:rowOff></xdr:from>
        <xdr:to><xdr:col>3</xdr:col><xdr:colOff>800100</xdr:colOff><xdr:row>1</xdr:row><xdr:rowOff>95250</xdr:rowOff></xdr:to>
        <xdr:sp><xdr:nvSpPr><xdr:cNvPr id="2" name="Line 1"/><xdr:cNvSpPr/></xdr:nvSpPr>
          <xdr:spPr><a:xfrm><a:off x="0" y="323850"/><a:ext cx="9925050" cy="0"/></a:xfrm>
            <a:prstGeom prst="line"><a:avLst/></a:prstGeom><a:noFill/>
            <a:ln w="10795"><a:solidFill><a:srgbClr val="000000"/></a:solidFill><a:round/><a:headEnd/><a:tailEnd/></a:ln>
          </xdr:spPr>
        </xdr:sp><xdr:clientData/>
      </xdr:twoCellAnchor>
    </xdr:wsDr>"#;

    #[test]
    fn recognizes_the_thin_horizontal_line_frame() -> Result<()> {
        let frames = read(LINE.as_bytes())?;
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].name, "Line 1");
        assert_eq!(
            frames[0].geometry,
            Geometry {
                left: 0.0,
                top: 25.5,
                width: 781.5,
                height: 0.0,
            }
        );
        assert_eq!(frames[0].stroke_points, 0.85);
        Ok(())
    }

    /// verkehrsunfaelle-zeitreihen-xlsx-5462403.xlsx, worksheet 10.1.
    #[test]
    #[ignore = "Requires ZERO_LINE_DRAWING_FIXTURE with retained drawing191.xml"]
    fn retained_traffic_zero_length_lines_keep_all_nine_frames() -> Result<()> {
        let path = std::env::var("ZERO_LINE_DRAWING_FIXTURE")?;
        let frames = read(&std::fs::read(path)?)?;
        assert_eq!(frames.len(), 9);
        for (index, frame) in frames.iter().enumerate() {
            assert_eq!(frame.name, format!("Line {}", index + 1));
            assert_eq!(frame.geometry.width, 0.0);
            assert_eq!(frame.geometry.height, 0.0);
            assert_eq!(frame.stroke_points, 0.75);
        }
        Ok(())
    }

    #[test]
    fn zero_length_lines_retain_their_stroke_and_position() -> Result<()> {
        let xml = LINE.replace("cx=\"9925050\"", "cx=\"0\"");
        let frames = read(xml.as_bytes())?;
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].geometry.width, 0.0);
        assert_eq!(frames[0].geometry.height, 0.0);
        assert_eq!(frames[0].geometry.top, 25.5);
        assert_eq!(frames[0].stroke_points, 0.85);
        assert!(read(xml.replace("cy=\"0\"", "cy=\"1\"").as_bytes()).is_err());
        Ok(())
    }

    #[test]
    fn legacy_palette_hint_keeps_geometry_and_rejects_unknown_metadata() -> Result<()> {
        let color = r#"<a:srgbClr val="000000" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" mc:Ignorable="a14" xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main" a14:legacySpreadsheetColorIndex="64"/>"#;
        let xml = LINE.replace(r#"<a:srgbClr val="000000"/>"#, color);
        assert_eq!(
            read(xml.as_bytes())?[0].geometry,
            read(LINE.as_bytes())?[0].geometry
        );
        for changed in [
            xml.replace(
                "legacySpreadsheetColorIndex=\"64\"",
                "legacySpreadsheetColorIndex=\"66\"",
            ),
            xml.replace("drawing/2010/main", "drawing/2010/unknown"),
            xml.replace("mc:Ignorable=\"a14\"", "mc:Ignorable=\"other\""),
        ] {
            assert!(read(changed.as_bytes()).is_err());
        }
        Ok(())
    }

    /// bevoelkerungsbewegung-2010110157005.xlsx, sheet 2.11, Line 1.
    /// The unsupported palette hint formerly forced A1:XFD1048576 coverage.
    #[test]
    #[ignore = "requires LEGACY_LINE_FIXTURE pointing to the retained XLSX"]
    fn retained_bevoelkerungsbewegung_palette_line_is_bounded() -> Result<()> {
        let path = std::env::var("LEGACY_LINE_FIXTURE")?;
        let mut archive = zip::ZipArchive::new(std::fs::File::open(path)?)?;
        let mut xml = Vec::new();
        std::io::Read::read_to_end(&mut archive.by_name("xl/drawings/drawing7.xml")?, &mut xml)?;
        let frames = read(&xml)?;
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].name, "Line 1");
        assert_eq!(frames[0].geometry.height, 0.0);
        assert_eq!(frames[0].stroke_points, 0.75);
        Ok(())
    }

    #[test]
    fn unsupported_effects_geometry_namespaces_and_arrows_remain_unqualified() {
        for (before, after) in [
            ("<a:xfrm>", "<a:xfrm rot=\"60000\">"),
            ("<a:xfrm>", "<a:xfrm flipH=\"1\">"),
            ("<a:headEnd/>", "<a:headEnd type=\"triangle\"/>"),
            ("<a:tailEnd/>", "<a:tailEnd type=\"arrow\"/>"),
            ("w=\"10795\"", "w=\"76201\""),
            ("cy=\"0\"", "cy=\"12700\""),
            ("prst=\"line\"", "prst=\"rect\""),
            ("<a:noFill/>", "<a:noFill/><a:effectLst/>"),
            ("<a:round/>", "<a:round/><a:unknown/>"),
            ("drawingml/2006/main", "drawingml/2006/foreign"),
        ] {
            assert!(
                read(LINE.replace(before, after).as_bytes()).is_err(),
                "{after}"
            );
        }
    }
}

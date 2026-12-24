//! Closed, effect-free picture metadata. Native bounds remain a separate proof.
use super::{attributes, namespaces::Namespaces};
use crate::regression::{
    targeted_comparison::capture_layout::Geometry,
    xml_views::{Kind, Reader},
};
use anyhow::{ensure, Context, Result};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const DRAWING: &str = "http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing";
const MAIN: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const EXTENSION: &str = "http://schemas.microsoft.com/office/drawing/2010/main";
const RELATIONSHIPS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

#[derive(Debug, Serialize)]
pub(in crate::regression::targeted_comparison) struct Frame {
    pub name: String,
    pub image_relationship: String,
    pub geometry: Geometry,
    pub anchor_last_row: u32,
    pub anchor_last_column: u32,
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
                .all(|(key, value)| node.attrs.get(*key).map(String::as_str) == Some(*value)),
        "Unsupported picture attributes"
    );
    Ok(())
}

fn number(node: &Node, key: &str) -> Result<u64> {
    let value = node
        .attrs
        .get(key)
        .context("Missing picture coordinate")?
        .parse::<u64>()?;
    ensure!(value <= (1_u64 << 52), "Unrepresentable picture coordinate");
    Ok(value)
}

fn validate_node(path: &str, node: &Node) -> Result<()> {
    match path {
        "" => ensure!(
            node.attrs.is_empty()
                || node.attrs == BTreeMap::from([("editAs".into(), "oneCell".into())]),
            "Unsupported picture anchor mode"
        ),
        "from"
        | "to"
        | "pic"
        | "pic/nvPicPr"
        | "pic/nvPicPr/cNvPicPr"
        | "pic/blipFill"
        | "pic/blipFill/srcRect"
        | "pic/blipFill/stretch"
        | "pic/blipFill/stretch/fillRect"
        | "pic/spPr/xfrm"
        | "pic/spPr/prstGeom/avLst"
        | "pic/spPr/noFill"
        | "pic/spPr/ln"
        | "pic/spPr/ln/noFill"
        | "clientData"
        | "pic/nvPicPr/cNvPr/extLst"
        | "pic/blipFill/blip/extLst"
        | "pic/spPr/extLst"
        | "pic/spPr/extLst/ext/hiddenFill"
        | "pic/spPr/extLst/ext/hiddenFill/solidFill"
        | "pic/spPr/extLst/ext/hiddenLine/solidFill"
        | "pic/spPr/extLst/ext/hiddenLine/headEnd"
        | "pic/spPr/extLst/ext/hiddenLine/tailEnd" => exact(node, &[])?,
        "from/col" | "to/col" | "from/row" | "to/row" | "from/colOff" | "to/colOff"
        | "from/rowOff" | "to/rowOff" => {
            exact(node, &[])?;
            let value = node.text.trim().parse::<u64>()?;
            let limit = if path.ends_with("/col") {
                16_383
            } else if path.ends_with("/row") {
                1_048_575
            } else {
                1_u64 << 52
            };
            ensure!(value <= limit, "Out-of-range picture anchor");
        }
        "pic/nvPicPr/cNvPr" => {
            ensure!(
                node.attrs.len() == 2
                    && node.attrs.contains_key("id")
                    && node
                        .attrs
                        .get("name")
                        .is_some_and(|name| !name.is_empty() && name.len() <= 1024),
                "Unsupported picture identity metadata"
            );
            number(node, "id")?;
        }
        "pic/nvPicPr/cNvPicPr/picLocks" => exact(
            node,
            &[("noChangeAspect", "1"), ("noChangeArrowheads", "1")],
        )?,
        "pic/blipFill/blip" => ensure!(
            node.attrs.len() == 1 && node.attrs.get("r:embed").is_some_and(|id| !id.is_empty()),
            "Unresolved picture image"
        ),
        "pic/spPr" => ensure!(
            node.attrs.is_empty()
                || node.attrs == BTreeMap::from([("bwMode".into(), "auto".into())]),
            "Unsupported picture rendering mode"
        ),
        "pic/spPr/xfrm/off" => {
            ensure!(node.attrs.len() == 2, "Unsupported picture offset");
            number(node, "x")?;
            number(node, "y")?;
        }
        "pic/spPr/xfrm/ext" => {
            ensure!(
                node.attrs.len() == 2 && number(node, "cx")? > 0 && number(node, "cy")? > 0,
                "Invalid picture extent"
            );
        }
        "pic/spPr/prstGeom" => exact(node, &[("prst", "rect")])?,
        "pic/nvPicPr/cNvPr/extLst/ext" => {
            exact(node, &[("uri", "{FF2B5EF4-FFF2-40B4-BE49-F238E27FC236}")])?
        }
        "pic/blipFill/blip/extLst/ext" => {
            exact(node, &[("uri", "{28A0092B-C50C-407E-A947-70E740481C1C}")])?
        }
        "pic/nvPicPr/cNvPr/extLst/ext/creationId" => ensure!(
            node.attrs.len() == 1
                && node
                    .attrs
                    .get("id")
                    .is_some_and(|id| !id.is_empty() && id.len() <= 100),
            "Unsupported picture creation metadata"
        ),
        "pic/blipFill/blip/extLst/ext/useLocalDpi" => exact(node, &[("val", "0")])?,
        "pic/spPr/extLst/ext" => ensure!(
            node.attrs.len() == 1
                && node.attrs.get("uri").is_some_and(|uri| matches!(
                    uri.as_str(),
                    "{909E8E84-426E-40DD-AFC4-6F175D3DCCD1}"
                        | "{91240B29-F687-4F45-9708-019B960494DF}"
                )),
            "Unsupported hidden picture extension"
        ),
        "pic/spPr/extLst/ext/hiddenLine" => exact(node, &[("w", "9525")])?,
        "pic/spPr/extLst/ext/hiddenLine/miter" => exact(node, &[("lim", "800000")])?,
        "pic/spPr/extLst/ext/hiddenFill/solidFill/srgbClr"
        | "pic/spPr/extLst/ext/hiddenLine/solidFill/srgbClr" => {
            ensure!(
                node.attrs.len() == 1
                    && node.attrs.get("val").is_some_and(|color| color.len() == 6
                        && color.bytes().all(|byte| byte.is_ascii_hexdigit())),
                "Unsupported hidden picture color"
            )
        }
        _ => anyhow::bail!("Unsupported picture element {path}"),
    }
    ensure!(
        path.starts_with("from/") || path.starts_with("to/") || node.text.trim().is_empty(),
        "Unexpected picture text"
    );
    Ok(())
}

fn frame(nodes: BTreeMap<String, Vec<Node>>) -> Result<Frame> {
    for (path, values) in &nodes {
        ensure!(
            values.len() == 1 || (path == "pic/spPr/extLst/ext" && values.len() == 2),
            "Duplicate picture template element"
        );
        for node in values {
            validate_node(path, node)?;
        }
    }
    let get = |path: &str| -> Result<&Node> {
        nodes
            .get(path)
            .and_then(|values| values.first())
            .context("Incomplete picture template")
    };
    for path in [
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
        "pic",
        "pic/nvPicPr",
        "pic/nvPicPr/cNvPr",
        "pic/nvPicPr/cNvPicPr",
        "pic/blipFill",
        "pic/blipFill/blip",
        "pic/blipFill/stretch",
        "pic/blipFill/stretch/fillRect",
        "pic/spPr",
        "pic/spPr/xfrm",
        "pic/spPr/xfrm/off",
        "pic/spPr/xfrm/ext",
        "pic/spPr/prstGeom",
        "pic/spPr/prstGeom/avLst",
        "pic/spPr/noFill",
        "clientData",
    ] {
        get(path)?;
    }
    if nodes.contains_key("pic/spPr/ln") {
        get("pic/spPr/ln/noFill")?;
    }
    let offset = get("pic/spPr/xfrm/off")?;
    let extent = get("pic/spPr/xfrm/ext")?;
    Ok(Frame {
        name: get("pic/nvPicPr/cNvPr")?.attrs["name"].clone(),
        image_relationship: get("pic/blipFill/blip")?.attrs["r:embed"].clone(),
        geometry: Geometry {
            left: number(offset, "x")? as f64 / 12_700.0,
            top: number(offset, "y")? as f64 / 12_700.0,
            width: number(extent, "cx")? as f64 / 12_700.0,
            height: number(extent, "cy")? as f64 / 12_700.0,
        }
        .validate()?,
        anchor_last_row: get("to/row")?.text.trim().parse::<u32>()? + 1,
        anchor_last_column: get("to/col")?.text.trim().parse::<u32>()? + 1,
    })
}

pub(super) fn read(bytes: &[u8]) -> Result<Vec<Frame>> {
    ensure!(
        bytes.len() <= 1024 * 1024,
        "Oversized picture drawing metadata"
    );
    let mut reader = Reader::<128>::new(bytes)?;
    let mut namespaces = Namespaces::default();
    let mut path = Vec::new();
    let mut nodes: BTreeMap<String, Vec<Node>> = BTreeMap::new();
    let mut frames = Vec::new();
    let mut root_seen = false;
    let mut names = BTreeSet::new();
    while let Some(tag) = reader.next()? {
        namespaces.observe(tag)?;
        if tag.kind == Kind::End {
            if tag.depth == 1 {
                let picture = frame(std::mem::take(&mut nodes))?;
                ensure!(
                    names.insert(picture.name.clone()) && frames.len() < 512,
                    "Duplicate or excessive pictures"
                );
                frames.push(picture);
            }
            path.pop();
            continue;
        }
        let local = std::str::from_utf8(tag.local())?;
        let expected = match local {
            "wsDr" | "twoCellAnchor" | "from" | "to" | "col" | "row" | "colOff" | "rowOff"
            | "pic" | "nvPicPr" | "cNvPr" | "cNvPicPr" | "blipFill" | "spPr" | "clientData" => {
                DRAWING
            }
            "creationId" => "http://schemas.microsoft.com/office/drawing/2014/main",
            "useLocalDpi" | "hiddenFill" | "hiddenLine" => EXTENSION,
            _ => MAIN,
        };
        ensure!(
            namespaces.element(tag.name)?.as_deref() == Some(expected),
            "Unsupported picture namespace"
        );
        let mut attrs = attributes(tag.attrs)?;
        attrs.retain(|name, _| name != "xmlns" && !name.starts_with("xmlns:"));
        if attrs.contains_key("r:embed") {
            ensure!(
                namespaces.element(b"r:embed")?.as_deref() == Some(RELATIONSHIPS),
                "Foreign image relationship namespace"
            );
        }
        if attrs.contains_key("a14:legacySpreadsheetColorIndex") {
            ensure!(
                local == "srgbClr"
                    && namespaces
                        .element(b"a14:legacySpreadsheetColorIndex")?
                        .as_deref()
                        == Some(EXTENSION)
                    && namespaces.element(b"mc:Ignorable")?.as_deref()
                        == Some("http://schemas.openxmlformats.org/markup-compatibility/2006")
                    && attrs.get("mc:Ignorable").map(String::as_str) == Some("a14")
                    && attrs["a14:legacySpreadsheetColorIndex"]
                        .parse::<u8>()
                        .is_ok_and(|index| index <= 65),
                "Unsupported legacy picture color"
            );
            attrs.remove("a14:legacySpreadsheetColorIndex");
            attrs.remove("mc:Ignorable");
        }
        path.push(local.to_owned());
        if tag.depth == 0 {
            ensure!(
                !root_seen && local == "wsDr" && attrs.is_empty() && tag.kind == Kind::Start,
                "Expected one picture drawing root"
            );
            root_seen = true;
        } else {
            ensure!(
                tag.depth != 1 || (local == "twoCellAnchor" && tag.kind == Kind::Start),
                "Unsupported picture anchor"
            );
            let key = path.iter().skip(2).cloned().collect::<Vec<_>>().join("/");
            let text = if tag.kind == Kind::Start {
                let rest = &bytes[tag.end..];
                let end = rest
                    .iter()
                    .position(|byte| *byte == b'<')
                    .context("Unterminated picture element")?;
                std::str::from_utf8(&rest[..end])?.to_owned()
            } else {
                String::new()
            };
            nodes.entry(key).or_default().push(Node { attrs, text });
        }
        if tag.kind == Kind::Empty {
            path.pop();
        }
    }
    ensure!(
        root_seen && !frames.is_empty() && path.is_empty() && nodes.is_empty(),
        "Incomplete picture drawing"
    );
    Ok(frames)
}

#[cfg(test)]
mod tests {
    use super::*;
    const ACTUAL: &str = include_str!("fixtures/two-emf-pictures.xml");

    #[test]
    fn actual_two_emf_picture_frames_are_finite() -> Result<()> {
        let frames = read(ACTUAL.as_bytes())?;
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].name, "Picture 66");
        assert_eq!(frames[1].image_relationship, "rId2");
        assert_eq!(frames[0].geometry.left, 5.25);
        assert_eq!(frames[1].anchor_last_column, 13);
        Ok(())
    }

    #[test]
    fn effects_rotation_links_foreign_namespaces_and_duplicate_objects_reject() {
        for changed in [
            ACTUAL.replace("<a:xfrm>", "<a:xfrm rot=\"1\">"),
            ACTUAL.replace("<a:noFill/>", "<a:effectLst><a:outerShdw/></a:effectLst>"),
            ACTUAL.replace("r:embed=", "r:link="),
            ACTUAL.replace("<xdr:pic>", "<xdr:pic xmlns:xdr=\"foreign\">"),
            ACTUAL.replace("name=\"Picture 2\"", "name=\"Picture 66\""),
            ACTUAL.replace("cx=\"5800725\"", "cx=\"9007199254740993\""),
            ACTUAL.replace("<a:srcRect/>", "<a:srcRect l=\"100\"/>"),
            ACTUAL.replace("<a:ln><a:noFill/></a:ln>", "<a:ln/>"),
        ] {
            assert_ne!(changed, ACTUAL);
            assert!(read(changed.as_bytes()).is_err());
        }
    }

    #[test]
    #[ignore = "Requires MIXED_PICTURE_NOTE_WORKBOOK retained corpus input"]
    fn actual_package_closes_pictures_and_notes_independently() -> Result<()> {
        let path = std::env::var("MIXED_PICTURE_NOTE_WORKBOOK")?;
        for sheet in ["Summary", "Americas"] {
            let pictures = super::super::picture_frames(std::path::Path::new(&path), sheet)?;
            let notes =
                super::super::mixed_picture_note_frames(std::path::Path::new(&path), sheet)?;
            assert_eq!(pictures.len(), 2);
            assert_eq!(notes.len(), 1);
            assert!(super::super::note_frames(std::path::Path::new(&path), sheet).is_err());
        }
        Ok(())
    }
}

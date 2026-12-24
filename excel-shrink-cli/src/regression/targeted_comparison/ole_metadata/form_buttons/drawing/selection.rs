//! Close the observed chart/group/control-proxy templates, retaining all variable metadata.
//! Hidden DrawingML proxies are not native control visibility or capture coverage.
use super::{anchors_with_budget, key, Token, A, A14, A16, XDR};
use crate::regression::xml_views::Kind;
use anyhow::{ensure, Context, Result};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const TEMPLATE: &[u8] = include_bytes!("../../fixtures/raspberry-selection-drawing.xml");
const C: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

#[derive(Debug, Serialize)]
pub(in crate::regression::targeted_comparison) struct Object {
    pub shape_id: u32,
    pub name: String,
    pub kind: String,
    pub hidden_proxy: bool,
    pub parent_shape_id: Option<u32>,
    pub creation_id: String,
    pub description: Option<String>,
    pub captions: Vec<String>,
    pub transform: BTreeMap<String, i64>,
    pub chart_relationship: Option<String>,
}

#[derive(Debug, Serialize)]
pub(in crate::regression::targeted_comparison) struct Anchor {
    pub from: [u32; 4],
    pub to: [u32; 4],
    pub objects: Vec<Object>,
}

pub(in crate::regression::targeted_comparison::ole_metadata) fn read(
    bytes: &[u8],
) -> Result<Vec<Anchor>> {
    let templates = anchors_with_budget(TEMPLATE, 512)?
        .into_iter()
        .map(normalize)
        .collect::<Result<Vec<_>>>()?;
    let mut ids = BTreeSet::new();
    let mut names = BTreeSet::new();
    let mut creation_ids = BTreeSet::new();
    anchors_with_budget(bytes, 512)?
        .into_iter()
        .map(|tokens| {
            let (anchor, normalized) = normalize(tokens)?;
            ensure!(
                templates
                    .iter()
                    .any(|(_, expected)| *expected == normalized),
                "Drawing is outside the closed selection-control composition"
            );
            for object in &anchor.objects {
                ensure!(
                    ids.insert(object.shape_id)
                        && names.insert(object.name.clone())
                        && creation_ids.insert(uuid::Uuid::parse_str(&object.creation_id)?),
                    "Ambiguous selection drawing identities"
                );
            }
            Ok(anchor)
        })
        .collect()
}

fn normalize(mut tokens: Vec<Token>) -> Result<(Anchor, Vec<Token>)> {
    let mut objects = Vec::<Object>::new();
    let mut owners = Vec::<(usize, usize)>::new();
    let mut endpoint = None;
    let mut coordinates = [[None; 4]; 2];
    for token in &mut tokens {
        let class = if token.name == key(XDR, "grpSp") {
            Some("group")
        } else if token.name == key(XDR, "sp") {
            Some("control_proxy")
        } else if token.name == key(XDR, "graphicFrame") {
            Some("chart")
        } else {
            None
        };
        if token.kind == Kind::End {
            if class.is_some() {
                let (depth, _) = owners.pop().context("Drawing object end without start")?;
                ensure!(depth == token.depth, "Unbalanced drawing object");
            }
            if token.name == key(XDR, "from") || token.name == key(XDR, "to") {
                endpoint = None;
            }
            ensure!(token.text.trim().is_empty(), "Unexpected drawing end text");
            token.text.clear();
            continue;
        }
        if let Some(class) = class {
            ensure!(
                token.kind == Kind::Start && owners.len() <= 8 && objects.len() < 64,
                "Invalid or excessive selection drawing objects"
            );
            let parent_shape_id = owners.last().map(|(_, index)| objects[*index].shape_id);
            objects.push(Object {
                shape_id: 0,
                name: String::new(),
                kind: class.into(),
                hidden_proxy: false,
                parent_shape_id,
                creation_id: String::new(),
                description: None,
                captions: Vec::new(),
                transform: BTreeMap::new(),
                chart_relationship: None,
            });
            owners.push((token.depth, objects.len() - 1));
        }
        if token.name == key(XDR, "from") {
            endpoint = Some(0);
        }
        if token.name == key(XDR, "to") {
            endpoint = Some(1);
        }
        if let Some(axis) = ["col", "colOff", "row", "rowOff"]
            .iter()
            .position(|axis| token.name == key(XDR, axis))
        {
            let side = endpoint.context("Selection coordinate outside anchor")?;
            let value = token.text.trim().parse::<u32>()?;
            let maximum = match axis {
                0 => 16_383,
                2 => 1_048_575,
                _ => 1_000_000_000,
            };
            ensure!(
                value <= maximum && coordinates[side][axis].replace(value).is_none(),
                "Invalid or duplicate selection anchor coordinate"
            );
            token.text = "0".into();
            continue;
        }
        if let Some((_, index)) = owners.last().copied() {
            let object = &mut objects[index];
            if token.name == key(XDR, "cNvPr") {
                ensure!(object.shape_id == 0, "Repeated selection object identity");
                object.shape_id = token
                    .attrs
                    .get("id")
                    .context("Missing selection shape ID")?
                    .parse()?;
                object.name = token
                    .attrs
                    .get("name")
                    .context("Missing selection shape name")?
                    .clone();
                ensure!(
                    object.shape_id > 0 && !object.name.is_empty() && object.name.len() <= 256,
                    "Invalid selection object identity"
                );
                object.hidden_proxy = token.attrs.get("hidden").map(String::as_str) == Some("1");
                object.description = token.attrs.get("descr").cloned();
                token.attrs.insert("id".into(), "ID".into());
                token.attrs.insert("name".into(), "NAME".into());
                if let Some(description) = token.attrs.get_mut("descr") {
                    ensure!(description.len() <= 2048, "Excessive shape description");
                    *description = "DESCRIPTION".into();
                }
            } else if token.name == key(A16, "creationId") {
                let id = token
                    .attrs
                    .get("id")
                    .context("Missing selection creation ID")?;
                ensure!(
                    object.creation_id.is_empty() && uuid::Uuid::parse_str(id).is_ok(),
                    "Invalid or repeated selection creation ID"
                );
                object.creation_id = id.clone();
                token.attrs.insert("id".into(), "GUID".into());
            } else if token.name == key(A14, "compatExt") {
                ensure!(
                    object.shape_id > 0
                        && token.attrs.get("spid") == Some(&format!("_x0000_s{}", object.shape_id)),
                    "Control proxy and VML identities differ"
                );
                token.attrs.insert("spid".into(), "VML-ID".into());
            } else if token.name == key(C, "chart") {
                let link = token
                    .attrs
                    .get(&key(R, "id"))
                    .context("Missing chart relationship")?
                    .clone();
                ensure!(
                    !link.is_empty()
                        && link.len() <= 128
                        && object.chart_relationship.replace(link).is_none(),
                    "Invalid or repeated chart relationship"
                );
                token.attrs.insert(key(R, "id"), "CHART-LINK".into());
            } else if token.name == key(A, "t") {
                let caption = super::super::super::decode_attr(token.text.as_bytes())?;
                ensure!(
                    !caption.is_empty() && caption.len() <= 2048,
                    "Invalid selection caption"
                );
                object.captions.push(caption);
                token.text = "CAPTION".into();
                continue;
            } else {
                normalize_transform(token, object)?;
            }
        }
        ensure!(
            token.text.trim().is_empty(),
            "Unexpected selection drawing text"
        );
        token.text.clear();
    }
    ensure!(
        owners.is_empty() && !objects.is_empty(),
        "Incomplete selection drawing objects"
    );
    for object in &objects {
        if object.kind == "group" {
            for axis in ["ext.cx", "ext.cy", "chExt.cx", "chExt.cy"] {
                ensure!(
                    *object.transform.get(axis).context("Missing group extent")? > 0,
                    "Singular selection group transform"
                );
            }
        }
        ensure!(
            object.shape_id > 0 && !object.creation_id.is_empty(),
            "Incomplete selection drawing identity"
        );
        ensure!(
            (object.kind == "chart") == object.chart_relationship.is_some(),
            "Unmatched chart object relationship"
        );
    }
    let mut endpoints = [[0; 4]; 2];
    for side in 0..2 {
        for axis in 0..4 {
            endpoints[side][axis] =
                coordinates[side][axis].context("Missing selection anchor coordinate")?;
        }
    }
    ensure!(
        (endpoints[0][0], endpoints[0][1]) <= (endpoints[1][0], endpoints[1][1])
            && (endpoints[0][2], endpoints[0][3]) <= (endpoints[1][2], endpoints[1][3]),
        "Reversed selection anchor"
    );
    Ok((
        Anchor {
            from: endpoints[0],
            to: endpoints[1],
            objects,
        },
        tokens,
    ))
}

fn normalize_transform(token: &mut Token, object: &mut Object) -> Result<()> {
    let local = token.name.rsplit('}').next().unwrap_or("");
    let axes: &[&str] = if token.name == key(A, "off") || token.name == key(A, "chOff") {
        &["x", "y"]
    } else if (token.name == key(A, "ext") || token.name == key(A, "chExt"))
        && token.attrs.contains_key("cx")
    {
        &["cx", "cy"]
    } else {
        return Ok(());
    };
    ensure!(
        token.attrs.len() == 2,
        "Unknown selection transform attribute"
    );
    for axis in axes {
        let value = token
            .attrs
            .get(*axis)
            .context("Missing selection transform coordinate")?
            .parse::<i64>()?;
        ensure!(
            (0..=1_000_000_000_000).contains(&value),
            "Selection transform coordinate exceeds budget"
        );
        ensure!(
            object
                .transform
                .insert(format!("{local}.{axis}"), value)
                .is_none(),
            "Repeated selection transform coordinate"
        );
        token.attrs.insert((*axis).into(), "0".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actual_chart_group_control_composition_retains_all_identities() -> Result<()> {
        let anchors = read(TEMPLATE)?;
        assert_eq!(anchors.len(), 18);
        let objects: Vec<_> = anchors.iter().flat_map(|anchor| &anchor.objects).collect();
        assert_eq!(objects.len(), 28);
        for (kind, expected) in [("chart", 7), ("group", 3), ("control_proxy", 18)] {
            assert_eq!(
                objects.iter().filter(|object| object.kind == kind).count(),
                expected
            );
        }
        let canada = objects
            .iter()
            .find(|object| object.shape_id == 1029)
            .unwrap();
        assert_eq!(canada.parent_shape_id, Some(3));
        assert_eq!(canada.captions, ["Canada"]);
        assert!(canada.hidden_proxy);
        Ok(())
    }

    #[test]
    fn unknown_effects_actions_identity_aliases_and_rotations_remain_errors() {
        let source = std::str::from_utf8(TEMPLATE).unwrap();
        for altered in [
            source.replace("macro=\"\"", "macro=\"Run\""),
            source.replace("<a:xfrm>", "<a:xfrm rot=\"5400000\">"),
            source.replace("<a:prstGeom", "<a:effectLst/><a:prstGeom"),
            source.replace("id=\"1031\"", "id=\"1029\""),
            source.replace("hidden=\"1\"", "hidden=\"0\""),
            source.replace("<a:chExt cx=\"4434055\"", "<a:chExt cx=\"0\""),
        ] {
            assert_ne!(altered, source);
            assert!(read(altered.as_bytes()).is_err());
        }
    }
}

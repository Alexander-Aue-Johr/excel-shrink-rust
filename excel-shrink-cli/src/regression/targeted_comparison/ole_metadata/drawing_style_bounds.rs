//! Resolve only closed theme strokes and demonstrably empty effect styles.
//!
//! This catalogue does not qualify a drawing or authorize capture omission.
//! Package closure, explicit shape overrides, transforms, native correspondence
//! and padded containment remain the caller's independent obligations.

use super::{attributes, namespaces::Namespaces};
use crate::regression::{
    streaming_xml::{self, Event},
    xml_views::Kind,
};
use anyhow::{ensure, Context, Result};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const DRAWING: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const MAX_BYTES: usize = 1024 * 1024;
const MAX_NODES: usize = 10_000;
const MAX_STYLES: usize = 32;
const MAX_STROKE_EMUS: u64 = 76_200;
const MAX_MITER_LIMIT: u32 = 800_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub(super) struct LineBounds {
    pub width_emus: u64,
    pub miter_limit_per_100000: u32,
}

#[derive(Debug, Serialize)]
pub(super) struct ThemeBounds {
    lines: BTreeMap<u32, Option<LineBounds>>,
    empty_effects: BTreeSet<u32>,
}

impl ThemeBounds {
    pub fn line_bounds(&self, index: u32) -> Result<LineBounds> {
        self.lines
            .get(&index)
            .copied()
            .flatten()
            .context("Referenced theme line style is not closed")
    }

    pub fn effect_is_empty(&self, index: u32) -> bool {
        index == 0 || self.empty_effects.contains(&index)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Family {
    Line,
    Effect,
}

type Nodes = BTreeMap<String, BTreeMap<String, String>>;

struct Style {
    family: Family,
    index: u32,
    nodes: Nodes,
    supported: bool,
}

pub(super) fn read(bytes: &[u8]) -> Result<ThemeBounds> {
    ensure!(bytes.len() <= MAX_BYTES, "Theme style byte budget exceeded");
    super::super::shared_string_append::require_known_processing_instructions(bytes)?;
    let mut namespaces = Namespaces::default();
    let mut path = Vec::new();
    let mut standard_path = Vec::new();
    let mut lists = BTreeSet::new();
    let mut ancestors = BTreeSet::new();
    let mut active = None;
    let mut current: Option<Style> = None;
    let mut counts = [0_usize; 2];
    let mut nodes_seen = 0;
    let mut root_seen = false;
    let mut catalogue = ThemeBounds {
        lines: BTreeMap::new(),
        empty_effects: BTreeSet::new(),
    };

    streaming_xml::scan(bytes, |event| {
        let Event::Tag(tag) = event else {
            if active.is_some() {
                let text = match event {
                    Event::Text(text) | Event::Cdata(text) => text,
                    Event::Tag(_) => unreachable!(),
                };
                ensure!(
                    text.iter().all(u8::is_ascii_whitespace),
                    "Text inside a theme style"
                );
            }
            return Ok(());
        };
        namespaces.observe(tag)?;
        if tag.kind == Kind::End {
            finish_at_depth(tag.depth, &mut current, &mut active, &mut catalogue)?;
            path.pop();
            standard_path.pop();
            return Ok(());
        }
        nodes_seen += 1;
        ensure!(
            nodes_seen <= MAX_NODES && path.len() < 64,
            "Theme style node/depth budget exceeded"
        );
        let local = std::str::from_utf8(tag.local())?.to_owned();
        path.push(local.clone());
        standard_path.push(namespaces.element(tag.name)?.as_deref() == Some(DRAWING));
        if tag.depth == 0 {
            ensure!(
                !root_seen && local == "theme" && standard_path[0],
                "Expected one DrawingML theme"
            );
            root_seen = true;
        }
        if (tag.depth == 1 && local == "themeElements")
            || (tag.depth == 2 && path[1] == "themeElements" && local == "fmtScheme")
        {
            ensure!(
                standard_path.iter().all(|value| *value) && ancestors.insert(local.clone()),
                "Foreign or duplicate theme-style ancestor"
            );
        }
        let list = match path
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .as_slice()
        {
            ["theme", "themeElements", "fmtScheme", "lnStyleLst"] => Some(Family::Line),
            ["theme", "themeElements", "fmtScheme", "effectStyleLst"] => Some(Family::Effect),
            _ => None,
        };
        if let Some(family) = list {
            ensure!(
                standard_path.iter().all(|value| *value),
                "Foreign theme style-list namespace"
            );
            let attrs = data_attributes(tag.attrs)?;
            ensure!(
                attrs.is_empty() && lists.insert(local.clone()),
                "Unknown or duplicate theme style list"
            );
            active = Some(family);
        }
        if let Some(family) = active {
            if tag.depth == 4 {
                let expected = if family == Family::Line {
                    "ln"
                } else {
                    "effectStyle"
                };
                ensure!(
                    local == expected && current.is_none(),
                    "Unknown theme style entry"
                );
                let slot = usize::from(family == Family::Effect);
                counts[slot] += 1;
                ensure!(
                    counts[slot] <= MAX_STYLES,
                    "Theme style count budget exceeded"
                );
                current = Some(Style {
                    family,
                    index: counts[slot] as u32,
                    nodes: BTreeMap::new(),
                    supported: true,
                });
            }
            if let Some(style) = &mut current {
                style.supported &= standard_path.last() == Some(&true);
                let relative = path[4..].join("/");
                let previous = style.nodes.insert(relative, data_attributes(tag.attrs)?);
                style.supported &= previous.is_none();
            }
        }
        if tag.kind == Kind::Empty {
            finish_at_depth(tag.depth, &mut current, &mut active, &mut catalogue)?;
            path.pop();
            standard_path.pop();
        }
        Ok(())
    })?;
    ensure!(
        root_seen && path.is_empty() && current.is_none() && active.is_none(),
        "Incomplete theme styles"
    );
    ensure!(
        lists.len() == 2 && counts.iter().all(|count| *count > 0),
        "Missing theme style lists"
    );
    Ok(catalogue)
}

fn data_attributes(bytes: &[u8]) -> Result<BTreeMap<String, String>> {
    let mut attrs = attributes(bytes)?;
    attrs.retain(|name, _| name != "xmlns" && !name.starts_with("xmlns:"));
    Ok(attrs)
}

fn finish_at_depth(
    depth: usize,
    current: &mut Option<Style>,
    active: &mut Option<Family>,
    catalogue: &mut ThemeBounds,
) -> Result<()> {
    if depth == 4 {
        if let Some(style) = current.take() {
            match style.family {
                Family::Line => {
                    catalogue.lines.insert(style.index, closed_line(&style));
                }
                Family::Effect => {
                    if style.supported
                        && style.nodes.len() == 2
                        && exact(&style.nodes, "effectStyle", &[])
                        && exact(&style.nodes, "effectStyle/effectLst", &[])
                    {
                        catalogue.empty_effects.insert(style.index);
                    }
                }
            }
        }
    }
    if depth == 3 {
        ensure!(current.is_none(), "Unclosed theme style entry");
        *active = None;
    }
    Ok(())
}

fn exact(nodes: &Nodes, path: &str, expected: &[(&str, &str)]) -> bool {
    nodes.get(path).is_some_and(|attrs| {
        attrs.len() == expected.len()
            && expected
                .iter()
                .all(|(name, value)| attrs.get(*name).map(String::as_str) == Some(*value))
    })
}

fn closed_line(style: &Style) -> Option<LineBounds> {
    if !style.supported
        || style.nodes.len() != 5
        || !exact(&style.nodes, "ln/solidFill", &[])
        || !exact(&style.nodes, "ln/solidFill/schemeClr", &[("val", "phClr")])
        || !exact(&style.nodes, "ln/prstDash", &[("val", "solid")])
    {
        return None;
    }
    let line = style.nodes.get("ln")?;
    if line.len() != 4
        || line.get("cap")?.as_str() != "flat"
        || line.get("cmpd")?.as_str() != "sng"
        || line.get("algn")?.as_str() != "ctr"
    {
        return None;
    }
    let width_emus = line.get("w")?.parse().ok()?;
    let miter = style.nodes.get("ln/miter")?;
    if miter.len() != 1 {
        return None;
    }
    let miter_limit_per_100000 = miter.get("lim")?.parse().ok()?;
    (width_emus > 0
        && width_emus <= MAX_STROKE_EMUS
        && miter_limit_per_100000 > 0
        && miter_limit_per_100000 <= MAX_MITER_LIMIT)
        .then_some(LineBounds {
            width_emus,
            miter_limit_per_100000,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theme() -> String {
        let lines: String = [6350, 12700, 19050].into_iter().map(|width| format!(
            r#"<a:ln w="{width}" cap="flat" cmpd="sng" algn="ctr"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:prstDash val="solid"/><a:miter lim="800000"/></a:ln>"#
        )).collect();
        format!(
            r#"<a:theme xmlns:a="{DRAWING}"><a:themeElements><a:fmtScheme>
            <a:lnStyleLst>{lines}</a:lnStyleLst><a:effectStyleLst>
                <a:effectStyle><a:effectLst/></a:effectStyle>
                <a:effectStyle><a:effectLst/></a:effectStyle>
                <a:effectStyle><a:effectLst><a:outerShdw blurRad="57150"/></a:effectLst></a:effectStyle>
            </a:effectStyleLst></a:fmtScheme></a:themeElements></a:theme>"#
        )
    }

    #[test]
    fn resolves_only_closed_strokes_and_empty_effect_entries() -> Result<()> {
        let bounds = read(theme().as_bytes())?;
        for (index, width) in [(1, 6350), (2, 12700), (3, 19050)] {
            assert_eq!(
                bounds.line_bounds(index)?,
                LineBounds {
                    width_emus: width,
                    miter_limit_per_100000: 800_000,
                }
            );
        }
        assert!(bounds.line_bounds(0).is_err());
        assert!(bounds.line_bounds(4).is_err());
        assert!(
            bounds.effect_is_empty(0) && bounds.effect_is_empty(1) && bounds.effect_is_empty(2)
        );
        assert!(!bounds.effect_is_empty(3) && !bounds.effect_is_empty(4));
        Ok(())
    }

    #[test]
    fn unfamiliar_strokes_remain_unavailable() -> Result<()> {
        for (before, after) in [
            ("w=\"6350\"", "w=\"0\""),
            ("w=\"6350\"", "w=\"999999\""),
            ("cap=\"flat\"", "cap=\"rnd\""),
            ("cmpd=\"sng\"", "cmpd=\"dbl\""),
            ("algn=\"ctr\"", "algn=\"in\""),
            ("val=\"solid\"", "val=\"dash\""),
            ("lim=\"800000\"", "lim=\"999999\""),
            ("val=\"phClr\"", "val=\"accent1\""),
            ("w=\"6350\"", "w=\"6350\" future=\"1\""),
        ] {
            assert!(
                read(theme().replace(before, after).as_bytes())?
                    .line_bounds(1)
                    .is_err(),
                "{after}"
            );
        }
        Ok(())
    }

    #[test]
    fn effects_and_unknown_namespaces_cannot_acquire_empty_status() -> Result<()> {
        let effect = theme().replacen(
            "<a:effectLst/>",
            "<a:effectLst><a:glow rad=\"1\"/></a:effectLst>",
            1,
        );
        assert!(!read(effect.as_bytes())?.effect_is_empty(1));
        let foreign = theme().replacen("<a:schemeClr ", "<a:schemeClr xmlns:a=\"urn:foreign\" ", 1);
        assert!(read(foreign.as_bytes())?.line_bounds(1).is_err());
        assert!(read(theme().replace(DRAWING, "urn:foreign").as_bytes()).is_err());
        assert!(read(
            theme()
                .replace("<a:lnStyleLst>", "<a:lnStyleLst/><a:lnStyleLst>")
                .as_bytes()
        )
        .is_err());
        assert!(read(
            theme()
                .replace("<a:lnStyleLst>", "<a:lnStyleLst>unexpected")
                .as_bytes()
        )
        .is_err());
        Ok(())
    }

    #[test]
    fn style_lists_cannot_be_combined_from_distinct_format_schemes() {
        let split_scheme = theme().replace(
            "</a:lnStyleLst>",
            "</a:lnStyleLst></a:fmtScheme><a:fmtScheme>",
        );
        assert!(read(split_scheme.as_bytes()).is_err());
        let split_elements = theme().replace(
            "</a:lnStyleLst>",
            "</a:lnStyleLst></a:fmtScheme></a:themeElements><a:themeElements><a:fmtScheme>",
        );
        assert!(read(split_elements.as_bytes()).is_err());
    }
}

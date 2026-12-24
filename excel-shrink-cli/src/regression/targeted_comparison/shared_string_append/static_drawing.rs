//! Close the cell-value dependency of an unchanged, unlinked shape tree.
//!
//! This is not a geometry-equivalence proof. The caller must independently bind
//! identical drawing bytes, unchanged theme/style dependencies and no drawing
//! relationships. Unknown objects, fields, links and extension owners reject.

use super::super::ole_metadata::namespaces::Namespaces;
use crate::regression::{
    streaming_xml::{self, Event},
    xml_views::{Attributes, Kind, Tag},
};
use anyhow::{ensure, Context, Result};
use std::collections::BTreeSet;

const XDR: &str = "http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing";
const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const A14: &str = "http://schemas.microsoft.com/office/drawing/2010/main";
const A16: &str = "http://schemas.microsoft.com/office/drawing/2014/main";
const MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";

struct Node {
    namespace: String,
    name: String,
    extension_uri: Option<String>,
}

/// No XML element in this closed grammar reads a cell or invokes an action.
pub(super) fn inspect(bytes: &[u8]) -> Result<u64> {
    super::require_known_processing_instructions(bytes)?;
    ensure!(
        bytes.len() <= 8 * 1024 * 1024,
        "Static drawing exceeds budget"
    );
    let mut namespaces = Namespaces::default();
    let mut stack: Vec<Node> = Vec::new();
    let mut shapes = 0;
    let mut nodes = 0;
    streaming_xml::scan(bytes, |event| {
        let Event::Tag(tag) = event else {
            return Ok(());
        };
        namespaces.observe(tag)?;
        if tag.kind == Kind::End {
            ensure!(stack.len() == tag.depth + 1, "Invalid static drawing stack");
            stack.pop();
            return Ok(());
        }
        nodes += 1;
        ensure!(nodes <= 100_000, "Static drawing node budget exceeded");
        ensure!(stack.len() == tag.depth, "Invalid static drawing depth");
        let namespace = namespaces
            .element(tag.name)?
            .context("Unbound drawing namespace")?;
        let local = std::str::from_utf8(tag.local())?;
        let parent = stack
            .last()
            .map(|node| (node.namespace.as_str(), node.name.as_str()));
        let allowed = attributes_for(parent, &namespace, local)?;
        validate_attributes(tag, &namespaces, allowed)?;
        if namespace == A && local == "gd" {
            let formula = tag
                .attr(b"fmla")?
                .context("Shape adjustment formula required")?;
            let literal = formula
                .strip_prefix(b"val ")
                .context("Nonliteral shape adjustment")?;
            let _: i64 = std::str::from_utf8(literal)?
                .parse()
                .context("Shape adjustment must be a literal integer")?;
        }
        if local == "sp" && namespace == XDR {
            shapes += 1;
        }
        if namespace == A && local == "ext" && parent == Some((A, "extLst")) {
            let uri = tag
                .attr(b"uri")?
                .context("Drawing extension URI required")?;
            ensure!(
                matches!(
                    uri,
                    b"{FF2B5EF4-FFF2-40B4-BE49-F238E27FC236}"
                        | b"{91240B29-F687-4F45-9708-019B960494DF}"
                        | b"{63B3BB69-23CF-44E3-9099-C40C66FF867C}"
                        | b"{53640926-AAD7-44D8-BBD7-CCE9431645EC}"
                ),
                "Unknown drawing extension URI"
            );
        }
        if matches!(namespace.as_str(), A14 | A16) {
            validate_extension_owner(stack.last().context("Extension owner required")?, local)?;
        }
        if tag.kind == Kind::Start {
            stack.push(Node {
                namespace,
                name: local.to_owned(),
                extension_uri: if local == "ext" {
                    tag.attr(b"uri")?
                        .map(|uri| String::from_utf8(uri.to_vec()))
                        .transpose()?
                } else {
                    None
                },
            });
        }
        Ok(())
    })?;
    ensure!(nodes > 0 && stack.is_empty(), "Incomplete static drawing");
    Ok(shapes)
}

fn attributes_for<'a>(
    parent: Option<(&str, &str)>,
    namespace: &str,
    name: &str,
) -> Result<&'a [&'a str]> {
    let allowed: &[&str] = match (parent, namespace, name) {
        (None, XDR, "wsDr") => &[],
        (Some((XDR, "wsDr")), XDR, "twoCellAnchor") => &["editAs"],
        (Some((MC, "Choice" | "Fallback")), XDR, "twoCellAnchor") => &["editAs"],
        (Some((XDR, "wsDr")), MC, "AlternateContent") => &[],
        (Some((MC, "AlternateContent")), MC, "Choice") => &["Requires"],
        (Some((MC, "AlternateContent")), MC, "Fallback") => &[],
        (Some((XDR, "twoCellAnchor")), XDR, "from" | "to") => &[],
        (Some((XDR, "from" | "to")), XDR, "col" | "colOff" | "row" | "rowOff") => &[],
        (Some((XDR, "twoCellAnchor")), XDR, "sp") => &["macro", "textlink"],
        (Some((XDR, "twoCellAnchor")), XDR, "clientData") => &["fPrintsWithSheet"],
        (Some((XDR, "sp")), XDR, "nvSpPr" | "txBody") => &[],
        (Some((XDR, "sp")), XDR, "spPr") => &["bwMode"],
        (Some((XDR, "nvSpPr")), XDR, "cNvPr") => &["id", "name", "hidden"],
        (Some((XDR, "nvSpPr")), XDR, "cNvSpPr") => &["txBox"],
        (Some((XDR, "cNvSpPr")), A, "spLocks") => &["noChangeArrowheads"],
        (Some((XDR, "cNvPr" | "spPr")), A, "extLst") => &[],
        (Some((A, "extLst")), A, "ext") => &["uri"],
        (Some((A, "ext")), A16, "creationId") => &["id"],
        (Some((A, "ext")), A14, "compatExt") => &["spid"],
        (Some((A, "ext")), A14, "hiddenLine") => &["w"],
        (Some((A, "ext")), A14, "shadowObscured") => &["val"],
        (Some((XDR, "spPr")), A, "xfrm" | "effectLst" | "ln" | "solidFill" | "noFill") => &[],
        (Some((XDR, "spPr")), A, "prstGeom") => &["prst"],
        (Some((A, "xfrm")), A, "off") => &["x", "y"],
        (Some((A, "xfrm")), A, "ext") => &["cx", "cy"],
        (Some((A, "prstGeom")), A, "avLst") => &[],
        (Some((A, "avLst")), A, "gd") => &["name", "fmla"],
        (Some((A, "effectLst")), A, "outerShdw") => &["algn", "dir", "dist", "rotWithShape"],
        (Some((A, "outerShdw" | "solidFill")), A, "srgbClr") => &["val"],
        (Some((A, "ln")), A, "noFill") => &[],
        (
            Some((A14, "hiddenLine")),
            A,
            "noFill" | "solidFill" | "round" | "headEnd" | "tailEnd",
        ) => &[],
        (Some((A14, "hiddenLine")), A, "miter") => &["lim"],
        (Some((XDR, "txBody")), A, "bodyPr") => &[
            "anchor",
            "bIns",
            "lIns",
            "rIns",
            "tIns",
            "upright",
            "vertOverflow",
            "wrap",
        ],
        (Some((XDR, "txBody")), A, "lstStyle" | "p") => &[],
        (Some((A, "p")), A, "pPr") => &["algn", "rtl"],
        (Some((A, "p")), A, "r") => &[],
        (Some((A, "pPr")), A, "defRPr") => &["sz"],
        (Some((A, "r")), A, "rPr") => &["b", "baseline", "i", "lang", "strike", "sz", "u"],
        (Some((A, "r")), A, "t") => &[],
        (Some((A, "rPr")), A, "cs" | "latin") => &["typeface"],
        (Some((A, "rPr")), A, "solidFill") => &[],
        _ => anyhow::bail!("Unsupported static drawing child {namespace}:{name} under {parent:?}"),
    };
    Ok(allowed)
}

fn validate_attributes(tag: Tag<'_>, namespaces: &Namespaces, allowed: &[&str]) -> Result<()> {
    let mut seen = BTreeSet::new();
    for attribute in Attributes::new(tag.attrs) {
        let (key, value) = attribute?;
        ensure!(seen.insert(key), "Duplicate drawing attribute");
        if key == b"xmlns" || key.starts_with(b"xmlns:") {
            continue;
        }
        if key.contains(&b':') {
            let ns = namespaces
                .element(key)?
                .context("Unbound drawing attribute namespace")?;
            let local = key.split(|byte| *byte == b':').last().unwrap();
            ensure!(
                tag.local() == b"srgbClr"
                    && ((ns == A14 && local == b"legacySpreadsheetColorIndex")
                        || (ns == MC && local == b"Ignorable")),
                "Unsupported namespaced drawing attribute"
            );
            continue;
        }
        ensure!(
            allowed.iter().any(|name| name.as_bytes() == key),
            "Unsupported drawing attribute"
        );
        if matches!(key, b"macro" | b"textlink") {
            ensure!(
                value.is_empty(),
                "Linked or actionable drawing is not static"
            );
        }
    }
    Ok(())
}

fn validate_extension_owner(parent: &Node, name: &str) -> Result<()> {
    ensure!(
        parent.namespace == A && parent.name == "ext",
        "Invalid extension parent"
    );
    let expected = match name {
        "creationId" => "{FF2B5EF4-FFF2-40B4-BE49-F238E27FC236}",
        "hiddenLine" => "{91240B29-F687-4F45-9708-019B960494DF}",
        "compatExt" => "{63B3BB69-23CF-44E3-9099-C40C66FF867C}",
        "shadowObscured" => "{53640926-AAD7-44D8-BBD7-CCE9431645EC}",
        _ => anyhow::bail!("Unknown static drawing extension"),
    };
    ensure!(
        parent.extension_uri.as_deref() == Some(expected),
        "Wrong extension URI owner"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<x:wsDr xmlns:x="http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><x:twoCellAnchor><x:sp macro="" textlink=""><x:nvSpPr><x:cNvPr id="1" name="Label"/><x:cNvSpPr/></x:nvSpPr><x:spPr/><x:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr/><a:t>Fixed text</a:t></a:r></a:p></x:txBody></x:sp><x:clientData/></x:twoCellAnchor></x:wsDr>"#;

    #[test]
    fn accepts_literal_unlinked_text_shapes() -> Result<()> {
        assert_eq!(inspect(XML.as_bytes())?, 1);
        Ok(())
    }

    #[test]
    fn shape_adjustments_are_literal_integers_not_unresolved_formula_sources() -> Result<()> {
        let xml = XML.replace("<x:spPr/>", r#"<x:spPr><a:prstGeom prst="roundRect"><a:avLst><a:gd name="adj" fmla="val 16667"/></a:avLst></a:prstGeom></x:spPr>"#);
        assert_eq!(inspect(xml.as_bytes())?, 1);
        for formula in [
            "val A1",
            "val Sheet1!A1",
            "*/ h 2 3",
            "val 1 2",
            "val 9223372036854775808",
            "unknown 1",
        ] {
            assert!(
                inspect(xml.replace("val 16667", formula).as_bytes()).is_err(),
                "{formula}"
            );
        }
        Ok(())
    }

    #[test]
    fn rejects_cell_links_actions_fields_foreign_nodes_and_unknown_metadata() {
        for xml in [
            XML.replace("textlink=\"\"", "textlink=\"Sheet1!A1\""),
            XML.replace("macro=\"\"", "macro=\"Run\""),
            XML.replace("<a:t>Fixed text</a:t>", "<a:fld id=\"x\"/>"),
            XML.replace("<x:spPr/>", "<x:spPr unknown=\"1\"/>"),
            XML.replace("<x:spPr/>", "<x:spPr><a:blip/></x:spPr>"),
            XML.replace("<a:rPr/>", "<a:rPr><a:hlinkClick/></a:rPr>"),
            XML.replace("<a:bodyPr/>", "<a:bodyPr xmlns:a=\"urn:foreign\"/>"),
            XML.replace("<x:spPr/>", "<a:spPr/>"),
            XML.replace(
                "<x:spPr/>",
                "<x:spPr><a:extLst><a:ext uri=\"unknown\"/></a:extLst></x:spPr>",
            ),
        ] {
            assert!(inspect(xml.as_bytes()).is_err(), "{xml}");
        }
    }

    #[test]
    #[ignore = "requires hash-bound saved native inputs supplied by the experiment runner"]
    fn recorded_drawings_are_identical_closed_static_shapes() -> Result<()> {
        let before = std::env::var("DELTASIEVE_SST_APPEND_REAL_BEFORE")?;
        let after = std::env::var("DELTASIEVE_SST_APPEND_REAL_AFTER")?;
        let mut before = zip::ZipArchive::new(std::fs::File::open(before)?)?;
        let mut after = zip::ZipArchive::new(std::fs::File::open(after)?)?;
        let names: Vec<_> = before
            .file_names()
            .filter(|name| name.starts_with("xl/drawings/drawing") && name.ends_with(".xml"))
            .map(str::to_owned)
            .collect();
        assert_eq!(names.len(), 26);
        for name in names {
            let relationship = name.replace("xl/drawings/", "xl/drawings/_rels/") + ".rels";
            ensure!(
                !before.file_names().any(|name| name == relationship),
                "Drawing relationships remain open"
            );
            ensure!(
                !after.file_names().any(|name| name == relationship),
                "Drawing relationships remain open"
            );
            let mut buffers = Vec::new();
            for archive in [&mut before, &mut after] {
                use std::io::Read;
                let part = archive.by_name(&name)?;
                ensure!(part.size() <= 8 * 1024 * 1024, "Drawing exceeds budget");
                let mut bytes = Vec::new();
                part.take(8 * 1024 * 1024 + 1).read_to_end(&mut bytes)?;
                buffers.push(bytes);
            }
            ensure!(buffers[0] == buffers[1], "Drawing payload changed");
            inspect(&buffers[0]).with_context(|| format!("Inspecting {name}"))?;
        }
        Ok(())
    }
}

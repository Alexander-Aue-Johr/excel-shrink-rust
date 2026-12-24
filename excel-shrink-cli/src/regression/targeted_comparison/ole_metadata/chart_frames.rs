//! Close chart-only drawing frames with an explicitly unpainted outer stroke
//! and empty chart-area effects. Native census and containment are separate gates.
use super::{
    attributes, mixed_static_package::relationships as read_relationships, namespaces::Namespaces,
    Relationship,
};
use crate::regression::{
    office_plan::formula_worksheet_parts,
    streaming_xml::{self, Event},
    xml_views::{Kind, Reader},
};
use anyhow::{ensure, Context, Result};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::Read,
    path::Path,
};
use zip::ZipArchive;

const SHEET: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const XDR: &str = "http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing";
const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const CHART: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
const OFFICE_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PACKAGE_REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const A16: &str = "http://schemas.microsoft.com/office/drawing/2014/main";
const MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";
const CHART14: &str = "http://schemas.microsoft.com/office/drawing/2007/8/2/chart";
const CREATION_ID: &str = "{FF2B5EF4-FFF2-40B4-BE49-F238E27FC236}";
const MAX_FRAMES: usize = 64;

#[derive(Debug, Serialize)]
pub(in crate::regression::targeted_comparison) struct Frame {
    pub name: String,
    pub shape_id: u32,
    pub chart_part: String,
    pub anchor_last_row: u32,
    pub anchor_last_column: u32,
}

struct Anchor {
    frame: Frame,
    relationship: String,
}

struct Node {
    attrs: BTreeMap<String, String>,
    text: String,
}

type Nodes = BTreeMap<String, Node>;

pub(in crate::regression::targeted_comparison) fn read(
    path: &Path,
    sheet: &str,
) -> Result<Vec<Frame>> {
    let mut archive = ZipArchive::new(File::open(path)?)?;
    let names: BTreeSet<_> = archive.file_names().map(str::to_owned).collect();
    ensure!(
        archive.len() <= 100_000 && names.len() == archive.len(),
        "Ambiguous chart-frame package"
    );
    let parts: Vec<_> = formula_worksheet_parts(&mut archive)?
        .into_iter()
        .filter_map(|(name, part)| (name == sheet).then_some(part))
        .collect();
    ensure!(
        parts.len() == 1,
        "Chart-frame worksheet missing or ambiguous"
    );
    let part = &parts[0];
    let drawing_id = worksheet_drawing(archive.by_name(part)?)?;
    let relationships = read_relationships(&mut archive, part)?;
    for (id, relation) in &relationships {
        ensure!(
            (id == &drawing_id && internal(relation, "drawing"))
                || internal(relation, "printerSettings"),
            "Unqualified chart-frame worksheet relationship"
        );
    }
    let drawing = relationships
        .get(&drawing_id)
        .context("Chart drawing relationship missing")?;
    ensure!(
        internal(drawing, "drawing"),
        "Chart drawing relationship is not internal"
    );
    let anchors = drawing_frames(&small_xml(&mut archive, &drawing.target)?)?;
    let chart_relationships = read_relationships(&mut archive, &drawing.target)?;
    let used: BTreeSet<_> = anchors
        .iter()
        .map(|anchor| anchor.relationship.as_str())
        .collect();
    ensure!(
        used.len() == anchors.len()
            && used.len() == chart_relationships.len()
            && chart_relationships
                .keys()
                .all(|id| used.contains(id.as_str())),
        "Unmatched chart drawing relationships"
    );
    let mut frames = Vec::new();
    for mut anchor in anchors {
        let relation = chart_relationships
            .get(&anchor.relationship)
            .context("Chart relationship missing")?;
        ensure!(
            internal(relation, "chart"),
            "Unqualified chart relationship"
        );
        require_contained_surface(&small_xml(&mut archive, &relation.target)?)?;
        require_style_attachments(&mut archive, &relation.target, &names)?;
        anchor.frame.chart_part = relation.target.clone();
        frames.push(anchor.frame);
    }
    Ok(frames)
}

/// Explicit outer properties override style defaults; separate drawings are not admitted.
pub(super) fn require_style_attachments(
    archive: &mut ZipArchive<File>,
    chart_part: &str,
    names: &BTreeSet<String>,
) -> Result<()> {
    for dependency in read_relationships(archive, chart_part)?.values() {
        ensure!(!dependency.external
            && dependency.element_namespace.as_deref() == Some(PACKAGE_REL)
            && (dependency.kind == format!("{OFFICE_REL}/themeOverride")
                || dependency.kind == "http://schemas.microsoft.com/office/2011/relationships/chartStyle"
                || dependency.kind == "http://schemas.microsoft.com/office/2011/relationships/chartColorStyle"),
            "Chart has an unqualified attachment");
        ensure!(
            names.contains(&dependency.target),
            "Chart attachment missing"
        );
    }
    Ok(())
}

fn internal(relation: &Relationship, kind: &str) -> bool {
    !relation.external
        && relation.element_namespace.as_deref() == Some(PACKAGE_REL)
        && relation.kind == format!("{OFFICE_REL}/{kind}")
}

fn small_xml(archive: &mut ZipArchive<File>, part: &str) -> Result<Vec<u8>> {
    let mut entry = archive.by_name(part)?;
    ensure!(
        entry.size() <= 1024 * 1024,
        "Chart-frame metadata exceeds byte budget"
    );
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes)?;
    super::super::shared_string_append::require_known_processing_instructions(&bytes)?;
    Ok(bytes)
}

/// A million empty row headers do not require a worksheet DOM or byte budget.
fn worksheet_drawing(input: impl Read) -> Result<String> {
    let mut namespaces = Namespaces::default();
    let mut drawing = None;
    let mut root = false;
    streaming_xml::scan(input, |event| {
        let Event::Tag(tag) = event else {
            return Ok(());
        };
        namespaces.observe(tag)?;
        if tag.kind == Kind::End {
            return Ok(());
        }
        ensure!(
            namespaces.element(tag.name)?.as_deref() == Some(SHEET),
            "Foreign chart worksheet markup"
        );
        if tag.depth == 0 {
            ensure!(
                !root && tag.local() == b"worksheet",
                "Ambiguous chart worksheet root"
            );
            root = true;
        }
        if tag.depth == 1 {
            ensure!(
                matches!(
                    tag.local(),
                    b"sheetPr"
                        | b"dimension"
                        | b"sheetViews"
                        | b"sheetFormatPr"
                        | b"cols"
                        | b"sheetData"
                        | b"mergeCells"
                        | b"conditionalFormatting"
                        | b"printOptions"
                        | b"pageMargins"
                        | b"pageSetup"
                        | b"headerFooter"
                        | b"ignoredErrors"
                        | b"drawing"
                ),
                "Unknown chart worksheet section"
            );
        }
        ensure!(
            !matches!(
                tag.local(),
                b"extLst"
                    | b"AlternateContent"
                    | b"legacyDrawing"
                    | b"legacyDrawingHF"
                    | b"oleObject"
                    | b"oleObjects"
                    | b"control"
                    | b"controls"
                    | b"picture"
            ),
            "Additional chart worksheet object source"
        );
        if tag.local() == b"drawing" {
            let attrs = plain_attributes(tag.attrs)?;
            ensure!(
                tag.depth == 1
                    && tag.kind == Kind::Empty
                    && drawing.is_none()
                    && attrs.len() == 1
                    && attrs.contains_key("r:id")
                    && namespaces.element(b"r:id")?.as_deref() == Some(OFFICE_REL),
                "Unqualified worksheet drawing reference"
            );
            drawing = attrs.get("r:id").cloned();
        }
        Ok(())
    })?;
    ensure!(root, "Chart worksheet root missing");
    drawing.context("Chart worksheet drawing missing")
}

fn plain_attributes(bytes: &[u8]) -> Result<BTreeMap<String, String>> {
    let mut attrs = attributes(bytes)?;
    attrs.retain(|name, _| name != "xmlns" && !name.starts_with("xmlns:"));
    Ok(attrs)
}

fn leading_text(bytes: &[u8], end: usize) -> Result<String> {
    let rest = &bytes[end..];
    let length = rest
        .iter()
        .position(|byte| *byte == b'<')
        .context("Unterminated chart metadata")?;
    Ok(std::str::from_utf8(&rest[..length])?.trim().to_owned())
}

fn drawing_frames(bytes: &[u8]) -> Result<Vec<Anchor>> {
    let mut reader = Reader::<64>::new(bytes)?;
    let mut namespaces = Namespaces::default();
    let mut path = Vec::<String>::new();
    let mut nodes = Nodes::new();
    let mut frames = Vec::new();
    let mut names = BTreeSet::new();
    let mut ids = BTreeSet::new();
    let mut count = 0;
    let mut root_seen = false;
    while let Some(tag) = reader.next()? {
        namespaces.observe(tag)?;
        if tag.kind == Kind::End {
            if tag.depth == 1 {
                let anchor = finish_anchor(&nodes)?;
                ensure!(
                    names.insert(anchor.frame.name.clone()) && ids.insert(anchor.frame.shape_id),
                    "Duplicate chart frame identity"
                );
                frames.push(anchor);
                nodes.clear();
            }
            path.pop();
            continue;
        }
        count += 1;
        ensure!(
            count <= 10_000 && frames.len() < MAX_FRAMES,
            "Chart drawing exceeds structural budget"
        );
        let local = std::str::from_utf8(tag.local())?;
        let attrs = plain_attributes(tag.attrs)?;
        let text = if tag.kind == Kind::Start {
            leading_text(bytes, tag.end)?
        } else {
            String::new()
        };
        if tag.depth <= 1 {
            if tag.depth == 0 {
                ensure!(!root_seen, "Duplicate chart drawing root");
                root_seen = true;
            }
            ensure!(
                namespaces.element(tag.name)?.as_deref() == Some(XDR) && text.is_empty(),
                "Invalid chart drawing root or anchor"
            );
            ensure!(
                tag.kind == Kind::Start
                    && attrs.is_empty()
                    && ((tag.depth == 0 && local == "wsDr" && path.is_empty())
                        || (tag.depth == 1 && local == "twoCellAnchor" && path == ["wsDr"])),
                "Unsupported chart drawing root or anchor"
            );
        } else {
            let mut key = path.iter().skip(2).cloned().collect::<Vec<_>>();
            key.push(local.into());
            let key = key.join("/");
            let expected = drawing_node_namespace(&key).context("Unknown chart drawing node")?;
            ensure!(
                namespaces.element(tag.name)?.as_deref() == Some(expected),
                "Foreign chart drawing namespace"
            );
            if key.ends_with("/chart") {
                ensure!(
                    namespaces.element(b"r:id")?.as_deref() == Some(OFFICE_REL),
                    "Unknown chart reference namespace"
                );
            }
            let numeric = matches!(
                key.as_str(),
                "from/row"
                    | "from/col"
                    | "from/rowOff"
                    | "from/colOff"
                    | "to/row"
                    | "to/col"
                    | "to/rowOff"
                    | "to/colOff"
            );
            ensure!(numeric || text.is_empty(), "Unexpected chart drawing text");
            ensure!(
                nodes.insert(key, Node { attrs, text }).is_none(),
                "Duplicate chart drawing node"
            );
        }
        path.push(local.into());
        if tag.kind == Kind::Empty {
            path.pop();
        }
    }
    ensure!(
        !frames.is_empty() && path.is_empty() && nodes.is_empty(),
        "Incomplete chart drawing"
    );
    Ok(frames)
}

fn drawing_node_namespace(path: &str) -> Option<&'static str> {
    Some(match path {
        "from"
        | "to"
        | "from/row"
        | "from/col"
        | "from/rowOff"
        | "from/colOff"
        | "to/row"
        | "to/col"
        | "to/rowOff"
        | "to/colOff"
        | "graphicFrame"
        | "graphicFrame/nvGraphicFramePr"
        | "graphicFrame/nvGraphicFramePr/cNvPr"
        | "graphicFrame/nvGraphicFramePr/cNvGraphicFramePr"
        | "graphicFrame/xfrm"
        | "clientData" => XDR,
        "graphicFrame/nvGraphicFramePr/cNvPr/extLst"
        | "graphicFrame/nvGraphicFramePr/cNvPr/extLst/ext"
        | "graphicFrame/xfrm/off"
        | "graphicFrame/xfrm/ext"
        | "graphicFrame/graphic"
        | "graphicFrame/graphic/graphicData" => A,
        "graphicFrame/nvGraphicFramePr/cNvPr/extLst/ext/creationId" => A16,
        "graphicFrame/graphic/graphicData/chart" => CHART,
        _ => return None,
    })
}

fn node<'a>(nodes: &'a Nodes, path: &str) -> Result<&'a Node> {
    nodes
        .get(path)
        .with_context(|| format!("Chart drawing node missing: {path}"))
}

fn exact_attributes(nodes: &Nodes, path: &str, expected: &[(&str, &str)]) -> Result<()> {
    let attrs: BTreeMap<_, _> = expected
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect();
    ensure!(
        node(nodes, path)?.attrs == attrs,
        "Unknown chart drawing attributes at {path}"
    );
    Ok(())
}

fn anchor_number(nodes: &Nodes, path: &str, maximum: u32) -> Result<u32> {
    exact_attributes(nodes, path, &[])?;
    let value = node(nodes, path)?.text.parse::<u32>()?;
    ensure!(value <= maximum, "Chart anchor coordinate out of range");
    Ok(value)
}

fn finish_anchor(nodes: &Nodes) -> Result<Anchor> {
    for path in [
        "from",
        "to",
        "graphicFrame/nvGraphicFramePr",
        "graphicFrame/nvGraphicFramePr/cNvGraphicFramePr",
        "graphicFrame/xfrm",
        "graphicFrame/graphic",
        "clientData",
    ] {
        exact_attributes(nodes, path, &[])?;
    }
    let macro_attrs = &node(nodes, "graphicFrame")?.attrs;
    ensure!(
        macro_attrs.is_empty() || *macro_attrs == BTreeMap::from([("macro".into(), "".into())]),
        "Chart frame invokes a macro"
    );
    let top = anchor_number(nodes, "from/row", 1_048_575)?;
    let left = anchor_number(nodes, "from/col", 16_383)?;
    let bottom = anchor_number(nodes, "to/row", 1_048_575)?;
    let right = anchor_number(nodes, "to/col", 16_383)?;
    ensure!(top <= bottom && left <= right, "Reversed chart anchor");
    for path in ["from/rowOff", "from/colOff", "to/rowOff", "to/colOff"] {
        anchor_number(nodes, path, 12_700 * 4096)?;
    }
    exact_attributes(nodes, "graphicFrame/xfrm/off", &[("x", "0"), ("y", "0")])?;
    exact_attributes(nodes, "graphicFrame/xfrm/ext", &[("cx", "0"), ("cy", "0")])?;
    exact_attributes(nodes, "graphicFrame/graphic/graphicData", &[("uri", CHART)])?;
    let identity = &node(nodes, "graphicFrame/nvGraphicFramePr/cNvPr")?.attrs;
    ensure!(identity.len() == 2, "Unknown chart identity attributes");
    let name = identity.get("name").context("Chart name missing")?.clone();
    ensure!(!name.is_empty(), "Empty chart name");
    let shape_id = identity
        .get("id")
        .context("Chart shape ID missing")?
        .parse::<u32>()?;
    ensure!(shape_id > 0, "Invalid chart shape ID");
    let reference = &node(nodes, "graphicFrame/graphic/graphicData/chart")?.attrs;
    ensure!(reference.len() == 1, "Unknown chart reference attributes");
    let relationship = reference
        .get("r:id")
        .context("Chart relationship ID missing")?
        .clone();
    let extension = "graphicFrame/nvGraphicFramePr/cNvPr/extLst";
    if nodes.contains_key(extension) {
        exact_attributes(nodes, extension, &[])?;
        exact_attributes(nodes, &format!("{extension}/ext"), &[("uri", CREATION_ID)])?;
        let creation = &node(nodes, &format!("{extension}/ext/creationId"))?.attrs;
        let guid = creation.get("id").context("Chart creation ID missing")?;
        ensure!(
            creation.len() == 1
                && guid.len() == 38
                && guid.starts_with('{')
                && guid.ends_with('}')
                && guid[1..37]
                    .bytes()
                    .all(|byte| byte.is_ascii_hexdigit() || byte == b'-'),
            "Unknown chart creation ID"
        );
    }
    Ok(Anchor {
        frame: Frame {
            name,
            shape_id,
            chart_part: String::new(),
            anchor_last_row: bottom + 1,
            anchor_last_column: right + 1,
        },
        relationship,
    })
}

/// The outer chart rectangle must explicitly suppress stroke and effects.
/// An absent declaration is not treated as an inherited no-effect default.
fn require_contained_surface(bytes: &[u8]) -> Result<()> {
    require_surface(bytes, Surface::UnpaintedBorder)
}

/// A centered three-point round stroke extends 1.5 points beyond its rectangle.
/// Sampling padding and actual native containment remain separate requirements.
pub(super) fn require_bounded_solid_surface(bytes: &[u8]) -> Result<f64> {
    require_surface(bytes, Surface::ThreePointSolidBorder)?;
    Ok(1.5)
}

#[derive(Clone, Copy)]
enum Surface {
    UnpaintedBorder,
    ThreePointSolidBorder,
}

fn require_surface(bytes: &[u8], surface_kind: Surface) -> Result<()> {
    let mut reader = Reader::<64>::new(bytes)?;
    let mut namespaces = Namespaces::default();
    let mut path = Vec::<String>::new();
    let mut surface = None;
    let mut nodes = Nodes::new();
    let mut root = false;
    let mut alternate = Nodes::new();
    let mut inside_alternate = false;
    while let Some(tag) = reader.next()? {
        namespaces.observe(tag)?;
        if tag.kind == Kind::End {
            if tag.depth == 1 {
                surface = None;
                inside_alternate = false;
            }
            path.pop();
            continue;
        }
        let local = std::str::from_utf8(tag.local())?;
        let namespace = namespaces.element(tag.name)?;
        if tag.depth == 0 {
            ensure!(
                !root
                    && local == "chartSpace"
                    && namespace.as_deref() == Some(CHART)
                    && plain_attributes(tag.attrs)?.is_empty(),
                "Unknown chart root"
            );
            root = true;
        } else if tag.depth == 1 {
            ensure!(
                (namespace.as_deref() == Some(CHART)
                    && matches!(
                        local,
                        "date1904"
                            | "lang"
                            | "roundedCorners"
                            | "clrMapOvr"
                            | "chart"
                            | "spPr"
                            | "txPr"
                            | "printSettings"
                    ))
                    || (local == "AlternateContent" && namespace.as_deref() == Some(MC)),
                "Unknown chart-space section"
            );
            if local == "AlternateContent" {
                ensure!(
                    alternate.is_empty()
                        && tag.kind == Kind::Start
                        && plain_attributes(tag.attrs)?.is_empty(),
                    "Ambiguous chart style choice"
                );
                alternate.insert(
                    "root".into(),
                    Node {
                        attrs: BTreeMap::new(),
                        text: String::new(),
                    },
                );
                inside_alternate = true;
            }
            if local == "spPr" {
                ensure!(
                    !nodes.contains_key("root")
                        && tag.kind == Kind::Start
                        && plain_attributes(tag.attrs)?.is_empty(),
                    "Ambiguous chart-area properties"
                );
                nodes.insert(
                    "root".into(),
                    Node {
                        attrs: BTreeMap::new(),
                        text: String::new(),
                    },
                );
                surface = Some(tag.depth);
            }
        } else if inside_alternate {
            let mut key = path.iter().skip(2).cloned().collect::<Vec<_>>();
            key.push(local.into());
            let key = key.join("/");
            let expected = match key.as_str() {
                "Choice" | "Fallback" => MC,
                "Choice/style" => CHART14,
                "Fallback/style" => CHART,
                _ => anyhow::bail!("Unknown chart style choice member"),
            };
            ensure!(
                namespace.as_deref() == Some(expected),
                "Foreign chart style choice namespace"
            );
            ensure!(
                tag.kind == Kind::Empty || matches!(key.as_str(), "Choice" | "Fallback"),
                "Nonempty chart style value"
            );
            let text = if tag.kind == Kind::Start {
                leading_text(bytes, tag.end)?
            } else {
                String::new()
            };
            ensure!(text.is_empty(), "Text in chart style choice");
            if key == "Choice" {
                ensure!(
                    namespaces.element(b"c14:style")?.as_deref() == Some(CHART14),
                    "Unknown required chart style namespace"
                );
            }
            ensure!(
                alternate
                    .insert(
                        key,
                        Node {
                            attrs: plain_attributes(tag.attrs)?,
                            text
                        }
                    )
                    .is_none(),
                "Duplicate chart style choice member"
            );
        } else if let Some(depth) = surface {
            let mut key = path.iter().skip(depth + 1).cloned().collect::<Vec<_>>();
            key.push(local.into());
            let key = key.join("/");
            ensure!(
                namespace.as_deref() == Some(A)
                    && (matches!(
                        key.as_str(),
                        "solidFill" | "solidFill/schemeClr" | "ln" | "ln/round" | "effectLst"
                    ) || match surface_kind {
                        Surface::UnpaintedBorder => key == "ln/noFill",
                        Surface::ThreePointSolidBorder => matches!(
                            key.as_str(),
                            "ln/solidFill" | "ln/solidFill/schemeClr" | "ln/solidFill/sysClr"
                        ),
                    }),
                "Chart-area effect or unsupported paint"
            );
            ensure!(
                tag.kind == Kind::Empty
                    || matches!(key.as_str(), "solidFill" | "ln")
                    || (matches!(surface_kind, Surface::ThreePointSolidBorder)
                        && key == "ln/solidFill"),
                "Nonempty chart-area effect"
            );
            let text = if tag.kind == Kind::Start {
                leading_text(bytes, tag.end)?
            } else {
                String::new()
            };
            ensure!(text.is_empty(), "Unexpected chart-area text");
            ensure!(
                nodes
                    .insert(
                        key,
                        Node {
                            attrs: plain_attributes(tag.attrs)?,
                            text
                        }
                    )
                    .is_none(),
                "Duplicate chart-area property"
            );
        }
        path.push(local.into());
        if tag.kind == Kind::Empty {
            path.pop();
        }
    }
    ensure!(root && path.is_empty(), "Incomplete chart surface");
    exact_attributes(&nodes, "solidFill", &[])?;
    exact_attributes(&nodes, "solidFill/schemeClr", &[("val", "bg1")])?;
    exact_attributes(
        &nodes,
        "ln",
        &[
            (
                "w",
                match surface_kind {
                    Surface::UnpaintedBorder => "9525",
                    Surface::ThreePointSolidBorder => "38100",
                },
            ),
            ("cap", "flat"),
            ("cmpd", "sng"),
            ("algn", "ctr"),
        ],
    )?;
    match surface_kind {
        Surface::UnpaintedBorder => exact_attributes(&nodes, "ln/noFill", &[])?,
        Surface::ThreePointSolidBorder => {
            exact_attributes(&nodes, "ln/solidFill", &[])?;
            ensure!(
                nodes.contains_key("ln/solidFill/schemeClr")
                    != nodes.contains_key("ln/solidFill/sysClr"),
                "Missing or ambiguous solid chart border color"
            );
            if nodes.contains_key("ln/solidFill/schemeClr") {
                exact_attributes(&nodes, "ln/solidFill/schemeClr", &[("val", "tx1")])?;
            } else {
                exact_attributes(
                    &nodes,
                    "ln/solidFill/sysClr",
                    &[("val", "windowText"), ("lastClr", "000000")],
                )?;
            }
        }
    }
    exact_attributes(&nodes, "ln/round", &[])?;
    exact_attributes(&nodes, "effectLst", &[])?;
    if !alternate.is_empty() {
        exact_attributes(&alternate, "Choice", &[("Requires", "c14")])?;
        exact_attributes(&alternate, "Fallback", &[])?;
        for (path, range) in [("Choice/style", 101..=148), ("Fallback/style", 1..=48)] {
            let attrs = &node(&alternate, path)?.attrs;
            ensure!(
                attrs.len() == 1
                    && range.contains(
                        &attrs
                            .get("val")
                            .context("Chart style value missing")?
                            .parse::<u32>()?
                    ),
                "Unqualified chart style value"
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawing() -> String {
        String::from_utf8(include_bytes!("fixtures/epa-chart-frame.xml").to_vec()).unwrap()
    }

    fn surface(properties: &str) -> String {
        format!(
            r#"<c:chartSpace xmlns:c="{CHART}" xmlns:a="{A}"><c:chart/>{properties}</c:chartSpace>"#
        )
    }

    const OUTER: &str = r#"<c:spPr><a:solidFill><a:schemeClr val="bg1"/></a:solidFill><a:ln w="9525" cap="flat" cmpd="sng" algn="ctr"><a:noFill/><a:round/></a:ln><a:effectLst/></c:spPr>"#;

    #[test]
    fn bounded_solid_border_is_separate_from_the_existing_unpainted_family() -> Result<()> {
        for color in [
            r#"<a:schemeClr val="tx1"/>"#,
            r#"<a:sysClr val="windowText" lastClr="000000"/>"#,
        ] {
            let properties = OUTER.replace("w=\"9525\"", "w=\"38100\"").replace(
                "<a:noFill/>",
                &format!("<a:solidFill>{color}</a:solidFill>"),
            );
            assert_eq!(
                require_bounded_solid_surface(surface(&properties).as_bytes())?,
                1.5
            );
            assert!(require_contained_surface(surface(&properties).as_bytes()).is_err());
            for altered in [
                properties.replace("w=\"38100\"", "w=\"76200\""),
                properties.replace("<a:round/>", "<a:miter lim=\"800000\"/>"),
                properties.replace(
                    "<a:effectLst/>",
                    "<a:effectLst><a:outerShdw/></a:effectLst>",
                ),
                properties.replace("cap=\"flat\"", "cap=\"rnd\""),
            ] {
                assert!(require_bounded_solid_surface(surface(&altered).as_bytes()).is_err());
            }
        }
        assert!(require_bounded_solid_surface(surface(OUTER).as_bytes()).is_err());
        Ok(())
    }

    #[test]
    #[ignore = "Requires hash-bound SELECTION_OR/SDR retained packages"]
    fn actual_dashboard_solid_chart_surfaces() -> Result<()> {
        for lane in ["OR", "SDR"] {
            let path = std::path::PathBuf::from(std::env::var(format!("SELECTION_{lane}"))?);
            ensure!(
                deltasieve_engine::reuse::file_sha256(&path)?
                    == std::env::var(format!("SELECTION_{lane}_SHA256"))?,
                "Retained dashboard package changed"
            );
            let mut archive = ZipArchive::new(File::open(&path)?)?;
            let links = read_relationships(&mut archive, "xl/drawings/drawing2.xml")?;
            assert_eq!(links.len(), 7);
            for relation in links.values() {
                ensure!(
                    internal(relation, "chart"),
                    "Unexpected dashboard drawing relationship"
                );
                assert_eq!(
                    require_bounded_solid_surface(&small_xml(&mut archive, &relation.target)?)?,
                    1.5
                );
            }
        }
        Ok(())
    }

    #[test]
    fn chart_frame_retains_identity_and_finite_anchor() -> Result<()> {
        let frames = drawing_frames(drawing().as_bytes())?;
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].frame.name, "Chart 11");
        assert_eq!(frames[0].frame.shape_id, 12);
        assert_eq!(frames[0].relationship, "rId1");
        assert_eq!(frames[0].frame.anchor_last_row, 225);
        assert_eq!(frames[0].frame.anchor_last_column, 14);
        Ok(())
    }

    #[test]
    fn chart_frame_rejects_unknown_shapes_actions_namespaces_and_transforms() {
        for (from, to) in [
            ("macro=\"\"", "macro=\"RunSomething\""),
            (
                "<xdr:cNvGraphicFramePr/>",
                "<xdr:cNvGraphicFramePr/><xdr:sp/>",
            ),
            ("name=\"Chart 11\"", "name=\"Chart 11\" hidden=\"1\""),
            ("x=\"0\"", "x=\"1\""),
            ("cy=\"0\"", "cy=\"100\""),
            (OFFICE_REL, "urn:foreign-relationships"),
            ("<xdr:clientData/>", "<xdr:clientData future=\"1\"/>"),
            ("<xdr:row>224</xdr:row>", "<xdr:row>1048576</xdr:row>"),
        ] {
            let fixture = drawing();
            assert!(fixture.contains(from));
            assert!(
                drawing_frames(fixture.replace(from, to).as_bytes()).is_err(),
                "{from} -> {to}"
            );
        }
    }

    #[test]
    fn chart_frame_rejects_duplicate_identity_and_root() {
        let fixture = drawing();
        let start = fixture.find("<xdr:twoCellAnchor>").unwrap();
        let end = fixture.find("</xdr:twoCellAnchor>").unwrap() + "</xdr:twoCellAnchor>".len();
        let duplicate = fixture.replacen(
            "</xdr:wsDr>",
            &format!("{}</xdr:wsDr>", &fixture[start..end]),
            1,
        );
        assert!(drawing_frames(duplicate.as_bytes()).is_err());
        assert!(drawing_frames(format!("{fixture}{fixture}").as_bytes()).is_err());
    }

    #[test]
    fn explicit_empty_outer_effects_are_required() -> Result<()> {
        require_contained_surface(surface(OUTER).as_bytes())?;
        for outer in [
            OUTER.replace("<a:effectLst/>", ""),
            OUTER.replace(
                "<a:effectLst/>",
                "<a:effectLst><a:outerShdw blurRad=\"25400\"/></a:effectLst>",
            ),
            OUTER.replace(
                "<a:effectLst/>",
                "<a:effectLst><a:glow rad=\"25400\"/></a:effectLst>",
            ),
            OUTER.replace(
                "<a:noFill/>",
                "<a:solidFill><a:srgbClr val=\"000000\"/></a:solidFill>",
            ),
            OUTER.replace("<a:effectLst/>", "<a:effectLst/><a:scene3d/>"),
            OUTER.replace("<a:effectLst/>", "<a:effectLst/><a:effectLst/>"),
        ] {
            assert!(
                require_contained_surface(surface(&outer).as_bytes()).is_err(),
                "{outer}"
            );
        }
        assert!(require_contained_surface(surface("").as_bytes()).is_err());
        Ok(())
    }

    #[test]
    fn chart_style_choice_cannot_hide_a_second_surface() -> Result<()> {
        let choice = format!(
            r#"<mc:AlternateContent xmlns:mc="{MC}"><mc:Choice Requires="c14" xmlns:c14="{CHART14}"><c14:style val="102"/></mc:Choice><mc:Fallback><c:style val="2"/></mc:Fallback></mc:AlternateContent>"#
        );
        require_contained_surface(surface(&format!("{choice}{OUTER}")).as_bytes())?;
        let hidden_surface = choice.replace("<c:style val=\"2\"/>", OUTER);
        assert!(
            require_contained_surface(surface(&format!("{hidden_surface}{OUTER}")).as_bytes())
                .is_err()
        );
        let unknown = choice.replace(CHART14, "urn:foreign-chart");
        assert!(
            require_contained_surface(surface(&format!("{unknown}{OUTER}")).as_bytes()).is_err()
        );
        Ok(())
    }

    #[test]
    fn worksheet_stream_keeps_other_object_families_out() -> Result<()> {
        let start = format!(
            r#"<worksheet xmlns="{SHEET}" xmlns:r="{OFFICE_REL}"><sheetData><row r="1048576"/></sheetData>"#
        );
        let end = r#"<drawing r:id="rId1"/></worksheet>"#;
        assert_eq!(
            worksheet_drawing(format!("{start}{end}").as_bytes())?,
            "rId1"
        );
        for extra in [
            "<legacyDrawing r:id=\"rId2\"/>",
            "<controls/>",
            "<extLst/>",
            "<tableParts/>",
            "<oleObjects/>",
            "<drawing r:id=\"rId1\"/>",
        ] {
            assert!(
                worksheet_drawing(format!("{start}{extra}{end}").as_bytes()).is_err(),
                "{extra}"
            );
        }
        Ok(())
    }

    #[test]
    #[ignore = "Requires CHART_FRAME_WORKBOOK and CHART_FRAME_SHEET retained native snapshot"]
    fn retained_chart_only_package_has_closed_frames() -> Result<()> {
        let frames = read(
            Path::new(&std::env::var("CHART_FRAME_WORKBOOK")?),
            &std::env::var("CHART_FRAME_SHEET")?,
        )?;
        assert!(!frames.is_empty());
        Ok(())
    }

    #[test]
    #[ignore = "Requires retained EPA chart state; XML planning control, not native qualification"]
    fn retained_chart_background_becomes_finite_after_object_qualification() -> Result<()> {
        let path = std::env::var("CHART_FRAME_WORKBOOK")?;
        let sheet = std::env::var("CHART_FRAME_SHEET")?;
        let qualified = BTreeSet::from([sheet.clone()]);
        let snapshot = super::super::super::xml_changes::Snapshot::read_with_qualified_drawings(
            Path::new(&path),
            &std::env::temp_dir(),
            &qualified,
            &qualified,
        )?;
        let state = &snapshot.sheets[&sheet];
        println!(
            "{}",
            serde_json::json!({"sheet":sheet,
            "background_tail_sampling":state.background_tail_sampling,
            "bounds":state.visual_bounds.map(|area|area.address())})
        );
        assert!(state.background_tail_sampling);
        assert!(state.visual_bounds.is_some_and(|area| area.bottom <= 512));
        Ok(())
    }
}

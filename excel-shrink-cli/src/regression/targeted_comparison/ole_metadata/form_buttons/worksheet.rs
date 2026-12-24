//! Close the worksheet control subtree without interpreting compatibility anchors as live geometry.
use super::{attributes, exact_attributes, node, Node, Nodes, MAX_BUTTONS};
use crate::regression::{
    streaming_xml::{self, Event},
    targeted_comparison::ole_metadata::namespaces::Namespaces,
    xml_views::Kind,
};
use anyhow::{ensure, Context, Result};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const SHEET: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const OFFICE_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const X14: &str = "http://schemas.microsoft.com/office/spreadsheetml/2009/9/main";
const MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";
const XDR: &str = "http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing";
const OUTER: &str = "worksheet/mc:AlternateContent";
const CHOICE: &str = "worksheet/mc:AlternateContent/mc:Choice";
const CONTROLS: &str = "worksheet/mc:AlternateContent/mc:Choice/controls";
const INNER: &str = "worksheet/mc:AlternateContent/mc:Choice/controls/mc:AlternateContent";
const INNER_CHOICE: &str =
    "worksheet/mc:AlternateContent/mc:Choice/controls/mc:AlternateContent/mc:Choice";
const CONTROL: &str =
    "worksheet/mc:AlternateContent/mc:Choice/controls/mc:AlternateContent/mc:Choice/control";

#[derive(Debug, Serialize)]
pub(in crate::regression::targeted_comparison) struct Control {
    pub shape_id: u32,
    pub name: String,
    pub relationship_id: String,
    pub macro_reference: String,
    // Excel may serialize these compatibility coordinates as empty elements.
    // Preserve that absence; neither zero nor native placement is inferred.
    pub compatibility_anchor: BTreeMap<String, Option<u32>>,
}

#[derive(Debug, Serialize)]
pub(in crate::regression::targeted_comparison::ole_metadata) struct WorksheetControls {
    pub drawing_relationship: String,
    pub legacy_relationship: String,
    pub controls: Vec<Control>,
}

pub(super) fn read(bytes: &[u8]) -> Result<WorksheetControls> {
    read_family(
        bytes,
        ControlFamily::MacroButtons(super::Template::LocalCalibri),
    )
}

pub(in crate::regression::targeted_comparison::ole_metadata) fn read_selection_controls(
    bytes: &[u8],
) -> Result<WorksheetControls> {
    read_family(bytes, ControlFamily::SelectionControls)
}

/// Parse external-label controls only against a separately closed empty-cache graph.
pub(super) fn read_external_macro_buttons(
    bytes: &[u8],
    graph: &super::super::empty_external_cache_graph::Graph,
) -> Result<WorksheetControls> {
    require_external_sheet_sections(bytes)?;
    read_family(
        bytes,
        ControlFamily::MacroButtons(super::Template::ExternalArial(graph)),
    )
}

/// This additional worksheet family admits only the four observed closed
/// metadata sections. Nonempty consolidation or header images retain fallback.
fn require_external_sheet_sections(bytes: &[u8]) -> Result<()> {
    ensure!(
        bytes.len() <= 32 * 1024 * 1024,
        "External button worksheet exceeds budget"
    );
    let mut scope = Namespaces::default();
    let mut nodes = Nodes::new();
    let mut section: Option<String> = None;
    let mut text_node: Option<String> = None;
    streaming_xml::scan(bytes, |event| {
        match event {
            Event::Tag(tag) => {
                scope.observe(tag)?;
                if tag.kind == Kind::End {
                    if tag.depth == 1 {
                        section = None;
                    }
                    text_node = None;
                    return Ok(());
                }
                if tag.depth == 1 {
                    section = match tag.local() {
                        b"dataConsolidate" | b"phoneticPr" | b"printOptions" | b"headerFooter" => {
                            Some(std::str::from_utf8(tag.local())?.to_owned())
                        }
                        _ => None,
                    };
                }
                let Some(section_name) = &section else {
                    return Ok(());
                };
                ensure!(
                    scope.element(tag.name)?.as_deref() == Some(SHEET),
                    "Foreign external-button metadata section"
                );
                let key = if tag.depth == 1 {
                    section_name.clone()
                } else {
                    ensure!(
                        section_name == "headerFooter"
                            && tag.depth == 2
                            && tag.local() == b"oddHeader",
                        "Additional external-button metadata child"
                    );
                    "headerFooter/oddHeader".into()
                };
                let should_be_empty = tag.depth == 1 && section_name != "headerFooter";
                ensure!(
                    tag.kind
                        == if should_be_empty {
                            Kind::Empty
                        } else {
                            Kind::Start
                        },
                    "Unexpected external-button metadata shape"
                );
                let attrs = attributes(tag.attrs)?
                    .into_iter()
                    .filter(|(name, _)| name != "xmlns" && !name.starts_with("xmlns:"))
                    .collect();
                ensure!(
                    nodes.len() < 5
                        && nodes
                            .insert(
                                key.clone(),
                                Node {
                                    attrs,
                                    text: String::new()
                                }
                            )
                            .is_none(),
                    "Repeated external-button metadata section"
                );
                text_node = Some(key);
                if tag.kind == Kind::Empty {
                    section = None;
                    text_node = None;
                }
            }
            Event::Text(bytes) => {
                if let Some(key) = &text_node {
                    let value = nodes
                        .get_mut(key)
                        .context("Metadata text destination missing")?;
                    ensure!(
                        value.text.len() + bytes.len() <= 128,
                        "External metadata text exceeds budget"
                    );
                    value.text.push_str(std::str::from_utf8(bytes)?);
                }
            }
            Event::Cdata(_) => ensure!(section.is_none(), "External metadata CDATA"),
        }
        Ok(())
    })?;
    ensure!(
        nodes.len() == 5,
        "Incomplete external-button metadata sections"
    );
    for (name, attrs) in [
        ("dataConsolidate", vec![]),
        (
            "phoneticPr",
            vec![("fontId", "0"), ("type", "noConversion")],
        ),
        (
            "printOptions",
            vec![("horizontalCentered", "1"), ("verticalCentered", "1")],
        ),
        ("headerFooter", vec![("alignWithMargins", "0")]),
        ("headerFooter/oddHeader", vec![]),
    ] {
        let value = node(&nodes, name)?;
        exact_attributes(value, &attrs)?;
        if name == "headerFooter/oddHeader" {
            ensure!(
                super::super::decode_attr(value.text.as_bytes())? == "&R&T&D",
                "Unfamiliar external-button print header"
            );
        } else {
            ensure!(
                value.text.trim().is_empty(),
                "Unexpected external metadata text"
            );
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum ControlFamily<'a> {
    MacroButtons(super::Template<'a>),
    SelectionControls,
}

fn read_family(bytes: &[u8], family: ControlFamily<'_>) -> Result<WorksheetControls> {
    ensure!(
        bytes.len() <= 32 * 1024 * 1024,
        "Button worksheet exceeds byte budget"
    );
    super::super::super::shared_string_append::require_known_processing_instructions(bytes)?;
    let mut scope = Namespaces::default();
    let mut path = Vec::<String>::new();
    let mut nodes = Nodes::new();
    let mut active = false;
    let mut controls = Vec::new();
    let mut root_seen = false;
    let mut outer_count = 0;
    let mut outer_choice_count = 0;
    let mut container_count = 0;
    let mut inner_controls = 0;
    let mut inner_choice_count = 0;
    let mut drawing_relationship = None;
    let mut legacy_relationship = None;
    streaming_xml::scan(bytes, |event| {
        match event {
            Event::Tag(tag) => {
                scope.observe(tag)?;
                if tag.kind == Kind::End {
                    ensure!(
                        path.last().is_some_and(|name| name.as_bytes() == tag.name),
                        "Unbalanced worksheet controls"
                    );
                    let current = path.join("/");
                    if current == CONTROL {
                        controls.push(qualify_control(std::mem::take(&mut nodes), family)?);
                        active = false;
                    }
                    if current == INNER {
                        ensure!(
                            inner_controls == 1 && inner_choice_count == 1,
                            "Missing or ambiguous compatibility control"
                        );
                    }
                    path.pop();
                    return Ok(());
                }
                ensure!(
                    tag.depth == path.len(),
                    "Unexpected worksheet-control depth"
                );
                let name = std::str::from_utf8(tag.name)?.to_owned();
                let namespace = match name.split_once(':') {
                    Some(("mc", _)) => MC,
                    Some(("xdr", _)) => XDR,
                    None => SHEET,
                    _ => anyhow::bail!("Unknown worksheet-control element prefix"),
                };
                ensure!(
                    scope.element(tag.name)?.as_deref() == Some(namespace),
                    "Foreign worksheet-control namespace"
                );
                path.push(name);
                let current = path.join("/");
                if tag.depth == 0 {
                    ensure!(
                        current == "worksheet" && !root_seen,
                        "Invalid or repeated button worksheet root"
                    );
                    root_seen = true;
                }
                if tag.depth == 1 {
                    ensure!(
                        matches!(
                            tag.name,
                            b"sheetPr"
                                | b"dimension"
                                | b"sheetViews"
                                | b"sheetFormatPr"
                                | b"cols"
                                | b"sheetData"
                                | b"dataValidations"
                                | b"pageMargins"
                                | b"pageSetup"
                                | b"ignoredErrors"
                                | b"drawing"
                                | b"legacyDrawing"
                                | b"mc:AlternateContent"
                        ) || (matches!(family, ControlFamily::SelectionControls)
                            && matches!(tag.name, b"sheetProtection" | b"mergeCells"))
                            || (matches!(
                                family,
                                ControlFamily::MacroButtons(super::Template::ExternalArial(_))
                            ) && matches!(
                                tag.name,
                                b"dataConsolidate"
                                    | b"phoneticPr"
                                    | b"printOptions"
                                    | b"headerFooter"
                            )),
                        "Unclosed button worksheet section"
                    );
                }
                ensure!(
                    !matches!(
                        tag.local(),
                        b"oleObject" | b"oleObjects" | b"legacyDrawingHF" | b"picture" | b"extLst"
                    ),
                    "Additional worksheet object or extension"
                );
                let attrs: BTreeMap<_, _> = attributes(tag.attrs)?
                    .into_iter()
                    .filter(|(key, _)| key != "xmlns" && !key.starts_with("xmlns:"))
                    .collect();
                if matches!(tag.name, b"drawing" | b"legacyDrawing") {
                    ensure!(
                        tag.depth == 1
                            && tag.kind == Kind::Empty
                            && attrs.len() == 1
                            && scope.element(b"r:id")?.as_deref() == Some(OFFICE_REL),
                        "Unknown worksheet drawing link"
                    );
                    let id = attrs
                        .get("r:id")
                        .context("Button drawing relationship missing")?
                        .clone();
                    let slot = if tag.name == b"drawing" {
                        &mut drawing_relationship
                    } else {
                        &mut legacy_relationship
                    };
                    ensure!(
                        !id.is_empty() && slot.replace(id).is_none(),
                        "Duplicate worksheet drawing link"
                    );
                }
                if current == OUTER {
                    outer_count += 1;
                    ensure!(
                        outer_count == 1 && tag.kind == Kind::Start && attrs.is_empty(),
                        "Ambiguous control compatibility root"
                    );
                } else if current == CHOICE || current == INNER_CHOICE {
                    ensure!(tag.kind == Kind::Start, "Empty control choice");
                    let count = if current == CHOICE {
                        &mut outer_choice_count
                    } else {
                        &mut inner_choice_count
                    };
                    *count += 1;
                    ensure!(*count == 1, "Duplicate control choice");
                    exact_attributes(
                        &Node {
                            attrs: attrs.clone(),
                            text: String::new(),
                        },
                        &[("Requires", "x14")],
                    )?;
                    ensure!(
                        scope.element(b"x14:control")?.as_deref() == Some(X14),
                        "Foreign required control feature"
                    );
                } else if current == CONTROLS {
                    container_count += 1;
                    ensure!(
                        container_count == 1 && attrs.is_empty() && tag.kind == Kind::Start,
                        "Ambiguous control container"
                    );
                } else if current == INNER {
                    ensure!(
                        attrs.is_empty() && tag.kind == Kind::Start,
                        "Unknown control compatibility wrapper"
                    );
                    inner_controls = 0;
                    inner_choice_count = 0;
                } else if current == CONTROL {
                    ensure!(
                        !active && controls.len() < MAX_BUTTONS && tag.kind == Kind::Start,
                        "Nested or excessive worksheet controls"
                    );
                    inner_controls += 1;
                    active = true;
                } else if !active {
                    ensure!(
                        !current.starts_with(OUTER),
                        "Unknown control compatibility child"
                    );
                    ensure!(
                        !matches!(
                            tag.local(),
                            b"control"
                                | b"controls"
                                | b"controlPr"
                                | b"AlternateContent"
                                | b"Choice"
                                | b"Fallback"
                        ),
                        "Control metadata outside its closed subtree"
                    );
                }
                if active {
                    for key in attrs.keys().filter(|key| key.contains(':')) {
                        ensure!(
                            key == "r:id"
                                && scope.element(key.as_bytes())?.as_deref() == Some(OFFICE_REL),
                            "Foreign control relationship attribute"
                        );
                    }
                    ensure!(
                        nodes.len() < 16
                            && nodes
                                .insert(
                                    path[6..].join("/"),
                                    Node {
                                        attrs,
                                        text: String::new()
                                    }
                                )
                                .is_none(),
                        "Repeated or excessive control node"
                    );
                }
                if tag.kind == Kind::Empty {
                    path.pop();
                }
            }
            Event::Text(bytes) if active => {
                let node = nodes
                    .get_mut(&path[6..].join("/"))
                    .context("Control text outside metadata")?;
                ensure!(
                    node.text.len() + bytes.len() <= 512,
                    "Control metadata text exceeds budget"
                );
                node.text.push_str(std::str::from_utf8(bytes)?);
            }
            Event::Cdata(_) if active => anyhow::bail!("Unsupported control CDATA"),
            Event::Text(bytes) if path.join("/").starts_with(OUTER) => {
                ensure!(
                    bytes.iter().all(u8::is_ascii_whitespace),
                    "Unexpected control wrapper text"
                );
            }
            Event::Cdata(_) if path.join("/").starts_with(OUTER) => {
                anyhow::bail!("Unsupported control wrapper CDATA")
            }
            _ => {}
        }
        Ok(())
    })?;
    ensure!(
        path.is_empty()
            && !active
            && outer_count == 1
            && container_count == 1
            && !controls.is_empty(),
        "Incomplete worksheet controls"
    );
    let mut ids = BTreeSet::new();
    let mut names = BTreeSet::new();
    let mut relations = BTreeSet::new();
    ensure!(
        controls.iter().all(|control| ids.insert(control.shape_id)
            && names.insert(control.name.clone())
            && relations.insert(control.relationship_id.clone())),
        "Duplicate worksheet control identity"
    );
    Ok(WorksheetControls {
        drawing_relationship: drawing_relationship.context("Worksheet drawing link missing")?,
        legacy_relationship: legacy_relationship.context("Worksheet VML link missing")?,
        controls,
    })
}

fn qualify_control(nodes: Nodes, family: ControlFamily<'_>) -> Result<Control> {
    ensure!(
        nodes.len() == 13,
        "Unknown or missing worksheet-control child"
    );
    let identity = node(&nodes, "control")?;
    ensure!(
        identity.attrs.len() == 3,
        "Unknown control identity attribute"
    );
    let shape_id = identity
        .attrs
        .get("shapeId")
        .context("Control shape ID missing")?
        .parse::<u32>()?;
    let name = identity
        .attrs
        .get("name")
        .context("Control name missing")?
        .clone();
    let relationship_id = identity
        .attrs
        .get("r:id")
        .context("Control relationship missing")?
        .clone();
    ensure!(
        shape_id > 0 && !name.is_empty() && name.len() <= 256 && !relationship_id.is_empty(),
        "Invalid control identity"
    );
    let properties = node(&nodes, "control/controlPr")?;
    let macro_reference = match family {
        ControlFamily::MacroButtons(template) => {
            require_macro_button_properties(properties, template)?
        }
        ControlFamily::SelectionControls => {
            require_selection_properties(properties)?;
            String::new()
        }
    };
    exact_attributes(
        node(&nodes, "control/controlPr/anchor")?,
        &[("moveWithCells", "1")],
    )?;
    let mut compatibility_anchor = BTreeMap::new();
    for endpoint in ["from", "to"] {
        let parent = format!("control/controlPr/anchor/{endpoint}");
        exact_attributes(node(&nodes, &parent)?, &[])?;
        for coordinate in ["row", "col", "rowOff", "colOff"] {
            let value = node(&nodes, &format!("{parent}/xdr:{coordinate}"))?;
            exact_attributes(value, &[])?;
            let raw = value.text.trim();
            let number = if raw.is_empty() {
                None
            } else {
                Some(raw.parse::<u32>()?)
            };
            let maximum = match coordinate {
                "row" => 1_048_575,
                "col" => 16_383,
                _ => 1_000_000_000,
            };
            ensure!(
                number.is_none_or(|value| value <= maximum),
                "Control compatibility coordinate exceeds bounds"
            );
            compatibility_anchor.insert(format!("{endpoint}.{coordinate}"), number);
        }
    }
    ensure!(
        nodes
            .iter()
            .all(|(name, node)| name.contains("/xdr:") || node.text.trim().is_empty()),
        "Unexpected worksheet-control text"
    );
    Ok(Control {
        shape_id,
        name,
        relationship_id,
        macro_reference,
        compatibility_anchor,
    })
}

fn require_macro_button_properties(
    properties: &Node,
    template: super::Template<'_>,
) -> Result<String> {
    let macro_reference = properties
        .attrs
        .get("macro")
        .context("Control macro reference missing")?
        .clone();
    exact_attributes(
        properties,
        &[
            ("defaultSize", "0"),
            ("print", "0"),
            ("autoFill", "0"),
            ("autoPict", "0"),
            ("macro", &macro_reference),
        ],
    )?;
    super::require_macro_label(&macro_reference, template)?;
    Ok(macro_reference)
}

fn require_selection_properties(properties: &Node) -> Result<()> {
    ensure!(
        properties.attrs.get("defaultSize").map(String::as_str) == Some("0")
            && properties.attrs.get("autoPict").map(String::as_str) == Some("0"),
        "Unsupported selection-control sizing or picture"
    );
    for (name, value) in &properties.attrs {
        match name.as_str() {
            "defaultSize" | "autoPict" => {}
            "autoFill" | "autoLine" => {
                ensure!(value == "0", "Unsupported selection-control fill or border")
            }
            "altText" => ensure!(
                value.len() <= 2048,
                "Excessive selection-control alternative text"
            ),
            _ => anyhow::bail!("Unknown selection-control action or property"),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const ACTUAL: &str = include_str!("../fixtures/acropora-form-button-worksheet.xml");
    const SELECTION: &str = include_str!("../fixtures/raspberry-selection-worksheet.xml");

    #[test]
    fn selection_controls_preserve_identity_without_weakening_macro_button_rules() -> Result<()> {
        let selection = read_selection_controls(SELECTION.as_bytes())?;
        assert_eq!(selection.controls.len(), 18);
        assert_eq!(selection.controls[0].shape_id, 1029);
        assert_eq!(selection.controls[0].name, "Option Button 5");
        assert_eq!(selection.controls[0].relationship_id, "rId4");
        assert!(selection
            .controls
            .iter()
            .all(|control| control.macro_reference.is_empty()));
        assert_eq!(
            selection.controls[0].compatibility_anchor["from.row"],
            Some(1)
        );
        assert!(read(SELECTION.as_bytes()).is_err());
        assert!(read_selection_controls(ACTUAL.as_bytes()).is_err());
        assert!(read(ACTUAL.as_bytes()).is_ok());
        Ok(())
    }

    #[test]
    fn selection_controls_reject_actions_aliases_and_additional_object_sources() {
        for altered in [
            SELECTION.replace("<controlPr ", "<controlPr macro=\"Run\" "),
            SELECTION.replace("autoPict=\"0\"", "autoPict=\"1\""),
            SELECTION.replace("shapeId=\"1031\"", "shapeId=\"1029\""),
            SELECTION.replace("<legacyDrawing ", "<picture/><legacyDrawing "),
            SELECTION.replace("name=\"Option Button 7\"", "name=\"Option Button 5\""),
            SELECTION.replace("<controlPr ", "<controlPr unknown=\"1\" "),
        ] {
            assert_ne!(altered, SELECTION);
            assert!(read_selection_controls(altered.as_bytes()).is_err());
        }
    }

    #[test]
    #[ignore = "Requires hash-bound retained FORM_BUTTON_OR/SDR packages and FORM_BUTTON_PROFILE output"]
    fn retained_native_form_control_worksheets() -> Result<()> {
        use std::{fs, io::Read, path::PathBuf};
        let mut observations = Vec::new();
        for role in ["OR", "SDR"] {
            let path = PathBuf::from(std::env::var(format!("FORM_BUTTON_{role}"))?);
            let expected = std::env::var(format!("FORM_BUTTON_{role}_SHA256"))?;
            ensure!(
                deltasieve_engine::reuse::file_sha256(&path)? == expected,
                "Retained button package identity mismatch"
            );
            let mut archive = zip::ZipArchive::new(fs::File::open(&path)?)?;
            let mut bytes = Vec::new();
            archive
                .by_name("xl/worksheets/sheet2.xml")?
                .read_to_end(&mut bytes)?;
            let controls = read(&bytes)?;
            assert_eq!(controls.controls.len(), 2);
            let mut drawing_bytes = Vec::new();
            archive
                .by_name("xl/drawings/drawing2.xml")?
                .read_to_end(&mut drawing_bytes)?;
            let drawings = super::super::drawing::read(&drawing_bytes)?;
            let mut vml_bytes = Vec::new();
            archive
                .by_name("xl/drawings/vmlDrawing2.vml")?
                .read_to_end(&mut vml_bytes)?;
            let vml = super::super::read_vml(&vml_bytes)?;
            let package_frames = super::super::package::read(&path, "MainMenu")?;
            assert_eq!(package_frames.len(), controls.controls.len());
            assert_eq!(drawings.len(), controls.controls.len());
            assert_eq!(vml.len(), controls.controls.len());
            for control in &controls.controls {
                let drawing = drawings
                    .iter()
                    .find(|frame| frame.shape_id == control.shape_id)
                    .context("Actual control has no matching DrawingML shape")?;
                let legacy = vml
                    .iter()
                    .find(|frame| frame.shape_id == control.shape_id)
                    .context("Actual control has no matching VML shape")?;
                assert_eq!(drawing.name, control.name);
                assert_eq!(drawing.caption, legacy.caption);
                assert_eq!(legacy.macro_reference, control.macro_reference);
            }
            observations.push(
                serde_json::json!({"role":role,"source_sha256":expected,"controls":controls,
                    "drawing_frames":drawings,"vml_frames":vml,"package_frames":package_frames}),
            );
            ensure!(
                deltasieve_engine::reuse::file_sha256(&path)? == expected,
                "Retained button package changed"
            );
        }
        fs::write(
            std::env::var("FORM_BUTTON_PROFILE")?,
            serde_json::to_vec_pretty(&observations)?,
        )?;
        Ok(())
    }

    #[test]
    fn actual_control_records_preserve_coordinates_without_guessing_missing_values() -> Result<()> {
        let observed = read(ACTUAL.as_bytes())?;
        assert_eq!(observed.controls.len(), 2);
        assert_eq!(observed.controls[0].name, "Button 12");
        assert_eq!(observed.controls[0].shape_id, 7180);
        assert_eq!(
            observed.controls[0].compatibility_anchor["from.row"],
            Some(9)
        );
        assert_eq!(
            observed.controls[0].compatibility_anchor["from.col"],
            Some(4)
        );
        assert_eq!(observed.drawing_relationship, "rId2");
        assert_eq!(observed.legacy_relationship, "rId3");
        let empty_coordinate = ACTUAL.replace("<xdr:row>9</xdr:row>", "<xdr:row/>");
        assert_ne!(empty_coordinate, ACTUAL);
        let empty = read(empty_coordinate.as_bytes())?;
        assert_eq!(empty.controls[0].compatibility_anchor["from.row"], None);
        Ok(())
    }

    #[test]
    fn additional_objects_unknown_control_metadata_and_foreign_relationships_fail() {
        for changed in [
            ACTUAL.replace(
                "<control shapeId=\"7180\"",
                "<control unknown=\"1\" shapeId=\"7180\"",
            ),
            ACTUAL.replace(
                "<controlPr defaultSize=\"0\"",
                "<controlPr unknown=\"1\" defaultSize=\"0\"",
            ),
            ACTUAL.replace(
                "<anchor moveWithCells=\"1\">",
                "<anchor moveWithCells=\"1\"><unknown/>",
            ),
            ACTUAL.replace("Requires=\"x14\"", "Requires=\"other\""),
            ACTUAL.replace("r:id=\"rId4\"", "xmlns:r=\"urn:foreign\" r:id=\"rId4\""),
            ACTUAL.replace("name=\"Button 13\"", "name=\"Button 12\""),
            ACTUAL.replace("</worksheet>", "<oleObjects/></worksheet>"),
            ACTUAL.replace("</worksheet>", "<mc:AlternateContent/></worksheet>"),
            ACTUAL.replace("[0]!AutoFilter_Install", "[elsewhere]!AutoFilter_Install"),
            format!("{ACTUAL}<worksheet xmlns=\"{SHEET}\"/>"),
        ] {
            assert_ne!(changed, ACTUAL, "Counterexample must change the source");
            assert!(read(changed.as_bytes()).is_err());
        }
    }
}

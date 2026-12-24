//! Close a control-property part and cross-check its duplicated VML state.
use super::Frame;
use crate::regression::{
    streaming_xml::{self, Event},
    targeted_comparison::ole_metadata::{attributes, namespaces::Namespaces},
    xml_views::Kind,
};
use anyhow::{ensure, Context, Result};
use std::collections::BTreeMap;

const CONTROL_NS: &str = "http://schemas.microsoft.com/office/spreadsheetml/2009/9/main";

pub(super) fn read(bytes: &[u8]) -> Result<BTreeMap<String, String>> {
    ensure!(
        bytes.len() <= 64 * 1024,
        "Legacy-control properties exceed budget"
    );
    super::super::super::shared_string_append::require_known_processing_instructions(bytes)?;
    let mut scope = Namespaces::default();
    let mut properties = None;
    streaming_xml::scan(bytes, |event| {
        match event {
            Event::Tag(tag) => {
                scope.observe(tag)?;
                ensure!(
                    properties.is_none()
                        && tag.depth == 0
                        && tag.kind == Kind::Empty
                        && tag.local() == b"formControlPr"
                        && scope.element(tag.name)?.as_deref() == Some(CONTROL_NS),
                    "Unknown or nested legacy-control properties"
                );
                let mut values = BTreeMap::new();
                for (key, value) in attributes(tag.attrs)? {
                    if key == "xmlns" || key.starts_with("xmlns:") {
                        continue;
                    }
                    ensure!(
                        !key.contains(':') && values.insert(key, value).is_none(),
                        "Unknown or duplicated control-property attribute"
                    );
                }
                properties = Some(values);
            }
            Event::Text(text) => ensure!(
                text.iter().all(u8::is_ascii_whitespace),
                "Unexpected control-property text"
            ),
            Event::Cdata(_) => anyhow::bail!("Unsupported control-property CDATA"),
        }
        Ok(())
    })?;
    let properties = properties.context("Missing control properties")?;
    let object_type = properties
        .get("objectType")
        .context("Missing control-property type")?;
    let allowed: &[&str] = match object_type.as_str() {
        "Radio" => &[
            "objectType",
            "checked",
            "firstButton",
            "fmlaLink",
            "lockText",
            "noThreeD",
        ],
        "GBox" => &["objectType", "noThreeD"],
        "Scroll" => &[
            "objectType",
            "dx",
            "fmlaLink",
            "horiz",
            "inc",
            "max",
            "min",
            "page",
            "val",
        ],
        _ => anyhow::bail!("Unknown legacy-control property type"),
    };
    ensure!(
        properties.keys().all(|key| allowed.contains(&key.as_str())),
        "Unknown control behavior"
    );
    match object_type.as_str() {
        "Radio" => {
            ensure!(
                properties.get("lockText").map(String::as_str) == Some("1"),
                "Unsupported radio text locking"
            );
            for (key, expected) in [("checked", "Checked"), ("firstButton", "1")] {
                ensure!(
                    properties.get(key).is_none_or(|value| value == expected),
                    "Unknown radio state"
                );
            }
        }
        "Scroll" => {
            let number = |name| -> Result<u32> {
                let value = properties
                    .get(name)
                    .context("Missing scrollbar parameter")?
                    .parse::<u32>()?;
                ensure!(value <= 1_000_000, "Scrollbar parameter exceeds budget");
                Ok(value)
            };
            let min = number("min")?;
            let max = number("max")?;
            let value = number("val")?;
            ensure!(
                min <= value && value <= max && number("dx")? > 0,
                "Invalid scrollbar bounds"
            );
            number("page")?;
            if properties.contains_key("inc") {
                ensure!(number("inc")? > 0, "Zero scrollbar increment");
            }
            ensure!(
                properties.get("horiz").map(String::as_str) == Some("1"),
                "Unsupported scrollbar orientation"
            );
        }
        _ => {}
    }
    if object_type != "Scroll" {
        ensure!(
            properties.get("noThreeD").map(String::as_str) == Some("1"),
            "Unsupported control border"
        );
    }
    if let Some(link) = properties.get("fmlaLink") {
        ensure!(
            !link.is_empty() && link.len() <= 256 && !link.contains(['[', ']']),
            "External or invalid control link"
        );
    }
    Ok(properties)
}

pub(super) fn require_matching_vml(
    properties: &BTreeMap<String, String>,
    frame: &Frame,
) -> Result<()> {
    ensure!(
        properties.get("objectType") == Some(&frame.object_type),
        "Control representation types differ"
    );
    ensure!(
        properties.get("fmlaLink") == frame.linked_cell.as_ref(),
        "Control representation links differ"
    );
    match frame.object_type.as_str() {
        "Radio" => {
            ensure!(
                properties.contains_key("firstButton")
                    == frame.client_data.contains_key("FirstButton"),
                "Radio group-start flags differ"
            );
            let checked = frame.client_data.get("Checked").map(String::as_str);
            ensure!(
                matches!(checked, None | Some("1")),
                "Unknown VML checked state"
            );
            ensure!(
                properties.contains_key("checked") == checked.is_some(),
                "Radio checked states differ"
            );
        }
        "Scroll" => {
            for (property, client) in [
                ("dx", "Dx"),
                ("min", "Min"),
                ("max", "Max"),
                ("val", "Val"),
                ("page", "Page"),
            ] {
                ensure!(
                    properties.get(property) == frame.client_data.get(client),
                    "Scrollbar parameters differ"
                );
            }
            ensure!(
                properties.get("inc").map(String::as_str).unwrap_or("1")
                    == frame
                        .client_data
                        .get("Inc")
                        .context("Missing VML scroll increment")?,
                "Scrollbar increments differ"
            );
            ensure!(
                frame.client_data.contains_key("Horiz"),
                "Scrollbar orientations differ"
            );
        }
        "GBox" => {}
        _ => anyhow::bail!("Unknown VML control type"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actual_property_parts_agree_with_all_vml_controls() -> Result<()> {
        let fixtures: serde_json::Value = serde_json::from_slice(include_bytes!(
            "../fixtures/raspberry-control-properties.json"
        ))?;
        let frames = super::super::read(super::super::TEMPLATE)?;
        for item in fixtures.as_array().unwrap() {
            let frame = frames
                .iter()
                .find(|frame| u64::from(frame.shape_id) == item["shape_id"].as_u64().unwrap())
                .unwrap();
            let properties = read(item["xml"].as_str().unwrap().as_bytes())?;
            require_matching_vml(&properties, frame)?;
            let mut mismatch = properties.clone();
            mismatch.insert("fmlaLink".into(), "OTHER_CELL".into());
            assert!(require_matching_vml(&mismatch, frame).is_err());
        }
        assert_eq!(fixtures.as_array().unwrap().len(), 18);
        Ok(())
    }

    #[test]
    fn rejects_unknown_actions_namespace_and_invalid_scroll_bounds() {
        let base = r#"<formControlPr xmlns="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main" objectType="Radio" lockText="1" noThreeD="1"/>"#;
        assert!(read(base.as_bytes()).is_ok());
        for altered in [
            base.replace("objectType=", "macro=\"Run\" objectType="),
            base.replace(CONTROL_NS, "urn:foreign"),
            base.replace("lockText=\"1\"", "lockText=\"0\""),
            base.replace("objectType=\"Radio\"", "objectType=\"ActiveX\""),
            base.replace("/>", "><unknown/></formControlPr>"),
        ] {
            assert!(read(altered.as_bytes()).is_err());
        }
        let scroll = format!(
            r#"<formControlPr xmlns="{CONTROL_NS}" objectType="Scroll" dx="22" horiz="1" min="2015" max="2020" val="2021" page="0"/>"#
        );
        assert!(read(scroll.as_bytes()).is_err());
    }
}

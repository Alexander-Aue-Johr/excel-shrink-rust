use super::*;

const XML: &str = include_str!("fixtures/heat-pump-themed-drawing.xml");
const THEME: &[u8] = include_bytes!("fixtures/heat-pump-theme.xml");

fn inspect(xml: &str) -> Result<Vec<Frame>> {
    super::super::read_with_theme(
        xml.as_bytes(),
        &super::super::super::drawing_style_bounds::read(THEME)?,
    )
}

fn changed(before: &str, after: &str) -> String {
    assert!(XML.contains(before), "Mutation did not match {before}");
    XML.replacen(before, after, 1)
}

#[test]
fn preserves_all_actual_rectangles_connectors_and_creation_identifiers() -> Result<()> {
    let frames = inspect(XML)?;
    assert_eq!(frames.len(), 24);
    assert_eq!(
        frames
            .iter()
            .filter(|frame| matches!(frame.kind, FrameKind::Connector))
            .count(),
        11
    );
    assert_eq!(
        frames
            .iter()
            .filter(|frame| matches!(frame.kind, FrameKind::ClippedRectangle))
            .count(),
        13
    );
    let identities: BTreeSet<_> = frames
        .iter()
        .map(|frame| &frame.themed.as_ref().unwrap().creation_id)
        .collect();
    assert_eq!(identities.len(), 24);
    for (id, adjustment) in [(53, 172_727), (74, -17_021)] {
        let frame = frames.iter().find(|frame| frame.shape_id == id).unwrap();
        assert!(matches!(frame.themed.as_ref().unwrap().connector,
            Some(Connector::Bent { adjustment: value }) if value == adjustment));
    }
    assert!(frames.iter().any(|frame| frame.geometry.height == 0.0));
    assert!(frames.iter().any(|frame| {
        let details = frame.themed.as_ref().unwrap();
        details.connector.is_some() && details.connections.len() < 2
    }));
    Ok(())
}

#[test]
fn explicit_reader_keeps_the_legacy_family_separate() {
    assert!(super::super::read(XML.as_bytes()).is_err());
}

#[test]
fn native_guid_correspondence_preserves_rotated_paths_and_alias_names() -> Result<()> {
    use crate::regression::targeted_comparison::reference_objects::{
        required_mixed_static_envelope, validate_mixed_static_sheet,
    };
    let inventory: serde_json::Value =
        serde_json::from_slice(include_bytes!("fixtures/heat-pump-native-original.json"))?;
    let frames = inspect(XML)?;
    let area = Geometry {
        left: 0.0,
        top: 0.0,
        width: 1500.0,
        height: 1000.0,
    };
    validate_mixed_static_sheet(&inventory, &[area], &frames)?;
    let envelope = required_mixed_static_envelope(&inventory, &frames)?;
    assert!(envelope.left > 0.0 && envelope.top > 0.0);
    assert!(envelope.width < 800.0 && envelope.height < 800.0);
    let mut renamed = inventory.clone();
    for (index, object) in renamed["objects"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
    {
        object["name"] = serde_json::json!(format!("Native alias {index}"));
    }
    assert_eq!(required_mixed_static_envelope(&renamed, &frames)?, envelope);
    let clipped = Geometry {
        width: 1000.0,
        ..area
    };
    assert!(validate_mixed_static_sheet(&inventory, &[clipped], &frames).is_err());
    Ok(())
}

#[test]
fn native_missing_duplicate_foreign_and_mismatched_objects_reject() -> Result<()> {
    use crate::regression::targeted_comparison::reference_objects::required_mixed_static_envelope;
    let inventory: serde_json::Value =
        serde_json::from_slice(include_bytes!("fixtures/heat-pump-native-original.json"))?;
    let frames = inspect(XML)?;
    for label in [
        "missing",
        "extra",
        "duplicate_guid",
        "missing_guid",
        "foreign_guid",
        "kind",
        "rotation",
        "invalid_geometry",
    ] {
        let mut changed = inventory.clone();
        let objects = changed["objects"].as_array_mut().unwrap();
        match label {
            "missing" => {
                objects.pop();
            }
            "extra" => objects.push(objects[0].clone()),
            "duplicate_guid" => objects[1]["shape_id"] = objects[0]["shape_id"].clone(),
            "missing_guid" => objects[0]["shape_id"] = serde_json::Value::Null,
            "foreign_guid" => objects[0]["shape_id"] = serde_json::json!("foreign"),
            "kind" => objects[0]["kind"] = serde_json::json!("Line"),
            "rotation" => objects[0]["rotation"] = serde_json::json!(90),
            "invalid_geometry" => objects[0]["geometry"]["width"] = serde_json::Value::Null,
            _ => unreachable!(),
        }
        assert!(
            required_mixed_static_envelope(&changed, &frames).is_err(),
            "Accepted {label}"
        );
    }
    Ok(())
}

#[test]
fn unclosed_effects_actions_clipping_and_markers_retain_fallback() {
    for (before, after) in [
        ("vertOverflow=\"clip\"", "vertOverflow=\"overflow\""),
        ("horzOverflow=\"clip\"", "horzOverflow=\"overflow\""),
        ("macro=\"\"", "macro=\"RunMacro\""),
        ("textlink=\"\"", "textlink=\"Sheet1!A1\""),
        ("type=\"triangle\"", "type=\"triangle\" w=\"lg\""),
        ("w=\"12700\"", "w=\"12701\""),
        ("<a:lnRef idx=\"1\">", "<a:lnRef idx=\"3\">"),
        ("<a:effectRef idx=\"1\">", "<a:effectRef idx=\"3\">"),
        ("rot=\"5400000\"", "rot=\"2700000\""),
        ("fmla=\"val 172727\"", "fmla=\"*/ w 1 1\""),
        (
            "</xdr:spPr>",
            "<a:effectLst><a:outerShdw dist=\"12700\"/></a:effectLst></xdr:spPr>",
        ),
    ] {
        assert!(
            inspect(&changed(before, after)).is_err(),
            "Accepted {after}"
        );
    }
}

#[test]
fn unresolved_connections_duplicate_guids_and_foreign_extensions_reject() {
    for (before, after) in [
        (
            "<a:stCxn id=\"2\" idx=\"0\"/>",
            "<a:stCxn id=\"99999\" idx=\"0\"/>",
        ),
        (
            "{D2DA567B-632B-4C28-A65E-0B9921A0E633}",
            "{4490C399-5D44-4CC7-A4DF-DC91C2718175}",
        ),
        (
            "{D2DA567B-632B-4C28-A65E-0B9921A0E633}",
            "{4490c399-5d44-4cc7-a4df-dc91c2718175}",
        ),
        (
            "http://schemas.microsoft.com/office/drawing/2014/main",
            "urn:foreign-creation-id",
        ),
    ] {
        assert!(
            inspect(&changed(before, after)).is_err(),
            "Accepted {after}"
        );
    }
}

#[test]
fn metadata_from_another_object_kind_cannot_be_mixed_into_a_shape() {
    for (before, after) in [
        ("</xdr:nvSpPr>", "</xdr:nvSpPr><xdr:nvCxnSpPr/>"),
        ("</xdr:nvCxnSpPr>", "</xdr:nvCxnSpPr><xdr:nvSpPr/>"),
        ("</xdr:cxnSp>", "<xdr:txBody/></xdr:cxnSp>"),
    ] {
        assert!(
            inspect(&changed(before, after)).is_err(),
            "Accepted {after}"
        );
    }
}

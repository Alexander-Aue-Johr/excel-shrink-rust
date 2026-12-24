use super::*;
use serde_json::json;

fn witness(index: usize) -> (Value, String, Vec<Object>) {
    let fixture: Value =
        serde_json::from_slice(include_bytes!("fixtures/static-text-native-census.json")).unwrap();
    let case = &fixture["cases"][index];
    let inventory = case["inventory"].clone();
    let objects = inventory["objects"]
        .as_array()
        .unwrap()
        .iter()
        .map(|object| Object {
            shape_id: object["shape_id"].as_u64().unwrap() as u32,
            name: object["name"].as_str().unwrap().into(),
            source_geometry: serde_json::from_value(object["geometry"].clone()).unwrap(),
            kind: if object["shape_kind"] == 17 {
                Kind::TextBox {
                    utf16_length: object["text_bounds"]["text_length"].as_u64().unwrap() as u32,
                    word_wrap: object["text_bounds"]["word_wrap"] == -1,
                }
            } else {
                Kind::Button
            },
        })
        .collect();
    (inventory, case["sheet"].as_str().unwrap().into(), objects)
}

#[test]
fn actual_censuses_include_every_frame_and_text_extent() -> Result<()> {
    for index in 0..5 {
        let (inventory, sheet, source) = witness(index);
        let envelope = required_envelope(&inventory, &sheet, &source)?;
        for object in inventory["objects"].as_array().unwrap() {
            let frame: Geometry = serde_json::from_value(object["geometry"].clone())?;
            assert!(envelope.left <= frame.left && envelope.top <= frame.top);
            assert!(envelope.left + envelope.width >= frame.left + frame.width + PADDING_POINTS);
            assert!(envelope.top + envelope.height >= frame.top + frame.height + PADDING_POINTS);
        }
    }
    Ok(())
}

#[test]
fn actual_unwrapped_text_rejects_the_frame_only_capture_extent() -> Result<()> {
    let (inventory, sheet, source) = witness(4);
    let envelope = required_envelope(&inventory, &sheet, &source)?;
    assert!(
        source[0].source_geometry.left + source[0].source_geometry.width + PADDING_POINTS < 379.5
    );
    assert!(envelope.left + envelope.width > 1934.0);
    assert!(envelope.left + envelope.width < 2576.25);
    Ok(())
}

#[test]
fn partial_wrong_sheet_and_missing_owner_censuses_fail() {
    let (inventory, sheet, source) = witness(0);
    for (field, invalid) in [
        ("complete", json!(false)),
        ("sheet", json!("Other")),
        ("source", json!("unknown")),
        ("owned_excel_pid", json!(0)),
        ("owned_excel_started_unix_ms", Value::Null),
    ] {
        let mut changed = inventory.clone();
        changed[field] = invalid;
        assert!(
            required_envelope(&changed, &sheet, &source).is_err(),
            "{field}"
        );
    }
}

#[test]
fn omitted_extra_or_renamed_objects_fail() {
    let (inventory, sheet, source) = witness(0);
    let mut missing = inventory.clone();
    missing["objects"].as_array_mut().unwrap().pop();
    assert!(required_envelope(&missing, &sheet, &source).is_err());
    let mut extra = inventory.clone();
    extra["objects"]
        .as_array_mut()
        .unwrap()
        .push(inventory["objects"][0].clone());
    assert!(required_envelope(&extra, &sheet, &source).is_err());
    for (field, value) in [
        ("name", json!("Renamed")),
        ("shape_id", json!(123)),
        ("parent_shape_ids", json!([42])),
        ("rotation", json!(90)),
        ("visible", json!(-2)),
    ] {
        let mut changed = inventory.clone();
        changed["objects"][0][field] = value;
        assert!(
            required_envelope(&changed, &sheet, &source).is_err(),
            "{field}"
        );
    }
}

#[test]
fn text_layout_and_native_completeness_are_not_assumed() {
    let (inventory, sheet, source) = witness(0);
    for (field, value) in [
        ("complete", json!(false)),
        ("units", json!("pixels")),
        ("text_length", json!(1)),
        ("has_text", json!(0)),
        ("word_wrap", json!(0)),
        ("auto_size", json!(1)),
        ("capture_bounds_qualified", json!(true)),
    ] {
        let mut changed = inventory.clone();
        changed["objects"][0]["text_bounds"][field] = value;
        assert!(
            required_envelope(&changed, &sheet, &source).is_err(),
            "{field}"
        );
    }
    let mut changed = inventory.clone();
    changed["objects"][0]
        .as_object_mut()
        .unwrap()
        .remove("text_bounds");
    assert!(required_envelope(&changed, &sheet, &source).is_err());
}

#[test]
fn invalid_rectangles_and_changed_control_kinds_fail() {
    let (inventory, sheet, source) = witness(0);
    for value in [Value::Null, json!(-1), json!(1e308)] {
        let mut changed = inventory.clone();
        changed["objects"][0]["text_bounds"]["geometry"]["width"] = value;
        assert!(required_envelope(&changed, &sheet, &source).is_err());
    }
    let mut changed = inventory.clone();
    changed["objects"][1]["form_control_type"] = json!(1);
    assert!(required_envelope(&changed, &sheet, &source).is_err());
}

#[test]
fn off_sheet_text_bounds_keep_the_visible_sheet_origin() -> Result<()> {
    let (mut inventory, sheet, source) = witness(0);
    inventory["objects"][0]["text_bounds"]["geometry"]["left"] = json!(-7);
    inventory["objects"][0]["text_bounds"]["geometry"]["top"] = json!(-5);
    let envelope = required_envelope(&inventory, &sheet, &source)?;
    assert_eq!((envelope.left, envelope.top), (0.0, 0.0));
    Ok(())
}

use super::*;
use serde_json::json;

fn request() -> Value {
    let source = json!({
        "worksheet_part": "xl/worksheets/sheet1.xml",
        "parts": {"xl/worksheets/sheet1.xml": "a".repeat(64)},
        "objects": [],
    });
    json!({
        "version": 1,
        "policy": POLICY,
        "original_sha256": "a".repeat(64),
        "default_sha256": "b".repeat(64),
        "evidence": {"source-scope-proof.json": "c".repeat(64)},
        "aliases": [{
            "sheet": "Data", "range": "A1:AI168",
            "states": {"OR": source.clone(), "SDR": source},
        }],
    })
}

fn parse_request(request: &Value) -> Result<Plan> {
    parse(&serde_json::to_vec(request)?)
}

#[test]
fn accepts_a_bounded_source_bound_request_but_not_unknown_scope_fields() -> Result<()> {
    let mut value = request();
    let plan = parse_request(&value)?;
    assert_eq!(plan.aliases[0].range, "A1:AI168");
    assert_eq!(plan.manifest_sha256.len(), 64);
    value["assume_unchanged"] = json!(true);
    assert!(parse_request(&value).is_err());
    Ok(())
}

#[test]
fn rejects_nonprefix_oversized_and_duplicate_aliases() {
    for range in ["B1:AI168", "A2:AI168", "A1:XFD1048576"] {
        let mut value = request();
        value["aliases"][0]["range"] = json!(range);
        assert!(parse_request(&value).is_err(), "{range}");
    }
    let mut value = request();
    let duplicate = value["aliases"][0].clone();
    value["aliases"].as_array_mut().unwrap().push(duplicate);
    assert!(parse_request(&value).is_err());
}

#[test]
fn rejects_missing_payload_identity_and_additional_comparison_states() {
    let mut value = request();
    value["aliases"][0]["states"]["OR"]["parts"] = json!({});
    assert!(parse_request(&value).is_err());
    let mut value = request();
    value["aliases"][0]["states"]["CPR"] = value["aliases"][0]["states"]["OR"].clone();
    assert!(parse_request(&value).is_err());
    let mut value = request();
    value["original_sha256"] = json!("not-a-digest");
    assert!(parse_request(&value).is_err());
}

#[test]
fn rejects_visible_row_or_column_beyond_the_alias_and_preserves_image_budgets() -> Result<()> {
    let prefix = Geometry {
        left: 0.0,
        top: 0.0,
        width: 3220.5,
        height: 2346.0,
    };
    validate_rectangles(prefix, prefix, 32_000_000)?;
    let new_row = Geometry {
        height: 2365.5,
        ..prefix
    };
    let new_column = Geometry {
        width: 3280.5,
        ..prefix
    };
    assert!(validate_rectangles(new_row, prefix, 32_000_000).is_err());
    assert!(validate_rectangles(new_column, prefix, 32_000_000).is_err());
    assert!(validate_rectangles(prefix, prefix, 1_000_000).is_err());
    let invalid = Geometry {
        width: f64::NAN,
        ..prefix
    };
    assert!(validate_rectangles(invalid, invalid, 32_000_000).is_err());
    let empty = Geometry {
        height: 0.0,
        ..prefix
    };
    assert!(validate_rectangles(empty, empty, 32_000_000).is_err());
    Ok(())
}

fn chart_inventory() -> Value {
    json!({"legacy_controls": {
        "complete": true, "source": "native_com", "sheet": "Data",
        "owned_excel_pid": 42, "owned_excel_started_unix_ms": 1234,
        "top_level_shape_count": 1,
        "objects": [{
            "shape_id": 7, "name": "Chart 7", "shape_kind": 3,
            "parent_shape_ids": [], "rotation": 0.0,
            "geometry": {"left": 0.0, "top": 20.0, "width": 100.0, "height": 0.0},
        }],
    }})
}

fn chart_source() -> Source {
    Source {
        worksheet_part: "xl/worksheets/sheet1.xml".into(),
        parts: BTreeMap::new(),
        objects: vec![Object {
            shape_id: 7,
            parent_shape_ids: vec![],
            name: "Chart 7".into(),
            shape_kind: 3,
        }],
    }
}

#[test]
fn retains_collapsed_chart_identity_without_inferring_pixel_equivalence() -> Result<()> {
    validate_inventory(&chart_source(), "Data", &chart_inventory())
}

#[test]
fn rejects_missing_changed_and_unowned_objects() {
    let source = chart_source();
    let mut observed = chart_inventory();
    observed["legacy_controls"]["objects"] = json!([]);
    assert!(validate_inventory(&source, "Data", &observed).is_err());
    let mut observed = chart_inventory();
    observed["legacy_controls"]["objects"][0]["shape_id"] = json!(8);
    assert!(validate_inventory(&source, "Data", &observed).is_err());
    let mut observed = chart_inventory();
    observed["legacy_controls"]["owned_excel_started_unix_ms"] = json!(0);
    assert!(validate_inventory(&source, "Data", &observed).is_err());
    let mut observed = chart_inventory();
    observed["legacy_controls"]["objects"][0]["parent_shape_ids"] = json!([99]);
    assert!(validate_inventory(&source, "Data", &observed).is_err());
}

#[test]
fn accepts_a_coalesced_whole_canvas_strip_without_requiring_the_full_grid_literal() -> Result<()> {
    let mut value = request();
    value["aliases"][0]["range"] = json!("A1:AB123");
    let plan = parse_request(&value)?;
    let selected: BTreeSet<_> = (0..1024)
        .map(|index| Candidate {
            sheet: "Data".into(),
            cell: Rectangle {
                top: 1,
                bottom: 128,
                left: index * 16 + 1,
                right: (index + 1) * 16,
            }
            .address(),
        })
        .collect();
    assert_eq!(selected.len(), 1024);
    let parents = super::super::capture_layout::coalesce(&selected)?;
    let requested = plan.aliases[0].requested_parent(&parents)?;
    assert_eq!(requested.cell, "A1:XFD128");
    assert_eq!(super::super::capture_layout::coalesce(&parents)?, parents);
    Ok(())
}

#[test]
fn rejects_alias_expansion_or_replacement_of_separate_parent_regions() -> Result<()> {
    let plan = parse_request(&request())?;
    let selected = BTreeSet::from([Candidate {
        sheet: "Data".into(),
        cell: "A1:AI128".into(),
    }]);
    assert!(plan.aliases[0].requested_parent(&selected).is_err());
    let selected = BTreeSet::from([
        Candidate {
            sheet: "Data".into(),
            cell: "A1:AI168".into(),
        },
        Candidate {
            sheet: "Data".into(),
            cell: "AK1:AL168".into(),
        },
    ]);
    assert!(plan.aliases[0].requested_parent(&selected).is_err());
    Ok(())
}

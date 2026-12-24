//! Counterexamples for flat blank rows under inherited column color bands.
use super::VisualBounds;
use crate::regression::{targeted_comparison::content_bounds::Rectangle, xml_views::Reader};
use anyhow::{Context, Result};
use excel_shrink_core::models::Xf;
use std::collections::BTreeSet;

const HIDDEN: &str =
    r#"<sheetViews><sheetView workbookViewId="0" showGridLines="0"/></sheetViews>"#;
const ROW: &str =
    r#"<row r="137" ht="27" customHeight="1" x14ac:dyDescent="0.2"><c r="A137" s="1"/></row>"#;

fn bounds(
    row: &str,
    views: &str,
    drawing: bool,
    native: bool,
    finite: Rectangle,
) -> Result<(bool, Rectangle)> {
    let styles = [
        Xf::default(),
        Xf {
            font_id: Some(23),
            ..Default::default()
        },
        Xf {
            fill_id: Some(2),
            has_visible_fill: true,
            apply_fill: true,
            ..Default::default()
        },
        Xf {
            has_visible_border: true,
            ..Default::default()
        },
    ];
    let object = if drawing {
        r#"<drawing r:id="rId1"/>"#
    } else {
        ""
    };
    let xml = format!(
        r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:x14ac="http://schemas.microsoft.com/office/spreadsheetml/2009/9/ac">{views}<sheetFormatPr defaultRowHeight="12.75" x14ac:dyDescent="0.2"/><cols><col min="1" max="3" style="0"/><col min="4" max="16384" style="2"/></cols><sheetData>{row}</sheetData>{object}</worksheet>"#
    );
    let mut bounds = VisualBounds::new(&styles);
    bounds.set_native_object_bounds_qualified(native);
    let mut reader = Reader::<32>::new(xml.as_bytes())?;
    while let Some(tag) = reader.next()? {
        bounds.observe_defaults(tag)?;
        bounds.observe_row_structure(tag);
        bounds.observe(tag)?;
    }
    let fills = BTreeSet::from([2]);
    if !bounds.finish_background_bands(&fills, finite, true) {
        bounds.finish_columns(&fills, finite, false);
    }
    Ok((
        bounds.unpainted_blank_row_tail_excluded,
        bounds.bounds.context("Bounds missing")?,
    ))
}

#[test]
fn fixed_and_default_plain_cells_preserve_inherited_column_bands() -> Result<()> {
    let finite = Rectangle::parse("A1:C3")?;
    for row in [
        ROW.to_owned(),
        ROW.replace("ht=\"27\" customHeight=\"1\" ", ""),
        ROW.replace("customHeight=\"1\"", "customHeight=\"true\""),
    ] {
        let (excluded, extent) = bounds(&row, HIDDEN, false, false, finite)?;
        assert!(excluded);
        assert!(extent.bottom < 137);
    }
    // Height obligations inside a later data/paint frontier are retained.
    let (excluded, extent) = bounds(ROW, HIDDEN, false, false, Rectangle::parse("A1:C150")?)?;
    assert!(!excluded);
    assert!(extent.bottom >= 150);
    Ok(())
}

#[test]
fn fixed_geometry_with_drawings_requires_native_qualification() -> Result<()> {
    let finite = Rectangle::parse("A1:C3")?;
    for native in [false, true] {
        let (excluded, extent) = bounds(ROW, HIDDEN, true, native, finite)?;
        assert_eq!(excluded, native);
        assert_eq!(extent.bottom < 137, native);
    }
    Ok(())
}

#[test]
fn colour_erasure_data_borders_unknown_metadata_and_visible_gridlines_remain_captures() -> Result<()>
{
    let finite = Rectangle::parse("A1:C3")?;
    for row in [
        ROW.replace("A137", "D137"),
        ROW.replace("r=\"137\"", "r=\"137\" s=\"1\" customFormat=\"1\""),
        ROW.replace("r=\"137\"", "r=\"137\" s=\"0\" customFormat=\"1\""), // No-fill cell erases the colored column.
        ROW.replace("s=\"1\"", "s=\"2\""),
        ROW.replace("s=\"1\"", "s=\"3\""),
        ROW.replace("s=\"1\"", "s=\"999\""),
        ROW.replace(
            "<c r=\"A137\" s=\"1\"/>",
            "<c r=\"A137\" s=\"1\"><v>0</v></c>",
        ),
        ROW.replace(
            "<c r=\"A137\" s=\"1\"/>",
            "<c r=\"A137\" s=\"1\"><f>1</f><v>1</v></c>",
        ),
        ROW.replace("s=\"1\"/>", "s=\"1\" cm=\"0\"/>"),
        ROW.replace("s=\"1\"/>", "s=\"1\"></c>"),
        ROW.replace("customHeight=\"1\"", "customHeight=\"0\""),
        ROW.replace("ht=\"27\"", "ht=\"0\""),
        ROW.replace("ht=\"27\"", "ht=\"NaN\""),
        ROW.replace("ht=\"27\"", "ht=\"410\""),
        ROW.replace("r=\"137\"", "r=\"137\" hidden=\"0\""),
        ROW.replace("r=\"137\"", "r=\"137\" outlineLevel=\"0\""),
        ROW.replace("r=\"137\"", "r=\"137\" unknown=\"1\""),
        ROW.replace("x14ac:dyDescent=\"0.2\"", "x14ac:dyDescent=\"0.3\""),
    ] {
        assert_ne!(row, ROW);
        let (excluded, extent) = bounds(&row, HIDDEN, false, false, finite)?;
        assert!(!excluded, "{row}");
        assert!(extent.bottom >= 137, "{row}");
    }
    for views in [
        "".to_owned(),
        HIDDEN.replace("showGridLines=\"0\"", "showGridLines=\"1\""),
        HIDDEN.replace(
            "</sheetViews>",
            "<sheetView workbookViewId=\"1\" showGridLines=\"1\"/></sheetViews>",
        ),
    ] {
        let (excluded, extent) = bounds(ROW, &views, false, false, finite)?;
        assert!(!excluded);
        assert!(extent.bottom >= 137);
    }
    Ok(())
}

#[test]
#[ignore = "Requires POWER_EAST_EMPTY_TAIL_CASE and POWER_EAST_EMPTY_TAIL_PLAN_OUTPUT"]
fn actual_saved_pair_planning_preserves_native_objects_and_full_width() -> Result<()> {
    use crate::regression::targeted_comparison::xml_changes::Snapshot;
    use anyhow::ensure;
    use serde_json::Value;
    use std::{fs, path::PathBuf};
    let case = PathBuf::from(std::env::var("POWER_EAST_EMPTY_TAIL_CASE")?);
    let native: Vec<Value> = serde_json::from_slice(&fs::read(
        case.join("comparison/native-drawing-bounds.json"),
    )?)?;
    let temp_root = std::env::temp_dir().canonicalize()?;
    let directory = temp_root.join(format!("empty-cell-tail-plan-{}", uuid::Uuid::new_v4()));
    fs::create_dir(&directory)?;
    let result = (|| -> Result<Vec<Value>> {
        let mut observations = Vec::new();
        for lane in ["OR", "SDR"] {
            let record = native
                .iter()
                .find(|record| record["lane"] == lane)
                .context("Saved native state missing")?;
            ensure!(
                record["qualified"] == true,
                "Real native object qualification missing"
            );
            let path = case.join(format!("comparison/{lane}-rebuilt.xlsx"));
            let sha = deltasieve_engine::reuse::file_sha256(&path)?;
            ensure!(
                record["workbook_sha256"].as_str() == Some(sha.as_str()),
                "Saved workbook changed"
            );
            let qualified = BTreeSet::from(["Power East P&L".to_owned()]);
            let snapshot = Snapshot::read_with_qualified_form_controls(
                &path, &directory, &qualified, &qualified, &qualified,
            )?;
            let sheet = snapshot
                .sheets
                .get("Power East P&L")
                .context("Saved sheet missing")?;
            let bounds = sheet.visual_bounds.context("Planning bounds missing")?;
            ensure!(
                sheet.right == 16384 && bounds.right == 16384 && bounds.bottom <= 233,
                "Candidate did not retain full width or close the fixed empty tail: {:?}",
                bounds
            );
            observations.push(serde_json::json!({"lane":lane,"source_sha256":sha,
                "bounds":bounds,"bottom":sheet.bottom,
                "unpainted_blank_row_tail_excluded":sheet.unpainted_blank_row_tail_excluded,
                "recorded_native_objects_only":true,"new_pixel_scope_qualification":false}));
        }
        Ok(observations)
    })();
    let resolved = directory.canonicalize()?;
    ensure!(
        resolved.starts_with(&temp_root) && resolved.parent() == Some(temp_root.as_path()),
        "Plan cleanup escaped owned temp directory"
    );
    fs::remove_dir_all(&resolved)?;
    fs::write(
        std::env::var("POWER_EAST_EMPTY_TAIL_PLAN_OUTPUT")?,
        serde_json::to_vec_pretty(&result?)?,
    )?;
    Ok(())
}

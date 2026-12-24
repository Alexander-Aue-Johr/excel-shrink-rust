//! Keep dependency exclusions distinct from whole-chart pixel observations.
use super::{
    host::ExcelHost,
    image_comparison::ImageComparisons,
    telemetry::{LaneId, Telemetry},
};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub(super) struct Chart {
    pub sheet: String,
    pub name: String,
    #[serde(default)]
    pub index: Option<usize>,
    #[serde(default)]
    pub kind: ChartKind,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum ChartKind {
    #[default]
    Embedded,
    ChartSheet,
}

#[derive(Clone, Debug, Deserialize)]
pub(super) struct Inventory {
    #[serde(flatten)]
    pub chart: Chart,
    pub geometry: Option<serde_json::Value>,
}

impl Inventory {
    /// Old workers or chart sheets without complete live geometry cannot prove equality.
    pub fn valid_geometry(&self) -> Result<super::capture_layout::Geometry> {
        serde_json::from_value::<super::capture_layout::Geometry>(
            self.geometry
                .clone()
                .context("Missing live chart geometry")?,
        )?
        .validate()
    }
}

pub(super) struct Capture {
    geometry: serde_json::Value,
    image: ChartImage,
    warning_acknowledgements: Vec<serde_json::Value>,
}

enum ChartImage {
    Rendered(PathBuf),
    ZeroArea,
    UnchangedDependencies,
}

impl Capture {
    fn path(&self) -> Option<&PathBuf> {
        match &self.image {
            ChartImage::Rendered(path) => Some(path),
            ChartImage::ZeroArea => None,
            ChartImage::UnchangedDependencies => None,
        }
    }
    fn rendering(&self) -> &'static str {
        match self.image {
            ChartImage::Rendered(_) => "captured",
            ChartImage::ZeroArea => "zero-area-chart",
            ChartImage::UnchangedDependencies => "unchanged-chart-dependencies",
        }
    }
}

pub(super) type Captures = BTreeMap<Chart, Capture>;

#[derive(Serialize)]
pub(super) struct Finding {
    pub sheet: String,
    pub chart: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chart_index: Option<usize>,
    pub kind: ChartKind,
    pub presence_differs: bool,
    pub pixels_differ: bool,
    pub geometry_differs: bool,
    pub pixels_compared: bool,
    pub dependencies_unchanged: bool,
    pub rendering_differs: bool,
    pub left_rendering: Option<&'static str>,
    pub right_rendering: Option<&'static str>,
    pub left_image: Option<PathBuf>,
    pub right_image: Option<PathBuf>,
    pub left_geometry: Option<serde_json::Value>,
    pub right_geometry: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub left_warning_acknowledgements: Vec<serde_json::Value>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub right_warning_acknowledgements: Vec<serde_json::Value>,
}

/// Observe every chart; export positive-area charts and reject unexplained missing images.
pub(super) fn capture(
    excel: &mut ExcelHost,
    lane: LaneId,
    directory: &Path,
    telemetry: &Telemetry,
    inventory: Vec<Inventory>,
    skipped: &BTreeSet<Chart>,
) -> Result<Captures> {
    fs::create_dir_all(directory)?;
    let mut captures = BTreeMap::new();
    for entry in inventory {
        let chart = entry.chart;
        ensure!(
            !captures.contains_key(&chart),
            "Duplicate chart identity: {} / {}",
            chart.sheet,
            chart.name
        );
        telemetry.update(|state| {
            state.lane(lane).current_sheet = Some(chart.sheet.clone());
            state.lane(lane).current_range = Some(format!("Chart: {}", chart.name));
        })?;
        let name = format!("{:x}", Sha256::digest(serde_json::to_vec(&chart)?));
        let path = directory.join(format!("{name}.image"));
        let capture = if skipped.contains(&chart) {
            Capture {
                geometry: entry
                    .geometry
                    .context("Skipped chart requires live geometry")?,
                image: ChartImage::UnchangedDependencies,
                warning_acknowledgements: Vec::new(),
            }
        } else {
            export(excel, lane, &chart, path, telemetry)?
        };
        captures.insert(chart, capture);
    }
    Ok(captures)
}

fn export(
    excel: &mut ExcelHost,
    lane: LaneId,
    chart: &Chart,
    path: PathBuf,
    telemetry: &Telemetry,
) -> Result<Capture> {
    let response = excel.capture_chart(lane, chart, &path, telemetry)?;
    let geometry = response["geometry"].clone();
    let warning_acknowledgements = read_warning_acknowledgements(&response)?;
    if response["non_rendering"] == true {
        let width = geometry["width"]
            .as_f64()
            .filter(|v| v.is_finite() && *v >= 0.0);
        let height = geometry["height"]
            .as_f64()
            .filter(|v| v.is_finite() && *v >= 0.0);
        ensure!(
            width.is_some() && height.is_some() && (width == Some(0.0) || height == Some(0.0)),
            "Missing chart image is not explained by measured zero area"
        );
        telemetry.progress(|state| state.capture_progress_sequence += 1)?;
        return Ok(Capture {
            geometry,
            image: ChartImage::ZeroArea,
            warning_acknowledgements,
        });
    }
    let image = image::ImageReader::open(&path)?
        .with_guessed_format()?
        .decode()?;
    ensure!(
        image.width() > 0 && image.height() > 0,
        "Empty chart export"
    );
    telemetry.update(|state| {
        state.capture_success_sequence += 1;
        state.capture_progress_sequence += 1;
        state.lane(lane).record_capture(
            &chart.sheet,
            &format!("Chart: {}", chart.name),
            &path,
            &geometry,
        );
    })?;
    Ok(Capture {
        geometry,
        image: ChartImage::Rendered(path),
        warning_acknowledgements,
    })
}

pub(super) fn image_count(captures: &Captures) -> usize {
    captures
        .values()
        .filter(|capture| capture.path().is_some())
        .count()
}

/// Keep rendering-environment observations separate from geometry and pixel verdicts.
fn read_warning_acknowledgements(response: &serde_json::Value) -> Result<Vec<serde_json::Value>> {
    let Some(value) = response.get("warning_acknowledgements") else {
        return Ok(Vec::new());
    };
    let records = value
        .as_array()
        .context("Malformed chart-warning evidence")?;
    for record in records {
        ensure!(
            record["kind"] == "logarithmic_chart_nonpositive_values"
                && record["action"] == "acknowledge_information"
                && record["pid"].as_u64().is_some_and(|pid| pid > 0)
                && record["process_started_unix_ms"]
                    .as_i64()
                    .is_some_and(|time| time > 0)
                && record["names"]
                    .as_array()
                    .is_some_and(|names| names.len() == 1
                        && names[0].as_str().is_some_and(|name| !name.is_empty()))
                && record["observed_at"]
                    .as_str()
                    .is_some_and(|time| !time.is_empty()),
            "Incomplete or unknown chart-warning acknowledgement"
        );
    }
    Ok(records.clone())
}

/// Compare the union: an added/deleted chart is a difference, never identical evidence.
pub(super) fn compare(
    left: &Captures,
    right: &Captures,
    comparisons: &mut ImageComparisons,
) -> Result<Vec<Finding>> {
    let charts: BTreeSet<_> = left.keys().chain(right.keys()).collect();
    charts
        .into_iter()
        .map(|chart| {
            let a = left.get(chart);
            let b = right.get(chart);
            let (pixels_differ, geometry_differs, pixels_compared, rendering_differs) = match (a, b)
            {
                (Some(a), Some(b)) => {
                    let pixels = match (a.path(), b.path()) {
                        (Some(left), Some(right)) => Some(comparisons.differ(left, right)?),
                        _ => None,
                    };
                    (
                        pixels.unwrap_or(false),
                        comparable_geometry(&a.geometry) != comparable_geometry(&b.geometry),
                        pixels.is_some(),
                        a.rendering() != b.rendering(),
                    )
                }
                _ => (false, false, false, false),
            };
            Ok(Finding {
                sheet: chart.sheet.clone(),
                chart: chart.name.clone(),
                chart_index: chart.index,
                kind: chart.kind,
                presence_differs: a.is_none() || b.is_none(),
                pixels_differ,
                geometry_differs,
                pixels_compared,
                dependencies_unchanged: a.zip(b).is_some_and(|(a, b)| {
                    matches!(a.image, ChartImage::UnchangedDependencies)
                        && matches!(b.image, ChartImage::UnchangedDependencies)
                }),
                rendering_differs,
                left_rendering: a.map(Capture::rendering),
                right_rendering: b.map(Capture::rendering),
                left_image: a.and_then(Capture::path).cloned(),
                right_image: b.and_then(Capture::path).cloned(),
                left_geometry: a.map(|e| e.geometry.clone()),
                right_geometry: b.map(|e| e.geometry.clone()),
                left_warning_acknowledgements: a
                    .map(|e| e.warning_acknowledgements.clone())
                    .unwrap_or_default(),
                right_warning_acknowledgements: b
                    .map(|e| e.warning_acknowledgements.clone())
                    .unwrap_or_default(),
            })
        })
        .collect()
}

/// Process ownership is retained as evidence, but is not a visual layout property.
/// Keep every ancestry, visibility and measured-geometry field in the comparison.
fn comparable_geometry(geometry: &serde_json::Value) -> serde_json::Value {
    let mut result = geometry.clone();
    if result["export_method"] == "officejs-parent-group-v1" {
        if let Some(group) = result
            .get_mut("group_capture")
            .and_then(serde_json::Value::as_object_mut)
        {
            group.remove("native_pid");
            group.remove("native_started_ms");
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parent_group_process_ownership_is_not_a_geometry_difference() {
        let left = json!({
            "export_method":"officejs-parent-group-v1", "top":10, "left":0, "width":400, "height":200,
            "group_capture": {"native_pid":10,"native_started_ms":100,
                "native_chain":[{"name":"Chart 5","width":390}],"observed_root":{"name":"Group 4"}}
        });
        let mut right = left.clone();
        right["group_capture"]["native_pid"] = json!(20);
        right["group_capture"]["native_started_ms"] = json!(200);
        assert_eq!(comparable_geometry(&left), comparable_geometry(&right));
        assert_ne!(left, right); // Raw report evidence remains untouched.
        for (field, value) in [
            ("width", json!(401)),
            ("export_method", json!("native-existing-process")),
        ] {
            let mut changed = right.clone();
            changed[field] = value;
            assert_ne!(comparable_geometry(&left), comparable_geometry(&changed));
        }
        right["group_capture"]["native_chain"][0]["width"] = json!(391);
        assert_ne!(comparable_geometry(&left), comparable_geometry(&right));
    }

    #[test]
    fn dependency_exclusions_do_not_claim_pixel_comparisons() -> Result<()> {
        let captures = BTreeMap::from([(
            Chart {
                sheet: "Data".into(),
                name: "Chart 1".into(),
                index: Some(0),
                kind: ChartKind::Embedded,
            },
            Capture {
                geometry: json!({"top":0,"left":0,"width":400,"height":200}),
                image: ChartImage::UnchangedDependencies,
                warning_acknowledgements: Vec::new(),
            },
        )]);
        let findings = compare(&captures, &captures, &mut ImageComparisons::default())?;
        assert!(findings[0].dependencies_unchanged);
        assert!(!findings[0].pixels_compared && !findings[0].pixels_differ);
        assert!(findings[0].left_image.is_none() && findings[0].right_image.is_none());
        assert_eq!(image_count(&captures), 0);
        Ok(())
    }

    #[test]
    fn removed_chart_is_reported_without_inventing_partner_evidence() -> Result<()> {
        let left = BTreeMap::from([(
            Chart {
                sheet: "Data".into(),
                name: "Chart 1".into(),
                index: None,
                kind: ChartKind::Embedded,
            },
            Capture {
                geometry: json!({"visibility": 0, "page_chart_size": 1}),
                image: ChartImage::Rendered("original.jpg".into()),
                warning_acknowledgements: Vec::new(),
            },
        )]);
        let findings = compare(&left, &BTreeMap::new(), &mut ImageComparisons::default())?;
        assert_eq!(findings.len(), 1);
        assert!(findings[0].presence_differs);
        assert!(findings[0].right_image.is_none());
        assert_eq!(
            findings[0].left_geometry,
            Some(json!({"visibility": 0, "page_chart_size": 1}))
        );
        assert!(findings[0].right_geometry.is_none());
        Ok(())
    }

    #[test]
    fn missing_export_is_an_error_when_both_inventories_contain_the_chart() {
        let captures = BTreeMap::from([(
            Chart {
                sheet: "Data".into(),
                name: "Chart 1".into(),
                index: None,
                kind: ChartKind::Embedded,
            },
            Capture {
                geometry: json!({}),
                image: ChartImage::Rendered("missing-chart-export.jpg".into()),
                warning_acknowledgements: Vec::new(),
            },
        )]);
        assert!(compare(&captures, &captures, &mut ImageComparisons::default()).is_err());
    }

    #[test]
    fn a_collapsed_chart_is_a_geometry_change_without_a_fabricated_pixel_comparison() -> Result<()>
    {
        let chart = Chart {
            sheet: "Data".into(),
            name: "Chart 11".into(),
            index: None,
            kind: ChartKind::Embedded,
        };
        let before = BTreeMap::from([(
            chart.clone(),
            Capture {
                geometry: json!({"width":1072.0,"height":400.0}),
                image: ChartImage::Rendered("already-validated.png".into()),
                warning_acknowledgements: Vec::new(),
            },
        )]);
        let after = BTreeMap::from([(
            chart,
            Capture {
                geometry: json!({"width":1072.0,"height":0.0}),
                image: ChartImage::ZeroArea,
                warning_acknowledgements: Vec::new(),
            },
        )]);
        let findings = compare(&before, &after, &mut ImageComparisons::default())?;
        assert!(findings[0].geometry_differs && findings[0].rendering_differs);
        assert!(!findings[0].pixels_compared);
        assert_eq!(findings[0].right_rendering, Some("zero-area-chart"));
        assert!(findings[0].right_image.is_none());
        assert_eq!(image_count(&after), 0);
        let same = compare(&after, &after, &mut ImageComparisons::default())?;
        assert!(
            !same[0].pixels_compared && !same[0].geometry_differs && !same[0].rendering_differs
        );
        Ok(())
    }

    #[test]
    fn duplicate_names_remain_separate_and_a_missing_object_is_reported() -> Result<()> {
        let chart = |index| Chart {
            sheet: "Summary".into(),
            name: "Chart 1".into(),
            index: Some(index),
            kind: ChartKind::Embedded,
        };
        let capture = || Capture {
            geometry: json!({"width": 0, "height": 80}),
            image: ChartImage::ZeroArea,
            warning_acknowledgements: Vec::new(),
        };
        let before = BTreeMap::from([(chart(0), capture()), (chart(1), capture())]);
        let after = BTreeMap::from([(chart(0), capture())]);
        let findings = compare(&before, &after, &mut ImageComparisons::default())?;
        assert_eq!(findings.len(), 2);
        assert!(!findings[0].presence_differs);
        assert!(findings[1].presence_differs);
        assert_eq!(findings[1].chart_index, Some(1));
        let legacy: Chart = serde_json::from_value(json!({"sheet":"Summary", "name":"Chart 1"}))?;
        assert_eq!(legacy.index, None);
        Ok(())
    }

    #[test]
    fn warning_metadata_does_not_change_chart_geometry_or_rendering() -> Result<()> {
        let chart = Chart {
            sheet: "Data".into(),
            name: "Chart 1".into(),
            index: Some(0),
            kind: ChartKind::Embedded,
        };
        let make_capture = |pid| Capture {
            geometry: json!({"top":0,"left":0,"width":0,"height":200}),
            image: ChartImage::ZeroArea,
            warning_acknowledgements: vec![json!({"pid":pid})],
        };
        let left = BTreeMap::from([(chart.clone(), make_capture(100))]);
        let right = BTreeMap::from([(chart, make_capture(200))]);
        let findings = compare(&left, &right, &mut ImageComparisons::default())?;
        assert!(!findings[0].geometry_differs && !findings[0].rendering_differs);
        assert!(!findings[0].pixels_compared);
        assert_eq!(findings[0].left_warning_acknowledgements[0]["pid"], 100);
        assert_eq!(findings[0].right_warning_acknowledgements[0]["pid"], 200);
        Ok(())
    }

    #[test]
    fn warning_transport_refuses_malformed_or_unknown_observations() -> Result<()> {
        assert!(read_warning_acknowledgements(&json!({}))?.is_empty());
        for malformed in [
            json!(null),
            json!({}),
            json!([{}]),
            json!([{"kind":"other"}]),
        ] {
            assert!(
                read_warning_acknowledgements(&json!({"warning_acknowledgements":malformed}))
                    .is_err()
            );
        }
        let known = json!({"kind":"logarithmic_chart_nonpositive_values", "action":"acknowledge_information",
                           "pid":123, "process_started_unix_ms":1796430000000_i64,
                           "names":["Exact warning checked by the native owner-bound helper"], "observed_at":"2026-12-05T00:00:00Z"});
        assert_eq!(
            read_warning_acknowledgements(&json!({"warning_acknowledgements":[known]}))?.len(),
            1
        );
        Ok(())
    }

    #[test]
    fn warning_metadata_does_not_hide_changed_chart_pixels() -> Result<()> {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "chart-warning-pixels-{}-{nonce}",
            std::process::id()
        ));
        fs::create_dir(&directory)?;
        let left_path = directory.join("left.png");
        let right_path = directory.join("right.png");
        image::RgbImage::from_pixel(2, 2, image::Rgb([255, 0, 0])).save(&left_path)?;
        image::RgbImage::from_pixel(2, 2, image::Rgb([0, 0, 255])).save(&right_path)?;
        let chart = Chart {
            sheet: "Data".into(),
            name: "Chart 1".into(),
            index: Some(0),
            kind: ChartKind::Embedded,
        };
        let make_capture = |path| Capture {
            geometry: json!({"top":0,"left":0,"width":2,"height":2}),
            image: ChartImage::Rendered(path),
            warning_acknowledgements: vec![json!({"kind":"logarithmic_chart_nonpositive_values"})],
        };
        let left = BTreeMap::from([(chart.clone(), make_capture(left_path))]);
        let right = BTreeMap::from([(chart, make_capture(right_path))]);
        let findings = compare(&left, &right, &mut ImageComparisons::default())?;
        assert!(findings[0].pixels_compared && findings[0].pixels_differ);
        assert!(!findings[0].geometry_differs);
        Ok(())
    }
}

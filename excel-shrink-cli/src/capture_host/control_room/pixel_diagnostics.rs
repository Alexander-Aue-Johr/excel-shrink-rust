//! Lazy, cached inspection of immutable evidence. These numbers describe image
//! differences; they never change the scientific comparison verdict.
use super::*;
use image::{ImageEncoder, Rgba, RgbaImage};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

static DIAGNOSTICS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);
const BLOCK_SIZE: u32 = 64;

#[derive(serde::Deserialize)]
pub(super) struct Options {
    region: Option<String>,
}

pub(super) async fn inspect(
    State(room): State<Arc<Room>>,
    RoutePath(id): RoutePath<String>,
    Query(options): Query<Options>,
) -> HttpResult<Json<Value>> {
    safe_id(&id)?;
    // Waiting requests retain identifiers until their report can be inspected.
    let _permit = DIAGNOSTICS
        .acquire()
        .await
        .context("Pixel diagnostics stopped")?;
    let Json(report) = targeted::report(State(room.clone()), RoutePath(id.clone())).await?;
    let study = room
        .root
        .parent()
        .context("Missing study directory")?
        .to_owned();
    let mut identity = serde_json::to_vec(&report)?;
    identity.extend_from_slice(options.region.as_deref().unwrap_or("summary").as_bytes());
    let hash = format!("{:x}", Sha256::digest(identity));
    let cache = study
        .join(".diagnostics/pixel-v4")
        .join(format!("{hash}.json"));
    if cache.is_file() {
        return Ok(Json(read_object(&cache, SNAPSHOT_LIMIT).await?));
    }
    let result = tokio::task::spawn_blocking(move || {
        inspect_report(
            &study,
            &id,
            &hash,
            &cache,
            report,
            options.region.as_deref(),
        )
    })
    .await
    .context("Inspect retained pixels")??;
    Ok(Json(result))
}

fn inspect_report(
    study: &Path,
    id: &str,
    hash: &str,
    cache: &Path,
    report: Value,
    selected: Option<&str>,
) -> Result<Value> {
    if cache.is_file() {
        return Ok(serde_json::from_reader(std::fs::File::open(cache)?)?);
    }
    let mut regions = Vec::new();
    let mut totals = Totals::default();
    let mut measured: HashMap<(String, String), Value> = HashMap::new();
    for (pair_index, pair) in report["comparisons"]
        .as_array()
        .context("Missing comparison pairs")?
        .iter()
        .enumerate()
    {
        for kind in ["findings", "charts"] {
            for (finding_index, finding) in pair[kind].as_array().into_iter().flatten().enumerate()
            {
                let region_key = format!("{pair_index}:{kind}:{finding_index}");
                if selected.is_some_and(|key| key != region_key) {
                    continue;
                }
                if ![
                    "pixels_differ",
                    "geometry_differs",
                    "presence_differs",
                    "rendering_differs",
                ]
                .iter()
                .any(|key| finding[*key] == true)
                {
                    continue;
                }
                let left = finding["left_png"]
                    .as_str()
                    .or(finding["left_image"].as_str());
                let right = finding["right_png"]
                    .as_str()
                    .or(finding["right_image"].as_str());
                let (Some(left), Some(right)) = (left, right) else {
                    totals.unmeasured_regions += 1;
                    continue;
                };
                let key = (left.to_owned(), right.to_owned());
                let metrics = if let Some(metrics) = measured.get(&key) {
                    metrics.clone()
                } else {
                    let left = evidence_path(study, id, left)?;
                    let right = evidence_path(study, id, right)?;
                    let (metrics, overlay) = compare_pixels(
                        &read_png(&left)?,
                        &read_png(&right)?,
                        selected.is_some(),
                    );
                    let mut metrics = metrics;
                    if let Some(overlay) = overlay {
                        let relative =
                            format!("evidence/{id}/diagnostics/{hash}-{}.png", measured.len());
                        let path = confined_path(study, &relative)?;
                        std::fs::create_dir_all(
                            path.parent().context("Missing overlay directory")?,
                        )?;
                        let mut png = Vec::new();
                        image::codecs::png::PngEncoder::new(&mut png).write_image(
                            overlay.as_raw(),
                            overlay.width(),
                            overlay.height(),
                            image::ExtendedColorType::Rgba8,
                        )?;
                        crate::regression::write_atomic_artifact(&path, &png)?;
                        metrics["overlay_url"] = json!(format!("/api/{}", relative));
                    }
                    measured.insert(key, metrics.clone());
                    metrics
                };
                totals.add(&metrics);
                if selected.is_some() {
                    regions.push(json!({"pair_index":pair_index,"kind":kind,"finding_index":finding_index,"metrics":metrics}));
                }
            }
        }
    }
    let result = json!({"version":1,"report_key":hash,"report_id":report["_evidence_id"],"regions":regions,"summary":totals});
    std::fs::create_dir_all(
        cache
            .parent()
            .context("Missing diagnostic cache directory")?,
    )?;
    crate::regression::write_atomic_artifact(cache, &serde_json::to_vec(&result)?)?;
    Ok(result)
}

fn evidence_path(study: &Path, id: &str, relative: &str) -> Result<PathBuf> {
    let path = Path::new(relative);
    let relative = if path.is_absolute() {
        // Older portable reports retained absolute upload paths. Accept those
        // only after resolving them inside this study and the same workbook.
        let root = std::fs::canonicalize(study)?;
        std::fs::canonicalize(path)?
            .strip_prefix(root)?
            .to_string_lossy()
            .replace('\\', "/")
    } else {
        relative.to_owned()
    };
    anyhow::ensure!(
        relative.starts_with(&format!("evidence/{id}/"))
            && (relative.ends_with(".png") || relative.ends_with(".image")),
        "Pixel diagnostics require retained evidence from this workbook"
    );
    confined_path(study, &relative)
}

/// Native chart exports use a `.image` filename but still contain PNG bytes.
fn read_png(path: &Path) -> Result<RgbaImage> {
    let source = std::io::BufReader::new(std::fs::File::open(path)?);
    Ok(image::ImageReader::with_format(source, image::ImageFormat::Png)
        .decode()?
        .to_rgba8())
}

#[derive(Default, serde::Serialize)]
struct Totals {
    unmeasured_regions: u64,
    changed_pixels: u64,
    unmatched_pixels: u64,
    unmatched_nonwhite_pixels: u64,
    max_channel_delta: u64,
    total_channel_delta: u64,
}

impl Totals {
    fn add(&mut self, metrics: &Value) {
        self.changed_pixels += metrics["changed_pixels"].as_u64().unwrap_or(0);
        self.unmatched_pixels += metrics["unmatched_pixels"].as_u64().unwrap_or(0);
        self.unmatched_nonwhite_pixels +=
            metrics["unmatched_nonwhite_pixels"].as_u64().unwrap_or(0);
        self.max_channel_delta = self
            .max_channel_delta
            .max(metrics["max_channel_delta"].as_u64().unwrap_or(0));
        self.total_channel_delta += metrics["total_channel_delta"].as_u64().unwrap_or(0);
    }
}

/// A tight pixel bound within one display block, not a capture selection rule.
struct Hotspot {
    x: u32,
    y: u32,
    right: u32,
    bottom: u32,
    pixels: u64,
    delta_sum: u64,
    unpaired: bool,
}

impl Hotspot {
    fn new(x: u32, y: u32, unpaired: bool) -> Self {
        Self {
            x,
            y,
            right: x,
            bottom: y,
            pixels: 0,
            delta_sum: 0,
            unpaired,
        }
    }

    fn observe(&mut self, x: u32, y: u32, delta: u64) {
        self.x = self.x.min(x);
        self.y = self.y.min(y);
        self.right = self.right.max(x);
        self.bottom = self.bottom.max(y);
        self.pixels += 1;
        self.delta_sum += delta;
    }
}

/// Compare aligned overlapping RGBA pixels. Exterior pixels stay a separate
/// measurement: a differently sized capture is not a changed common pixel.
pub(crate) fn compare_pixels(
    left: &RgbaImage,
    right: &RgbaImage,
    details: bool,
) -> (Value, Option<RgbaImage>) {
    let width = left.width().min(right.width());
    let height = left.height().min(right.height());
    let mut totals = Totals::default();
    let mut blocks: BTreeMap<(bool, u32, u32), Hotspot> = BTreeMap::new();
    let mut overlay = None;
    for y in 0..height {
        for x in 0..width {
            let a = left.get_pixel(x, y);
            let b = right.get_pixel(x, y);
            let deltas = std::array::from_fn::<_, 4, _>(|channel| {
                u64::from(a[channel].abs_diff(b[channel]))
            });
            let maximum = *deltas.iter().max().unwrap();
            if maximum == 0 {
                continue;
            }
            let sum: u64 = deltas.iter().sum();
            totals.changed_pixels += 1;
            totals.max_channel_delta = totals.max_channel_delta.max(maximum);
            totals.total_channel_delta += sum;
            if details {
                blocks
                    .entry((false, x / BLOCK_SIZE, y / BLOCK_SIZE))
                    .or_insert_with(|| Hotspot::new(x, y, false))
                    .observe(x, y, sum);
                overlay
                    .get_or_insert_with(|| RgbaImage::new(width, height))
                    .put_pixel(x, y, Rgba([255, 25, 25, 220]));
            }
        }
    }
    totals.unmatched_pixels = u64::from(left.width()) * u64::from(left.height())
        + u64::from(right.width()) * u64::from(right.height())
        - 2 * u64::from(width) * u64::from(height);
    for image in [left, right] {
        for y in 0..image.height() {
            let start = if y < height { width } else { 0 };
            for x in start..image.width() {
                if image.get_pixel(x, y).0 != [255; 4] {
                    totals.unmatched_nonwhite_pixels += 1;
                    if details {
                        blocks
                            .entry((true, x / BLOCK_SIZE, y / BLOCK_SIZE))
                            .or_insert_with(|| Hotspot::new(x, y, true))
                            .observe(x, y, 0);
                    }
                }
            }
        }
    }
    let mut hotspots: Vec<_> = blocks.into_values().collect();
    hotspots.sort_by_key(|block| std::cmp::Reverse((block.delta_sum, block.pixels)));
    let hotspot_count = hotspots.len();
    let hotspots: Vec<_> = hotspots
        .into_iter()
        .take(64)
        .map(|block| {
            json!({
                "x":block.x, "y":block.y, "width":block.right-block.x+1,
                "height":block.bottom-block.y+1, "pixels":block.pixels,
                "delta_sum":block.delta_sum, "unpaired":block.unpaired
            })
        })
        .collect();
    let mut result = serde_json::to_value(&totals).expect("Integer metrics serialize");
    result["hotspots"] = json!(hotspots);
    result["hotspot_count"] = json!(hotspot_count);
    result["overlap_width"] = json!(width);
    result["overlap_height"] = json!(height);
    result["left_width"] = json!(left.width());
    result["left_height"] = json!(left.height());
    result["right_width"] = json!(right.width());
    result["right_height"] = json!(right.height());
    if let Some(pattern) = uniform_vertical_surface(left, right)
        .or_else(|| uniform_horizontal_surface(left, right))
        .or_else(|| {
            (totals.changed_pixels == 0 && totals.unmatched_pixels > 0
                && totals.unmatched_nonwhite_pixels == 0).then(|| json!({
                "assessment":"no_regression_suspected",
                "cause":"blank_capture_extent",
                "basis":"Every overlapping RGBA pixel is identical. All exterior pixels are opaque white.",
                "raw_pixel_verdict_preserved":true,
                "researcher_reviewed":false,
                "scope":"Captured raster extent only. Worksheet placement requires separate geometry evidence."
            }))
        })
    {
        result["surface_pattern_assessment"] = pattern;
    }
    (result, overlay)
}

/// Recognize repeated vertical markers without ignoring any changed common pixel.
/// The first raster row must also agree exactly, including its capture edge.
fn uniform_vertical_surface(left: &RgbaImage, right: &RgbaImage) -> Option<Value> {
    if left.width() == 0 || left.width() != right.width() || left.height().min(right.height()) < 2 {
        return None;
    }
    let stride = left.width() as usize * 4;
    let a = left.as_raw();
    let b = right.as_raw();
    if a[..stride] != b[..stride] {
        return None;
    }
    let profile = &a[stride..2 * stride];
    if !a.chunks_exact(stride).skip(1).all(|row| row == profile)
        || !b.chunks_exact(stride).skip(1).all(|row| row == profile)
    {
        return None;
    }
    let blank = profile.chunks_exact(4).all(|pixel| pixel == [255; 4] || pixel[3] == 0);
    Some(json!({
        "assessment":"no_regression_suspected",
        "cause":if blank {"uniform_blank_surface_extent"} else {"continuous_vertical_marker_extent"},
        "basis":"The complete first rows match exactly. Every remaining row in both captures has the same exact RGBA profile.",
        "row_profile_sha256":format!("{:x}", Sha256::digest(profile)),
        "raw_pixel_verdict_preserved":true,
        "researcher_reviewed":false,
        "scope":"Captured raster pattern. Wider worksheet placement and uncaptured content require separate evidence."
    }))
}

/// A width change across a repeated horizontal band is recorded separately.
/// Exact edge and full-profile equality prevent text or partial shapes matching.
fn uniform_horizontal_surface(left: &RgbaImage, right: &RgbaImage) -> Option<Value> {
    if left.height() == 0 || left.height() != right.height() || left.width().min(right.width()) < 2 {
        return None;
    }
    let mut profile = Vec::with_capacity(left.height() as usize * 4);
    let mut blank = true;
    for y in 0..left.height() {
        if left.get_pixel(0, y) != right.get_pixel(0, y) {
            return None;
        }
        let pixel = left.get_pixel(1, y);
        if [left, right].into_iter().any(|image| {
            (1..image.width()).any(|x| image.get_pixel(x, y) != pixel)
        }) {
            return None;
        }
        blank &= pixel.0 == [255; 4] || pixel[3] == 0;
        profile.extend_from_slice(&pixel.0);
    }
    Some(json!({
        "assessment":"no_regression_suspected",
        "cause":if blank {"uniform_blank_surface_width"} else {"continuous_horizontal_marker_extent"},
        "basis":"The complete first columns match exactly. Every remaining column in both captures has the same exact RGBA profile.",
        "column_profile_sha256":format!("{:x}", Sha256::digest(&profile)),
        "raw_pixel_verdict_preserved":true,
        "researcher_reviewed":false,
        "scope":"Captured raster pattern. Wider worksheet placement and uncaptured content require separate evidence."
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uniform_marker_extent_preserves_raw_difference_counts() {
        let mut left = RgbaImage::from_pixel(5, 8, Rgba([255; 4]));
        let mut right = RgbaImage::from_pixel(5, 4, Rgba([255; 4]));
        for image in [&mut left, &mut right] {
            for y in 1..image.height() { image.put_pixel(3, y, Rgba([200, 255, 255, 255])); }
        }
        let (metrics, _) = compare_pixels(&left, &right, true);
        assert_eq!(metrics["changed_pixels"], 0);
        assert!(metrics["unmatched_nonwhite_pixels"].as_u64().unwrap() > 0);
        assert_eq!(metrics["surface_pattern_assessment"]["cause"], "continuous_vertical_marker_extent");
        right.put_pixel(2, 2, Rgba([0, 0, 0, 255]));
        assert!(uniform_vertical_surface(&left, &right).is_none());
    }

    #[test]
    fn uniform_surface_requires_exact_edges_colors_and_complete_rows() {
        let left = RgbaImage::from_pixel(3, 5, Rgba([255; 4]));
        let mut right = RgbaImage::from_pixel(3, 3, Rgba([255; 4]));
        assert_eq!(uniform_vertical_surface(&left, &right).unwrap()["cause"], "uniform_blank_surface_extent");
        right.put_pixel(0, 0, Rgba([254, 255, 255, 255]));
        assert!(uniform_vertical_surface(&left, &right).is_none());
        assert!(uniform_vertical_surface(&left, &RgbaImage::new(4, 3)).is_none());
        assert!(uniform_vertical_surface(&left, &RgbaImage::new(3, 1)).is_none());
    }

    #[test]
    fn horizontal_marker_requires_complete_columns_and_exact_edges() {
        let mut left = RgbaImage::from_pixel(8, 5, Rgba([255; 4]));
        let mut right = RgbaImage::from_pixel(4, 5, Rgba([255; 4]));
        for image in [&mut left, &mut right] {
            for x in 1..image.width() {
                image.put_pixel(x, 3, Rgba([255, 192, 0, 255]));
            }
        }
        let (metrics, _) = compare_pixels(&left, &right, true);
        assert_eq!(metrics["surface_pattern_assessment"]["cause"], "continuous_horizontal_marker_extent");
        assert!(metrics["unmatched_nonwhite_pixels"].as_u64().unwrap() > 0);
        right.put_pixel(2, 2, Rgba([0, 0, 0, 255]));
        assert!(uniform_horizontal_surface(&left, &right).is_none());
        right.put_pixel(2, 2, Rgba([255; 4]));
        right.put_pixel(0, 0, Rgba([254, 255, 255, 255]));
        assert!(uniform_horizontal_surface(&left, &right).is_none());
        assert!(uniform_horizontal_surface(&left, &RgbaImage::new(4, 6)).is_none());
        assert!(uniform_horizontal_surface(&left, &RgbaImage::new(1, 5)).is_none());
    }

    #[test]
    fn blank_capture_extent_requires_equal_content_and_white_exterior() {
        let mut left = RgbaImage::from_pixel(4, 3, Rgba([255; 4]));
        left.put_pixel(1, 1, Rgba([0, 0, 0, 255]));
        let mut right = RgbaImage::from_pixel(6, 3, Rgba([255; 4]));
        right.put_pixel(1, 1, Rgba([0, 0, 0, 255]));
        let (metrics, _) = compare_pixels(&left, &right, false);
        assert_eq!(metrics["surface_pattern_assessment"]["cause"], "blank_capture_extent");
        right.put_pixel(5, 1, Rgba([0, 0, 0, 255]));
        assert!(compare_pixels(&left, &right, false).0.get("surface_pattern_assessment").is_none());
        right.put_pixel(5, 1, Rgba([255; 4]));
        right.put_pixel(1, 1, Rgba([1, 0, 0, 255]));
        assert!(compare_pixels(&left, &right, false).0.get("surface_pattern_assessment").is_none());
    }

    #[test]
    fn includes_alpha_and_preserves_exact_channel_deltas() {
        let left = RgbaImage::from_pixel(2, 2, Rgba([255; 4]));
        let mut right = left.clone();
        right.put_pixel(1, 1, Rgba([253, 255, 255, 254]));
        let (metrics, overlay) = compare_pixels(&left, &right, true);
        assert_eq!(metrics["changed_pixels"], 1);
        assert_eq!(metrics["max_channel_delta"], 2);
        assert_eq!(metrics["total_channel_delta"], 3);
        assert_eq!(metrics["unmatched_pixels"], 0);
        assert_eq!(overlay.unwrap().get_pixel(1, 1).0[3], 220);
    }

    #[test]
    fn exterior_white_area_is_not_counted_as_changed_overlap() {
        let left = RgbaImage::from_pixel(3, 2, Rgba([255; 4]));
        let right = RgbaImage::from_pixel(2, 2, Rgba([255; 4]));
        let (metrics, overlay) = compare_pixels(&left, &right, true);
        assert_eq!(metrics["changed_pixels"], 0);
        assert_eq!(metrics["unmatched_pixels"], 2);
        assert_eq!(metrics["unmatched_nonwhite_pixels"], 0);
        assert!(overlay.is_none());
    }

    #[test]
    fn alpha_only_changes_are_measured_without_allocating_summary_overlays() {
        let left = RgbaImage::from_pixel(1, 1, Rgba([12, 34, 56, 255]));
        let right = RgbaImage::from_pixel(1, 1, Rgba([12, 34, 56, 253]));
        let (metrics, overlay) = compare_pixels(&left, &right, false);
        assert_eq!(metrics["changed_pixels"], 1);
        assert_eq!(metrics["total_channel_delta"], 2);
        assert_eq!(metrics["hotspot_count"], 0);
        assert!(overlay.is_none());
    }

    #[test]
    fn exterior_content_has_separate_hotspots_and_no_invented_pixel_delta() {
        let mut left = RgbaImage::from_pixel(3, 2, Rgba([255; 4]));
        left.put_pixel(2, 1, Rgba([0, 0, 0, 255]));
        let right = RgbaImage::from_pixel(2, 2, Rgba([255; 4]));
        let (metrics, overlay) = compare_pixels(&left, &right, true);
        assert_eq!(metrics["changed_pixels"], 0);
        assert_eq!(metrics["unmatched_nonwhite_pixels"], 1);
        assert_eq!(metrics["hotspots"][0]["unpaired"], true);
        assert_eq!(metrics["hotspots"][0]["x"], 2);
        assert_eq!(metrics["total_channel_delta"], 0);
        assert!(overlay.is_none());
    }

    #[test]
    fn diagnostics_reject_evidence_from_another_workbook() {
        let root = std::env::temp_dir();
        assert!(evidence_path(&root, "one", "evidence/two/image.png").is_err());
        assert!(evidence_path(&root, "one", "evidence/one/../image.png").is_err());
        assert!(evidence_path(&root, "one", "file:///image.png").is_err());
        assert!(evidence_path(&root, "one", "evidence/two/chart.image").is_err());
    }

    /// bautaetigkeit-2050100217005.xlsx, 1.1-Graf2, retained native PNG export.
    #[test]
    fn chart_exports_decode_by_png_content_with_image_suffix() -> Result<()> {
        let root = std::env::temp_dir().join(format!("chart-pixels-{}", uuid::Uuid::new_v4()));
        let path = root.join("evidence/one/chart.image");
        std::fs::create_dir_all(path.parent().unwrap())?;
        let mut bytes = Vec::new();
        image::codecs::png::PngEncoder::new(&mut bytes).write_image(
            &[12, 34, 56, 255], 1, 1, image::ExtendedColorType::Rgba8,
        )?;
        std::fs::write(&path, bytes)?;
        let confined = evidence_path(&root, "one", "evidence/one/chart.image")?;
        assert_eq!(read_png(&confined)?.get_pixel(0, 0).0, [12, 34, 56, 255]);
        std::fs::write(&path, b"not a PNG")?;
        assert!(read_png(&confined).is_err());
        std::fs::remove_dir_all(root)?;
        Ok(())
    }

    /// bautaetigkeit-2050100217005.xlsx, 1.1-Graf2, one changed retained pixel.
    #[test]
    #[ignore = "Requires PIXEL_DIAG_STUDY, PIXEL_DIAG_REPORT and a new PIXEL_DIAG_CACHE path"]
    fn retained_bautaetigkeit_chart_has_one_changed_pixel() -> Result<()> {
        let study = PathBuf::from(std::env::var("PIXEL_DIAG_STUDY")?);
        let report: Value = serde_json::from_slice(&std::fs::read(
            std::env::var("PIXEL_DIAG_REPORT")?,
        )?)?;
        let cache = PathBuf::from(std::env::var("PIXEL_DIAG_CACHE")?);
        anyhow::ensure!(!cache.exists(), "Diagnostic integration cache must be new");
        let result = inspect_report(
            &study, "7f0cb9e6d16fcad38e68", "retained-chart", &cache, report, None,
        )?;
        assert_eq!(result["summary"]["changed_pixels"], 1);
        assert_eq!(result["summary"]["unmeasured_regions"], 0);
        assert_eq!(result["summary"]["max_channel_delta"], 28);
        Ok(())
    }

    #[test]
    fn legacy_absolute_images_remain_confined_to_the_same_workbook() -> Result<()> {
        let root = std::env::temp_dir().join(format!("pixel-paths-{}", uuid::Uuid::new_v4()));
        let own = root.join("evidence/one/image.png");
        let other = root.join("evidence/two/image.png");
        std::fs::create_dir_all(own.parent().unwrap())?;
        std::fs::create_dir_all(other.parent().unwrap())?;
        std::fs::write(&own, b"path fixture")?;
        std::fs::write(&other, b"path fixture")?;
        assert!(evidence_path(&root, "one", own.to_str().unwrap()).is_ok());
        assert!(evidence_path(&root, "one", other.to_str().unwrap()).is_err());
        assert!(evidence_path(&root.join("evidence/one"), "one", other.to_str().unwrap()).is_err());
        let canonical = std::fs::canonicalize(&own)?;
        assert!(evidence_path(&root, "one", canonical.to_str().unwrap()).is_ok());
        std::fs::remove_dir_all(root)?;
        Ok(())
    }
}

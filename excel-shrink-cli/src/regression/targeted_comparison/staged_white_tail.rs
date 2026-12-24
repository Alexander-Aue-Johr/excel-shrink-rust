//! Qualify a formula-free empty tail in the exact currently open native state.

use super::{LaneId, Snapshot, Workflow};
use crate::regression::{
    artifact_cache::{atomic_write, hash_file},
    targeted_comparison::flat_blank_tail,
};
use anyhow::{ensure, Context, Result};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

impl Workflow<'_, '_> {
    pub(super) fn qualify_native_white_tails(
        &mut self,
        lane: LaneId,
        path: &Path,
        snapshot: &mut Snapshot,
    ) -> Result<()> {
        let source_sha256 = hash_file(path)?;
        for (name, sheet) in &mut snapshot.sheets {
            let Some(bounds) = sheet.visual_bounds else {
                continue;
            };
            let foreground_bottom = sheet.cells.content_bounds().map_or(1, |area| area.bottom);
            if bounds.bottom <= foreground_bottom.saturating_add(128) {
                continue;
            }
            let profile =
                match flat_blank_tail::inspect_package(path, &sheet.source_part, foreground_bottom)
                {
                    Ok(profile) => profile,
                    Err(error) => {
                        self.comparison.report.native_blank_tail_bounds.push(json!({
                            "lane": lane.key(), "sheet": name, "workbook_sha256": source_sha256,
                            "stage": "package_and_empty_context_qualification", "qualified": false,
                            "reason": format!("{error:#}"),
                        }));
                        self.persist_native_white_tail_proofs()?;
                        continue;
                    }
                };
            ensure!(
                !profile.probes.is_empty(),
                "Missing background probe contexts"
            );
            ensure!(
                hash_file(path)? == source_sha256,
                "Background source changed before probes"
            );
            let index = self.comparison.report.native_blank_tail_bounds.len();
            self.comparison.report.native_blank_tail_bounds.push(json!({
                "lane": lane.key(), "sheet": name, "source_part": sheet.source_part,
                "workbook_sha256": source_sha256, "profile": profile,
                "bounds_before": bounds, "full_width_retained": true,
                "qualified": false, "stage": "native_background_probes",
                "images": {}, "probes": [],
            }));
            self.persist_native_white_tail_proofs()?;
            let mut all_white = true;
            for (probe_index, probe) in profile.probes.iter().enumerate() {
                let image_name = format!("white-tail-{index:04}-{probe_index:03}.png");
                let image_path = self.comparison.args.output.join(&image_name);
                let geometry = self
                    .comparison
                    .excel
                    .as_mut()
                    .context("Excel host missing")?
                    .capture_range(
                        lane,
                        name,
                        &probe.cell,
                        &image_path,
                        &self.comparison.telemetry,
                    )?;
                let geometry = serde_json::from_value::<super::Geometry>(geometry)?.validate()?;
                ensure!(
                    !geometry.empty(),
                    "Background probe has empty native geometry"
                );
                let pixels = inspect_pixels(&image_path)?;
                all_white &= pixels.opaque_white;
                let record = &mut self.comparison.report.native_blank_tail_bounds[index];
                record["images"][format!("probe-{probe_index:03}")] = json!(image_name);
                record["probes"]
                    .as_array_mut()
                    .context("Background probes are not an array")?
                    .push(json!({
                        "range": probe.cell, "geometry": geometry,
                        "encoded_sha256": pixels.encoded_sha256,
                        "rgba_sha256": pixels.rgba_sha256, "dimensions": pixels.dimensions,
                        "uniform_opaque_white": pixels.opaque_white,
                    }));
                self.persist_native_white_tail_proofs()?;
                if !all_white {
                    break;
                }
            }
            ensure!(
                hash_file(path)? == source_sha256,
                "Background source changed during probes"
            );
            let record = &mut self.comparison.report.native_blank_tail_bounds[index];
            record["qualified"] = json!(all_white);
            record["stage"] = json!("native_background_probes_closed");
            if all_white {
                let mut retained = bounds;
                retained.bottom = retained.bottom.min(profile.retained_last_row);
                record["bounds_after"] = json!(retained);
                // This is a private Snapshot clone. The archive cache, raw XML,
                // cell records, prefix geometry and horizontal extent remain intact.
                sheet.visual_bounds = Some(retained);
                sheet.native_white_blank_tail_excluded = true;
            } else {
                record["reason"] =
                    json!("At least one actual background context is not opaque white");
            }
            self.persist_native_white_tail_proofs()?;
        }
        Ok(())
    }

    fn persist_native_white_tail_proofs(&self) -> Result<()> {
        atomic_write(
            &self
                .comparison
                .args
                .output
                .join("native-blank-tail-bounds.json"),
            &serde_json::to_vec_pretty(&self.comparison.report.native_blank_tail_bounds)?,
        )
    }
}

struct Pixels {
    encoded_sha256: String,
    rgba_sha256: String,
    dimensions: [u32; 2],
    opaque_white: bool,
}

fn inspect_pixels(path: &Path) -> Result<Pixels> {
    ensure!(
        fs::metadata(path)?.len() <= 20 * 1024 * 1024,
        "Oversized single-cell probe"
    );
    let image = image::ImageReader::open(path)?
        .with_guessed_format()?
        .decode()?
        .into_rgba8();
    ensure!(
        image.width() > 0 && image.height() > 0,
        "Empty background probe image"
    );
    ensure!(
        u64::from(image.width()) * u64::from(image.height()) <= 4_000_000,
        "Oversized decoded single-cell probe"
    );
    Ok(Pixels {
        encoded_sha256: hash_file(path)?,
        rgba_sha256: format!("{:x}", Sha256::digest(image.as_raw())),
        dimensions: [image.width(), image.height()],
        opaque_white: is_opaque_white(&image),
    })
}

fn is_opaque_white(image: &image::RgbaImage) -> bool {
    !image.is_empty() && image.pixels().all(|pixel| pixel.0 == [255, 255, 255, 255])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_single_colored_or_transparent_pixel_keeps_the_tail_in_capture() {
        let white = image::RgbaImage::from_pixel(9, 7, image::Rgba([255, 255, 255, 255]));
        assert!(is_opaque_white(&white));
        for pixel in [
            [254, 255, 255, 255],
            [255, 255, 255, 254],
            [0, 0, 0, 255],
            [255, 255, 0, 255],
        ] {
            let mut changed = white.clone();
            changed.put_pixel(4, 3, image::Rgba(pixel));
            assert!(!is_opaque_white(&changed));
        }
        assert!(!is_opaque_white(&image::RgbaImage::new(0, 0)));
    }
}

//! Explain a clipped right edge only through new, independently retained native evidence.
use super::{
    capture_layout::{Geometry, MAX_EDGE, MAX_PIXELS},
    evidence::Evidence,
};
use anyhow::{ensure, Context, Result};
use image::RgbaImage;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Clone, Serialize)]
pub(super) struct Check {
    pub expanded_range: String,
    pub outcome: &'static str,
    pub left_png: PathBuf,
    pub right_png: PathBuf,
    pub left_geometry: serde_json::Value,
    pub right_geometry: serde_json::Value,
    pub proof: Proof,
}

#[derive(Clone, Debug, Serialize)]
pub(super) struct Proof {
    pub same_measured_origin: bool,
    pub expanded_common_contains_originals: bool,
    pub original_images_exact_prefixes: [bool; 2],
    pub expanded_common_pixels_equal: bool,
    pub exterior_nonblank_pixels: [u64; 2],
}

impl Proof {
    pub fn proven(&self) -> bool {
        self.same_measured_origin
            && self.expanded_common_contains_originals
            && self
                .original_images_exact_prefixes
                .iter()
                .all(|value| *value)
            && self.expanded_common_pixels_equal
            && self.exterior_nonblank_pixels == [0, 0]
    }
}

/// A follow-up is useful only for matching overlap with ink beyond the shorter right edge.
pub(super) fn eligible(left: &Evidence, right: &Evidence) -> Result<bool> {
    let a: Geometry = serde_json::from_value(left.geometry.clone())?;
    let b: Geometry = serde_json::from_value(right.geometry.clone())?;
    if a.width == b.width || a.height != b.height {
        return Ok(false);
    }
    if !super::evidence::matching_content_origin(&left.geometry, &right.geometry) {
        return Ok(false);
    }
    let (Some(a), Some(b)) = (&left.path, &right.path) else {
        return Ok(false);
    };
    let a = load(a)?;
    let b = load(b)?;
    Ok(a.height() == b.height()
        && a.width() != b.width()
        && common_equal(&a, &b)
        && exterior_ink(&a, a.width().min(b.width()), a.height())
            + exterior_ink(&b, a.width().min(b.width()), b.height())
            > 0)
}

pub(super) fn assess(old: [&Evidence; 2], expanded: [&Evidence; 2]) -> Result<Proof> {
    for evidence in old.into_iter().chain(expanded) {
        evidence.validate()?;
    }
    let old_images = [
        load(old[0].path.as_deref().context("Missing old left image")?)?,
        load(old[1].path.as_deref().context("Missing old right image")?)?,
    ];
    let new_images = [
        load(
            expanded[0]
                .path
                .as_deref()
                .context("Missing expanded left image")?,
        )?,
        load(
            expanded[1]
                .path
                .as_deref()
                .context("Missing expanded right image")?,
        )?,
    ];
    let geometries = old
        .into_iter()
        .chain(expanded)
        .map(|evidence| serde_json::from_value::<Geometry>(evidence.geometry.clone())?.validate())
        .collect::<Result<Vec<_>>>()?;
    Ok(assess_pixels(
        [&old_images[0], &old_images[1]],
        [&new_images[0], &new_images[1]],
        geometries.iter().all(|geometry| {
            geometry.left == geometries[0].left && geometry.top == geometries[0].top
        }),
    ))
}

fn load(path: &Path) -> Result<RgbaImage> {
    let (width, height) = image::image_dimensions(path)?;
    ensure!(
        width > 0
            && height > 0
            && width <= MAX_EDGE
            && height <= MAX_EDGE
            && u64::from(width) * u64::from(height) <= MAX_PIXELS,
        "Capture context image exceeds the bounded diagnostic budget"
    );
    Ok(image::open(path)?.into_rgba8())
}

fn assess_pixels(old: [&RgbaImage; 2], expanded: [&RgbaImage; 2], same_origin: bool) -> Proof {
    let width = expanded[0].width().min(expanded[1].width());
    let height = expanded[0].height().min(expanded[1].height());
    Proof {
        same_measured_origin: same_origin,
        expanded_common_contains_originals: old
            .iter()
            .all(|image| image.width() <= width && image.height() <= height),
        original_images_exact_prefixes: [
            prefix_equal(old[0], expanded[0]),
            prefix_equal(old[1], expanded[1]),
        ],
        expanded_common_pixels_equal: common_equal(expanded[0], expanded[1]),
        exterior_nonblank_pixels: [
            exterior_ink(expanded[0], width, height),
            exterior_ink(expanded[1], width, height),
        ],
    }
}

fn prefix_equal(old: &RgbaImage, expanded: &RgbaImage) -> bool {
    old.width() <= expanded.width()
        && old.height() <= expanded.height()
        && old
            .enumerate_pixels()
            .all(|(x, y, pixel)| pixel == expanded.get_pixel(x, y))
}

fn common_equal(left: &RgbaImage, right: &RgbaImage) -> bool {
    (0..left.height().min(right.height())).all(|y| {
        (0..left.width().min(right.width())).all(|x| left.get_pixel(x, y) == right.get_pixel(x, y))
    })
}

fn exterior_ink(image: &RgbaImage, width: u32, height: u32) -> u64 {
    image
        .enumerate_pixels()
        .filter(|(x, y, pixel)| {
            (*x >= width || *y >= height) && pixel[3] != 0 && pixel.0 != [255, 255, 255, 255]
        })
        .count() as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn images() -> [RgbaImage; 4] {
        let mut left = RgbaImage::from_pixel(12, 8, Rgba([255; 4]));
        let mut right = RgbaImage::from_pixel(11, 8, Rgba([255; 4]));
        left.put_pixel(8, 3, Rgba([0, 0, 0, 255]));
        right.put_pixel(8, 3, Rgba([0, 0, 0, 255]));
        [
            image::imageops::crop_imm(&left, 0, 0, 10, 8).to_image(),
            image::imageops::crop_imm(&right, 0, 0, 8, 8).to_image(),
            left,
            right,
        ]
    }

    #[test]
    fn larger_context_proves_the_old_clipped_glyph_is_present() {
        let [a, b, c, d] = images();
        assert!(assess_pixels([&a, &b], [&c, &d], true).proven());
    }

    #[test]
    fn missing_glyph_beyond_the_shorter_old_capture_is_not_explained() {
        let [a, b, c, mut d] = images();
        d.put_pixel(8, 3, Rgba([255; 4]));
        let proof = assess_pixels([&a, &b], [&c, &d], true);
        assert_eq!(proof.original_images_exact_prefixes, [true, true]);
        assert!(!proof.proven());
    }

    #[test]
    fn exterior_ink_including_faint_or_translucent_pixels_stays_unproved() {
        for pixel in [[0, 0, 0, 255], [254, 254, 254, 255], [255, 255, 255, 128]] {
            let [a, b, mut c, d] = images();
            c.put_pixel(11, 3, Rgba(pixel));
            assert!(!assess_pixels([&a, &b], [&c, &d], true).proven());
        }
    }

    #[test]
    fn origin_or_old_prefix_changes_are_not_explained() {
        let [a, b, mut c, mut d] = images();
        assert!(!assess_pixels([&a, &b], [&c, &d], false).proven());
        c.put_pixel(1, 1, Rgba([255, 0, 0, 255]));
        d.put_pixel(1, 1, Rgba([255, 0, 0, 255]));
        assert!(!assess_pixels([&a, &b], [&c, &d], true).proven());
    }
}

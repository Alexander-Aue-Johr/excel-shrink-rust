//! Validate immutable captures once and retain small fingerprints, never decoded bitmaps.
use anyhow::{Context, Result};
use image::GenericImageView;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::Cursor,
    path::{Path, PathBuf},
};

#[derive(Clone, Default, Serialize)]
pub(super) struct Statistics {
    pub comparisons: usize,
    pub files_read: usize,
    pub decoded_images: usize,
    pub encoded_images_reused: usize,
    pub encoded_bytes_read: u64,
}

#[derive(Clone, Copy, Eq, PartialEq)]
struct Pixels {
    dimensions: (u32, u32),
    rgba_sha256: [u8; 32],
    blank_edge_fingerprint: (u32, u32, [u8; 32]),
    uniform_vertical_profile: Option<[u8; 32]>,
    repeated_bottom_profile: Option<RepeatedBottomProfile>,
}

#[derive(Clone, Copy, Eq, PartialEq)]
struct RepeatedBottomProfile {
    prefix_rows: u32,
    prefix_sha256: [u8; 32],
    last_row_sha256: [u8; 32],
}

#[derive(Debug, Serialize)]
pub(super) struct RepeatedBottomExtent {
    pub image_width: u32,
    pub left_image_height: u32,
    pub right_image_height: u32,
    pub shared_prefix_rows: u32,
}

#[derive(Debug, Serialize)]
pub(super) struct UniformBackgroundExtent {
    pub image_width: u32,
    pub left_image_height: u32,
    pub right_image_height: u32,
}

#[derive(Default)]
pub(super) struct ImageComparisons {
    files: BTreeMap<PathBuf, Pixels>,
    encoded: BTreeMap<[u8; 32], Pixels>,
    statistics: Statistics,
}

impl ImageComparisons {
    /// Captures are immutable for this workflow. Missing or invalid new images remain errors.
    /// Different encodings are decoded; their normalized pixels, not PNG bytes, decide equality.
    pub fn differ(&mut self, left: &Path, right: &Path) -> Result<bool> {
        self.statistics.comparisons += 1;
        let left = self.fingerprint(left)?;
        let right = self.fingerprint(right)?;
        // Descriptive diagnostics must never participate in the pixel verdict.
        Ok((left.dimensions, left.rgba_sha256) != (right.dimensions, right.rgba_sha256))
    }

    /// Describe repeated horizontal pixels, without waiving image or geometry differences.
    pub fn uniform_background_extent(
        &mut self,
        left: &Path,
        right: &Path,
    ) -> Result<Option<UniformBackgroundExtent>> {
        let left = self.fingerprint(left)?;
        let right = self.fingerprint(right)?;
        let Some(profile) = left.uniform_vertical_profile else {
            return Ok(None);
        };
        if right.uniform_vertical_profile != Some(profile)
            || left.dimensions.0 != right.dimensions.0
        {
            return Ok(None);
        }
        Ok(Some(UniformBackgroundExtent {
            image_width: left.dimensions.0,
            left_image_height: left.dimensions.1,
            right_image_height: right.dimensions.1,
        }))
    }

    /// Describe identical content followed by repetitions of the same opaque row.
    /// This does not establish that the repeated pixels are semantically empty.
    pub fn repeated_bottom_extent(
        &mut self,
        left: &Path,
        right: &Path,
    ) -> Result<Option<RepeatedBottomExtent>> {
        let left = self.fingerprint(left)?;
        let right = self.fingerprint(right)?;
        let Some(profile) = left.repeated_bottom_profile else {
            return Ok(None);
        };
        if right.repeated_bottom_profile != Some(profile)
            || left.dimensions.0 != right.dimensions.0
            || left.dimensions.1 == right.dimensions.1
        {
            return Ok(None);
        }
        Ok(Some(RepeatedBottomExtent {
            image_width: left.dimensions.0,
            left_image_height: left.dimensions.1,
            right_image_height: right.dimensions.1,
            shared_prefix_rows: profile.prefix_rows,
        }))
    }

    /// Compare top-left aligned pixels with white padding at the right/bottom only.
    /// Callers must establish matching measured origins; this is not general cropping.
    pub fn differ_with_blank_edges(&mut self, left: &Path, right: &Path) -> Result<bool> {
        self.statistics.comparisons += 1;
        Ok(self.fingerprint(left)?.blank_edge_fingerprint
            != self.fingerprint(right)?.blank_edge_fingerprint)
    }

    pub fn statistics(&self) -> Statistics {
        self.statistics.clone()
    }

    /// Empty images have no visible feature whose absolute origin could move.
    pub fn both_blank(&mut self, left: &Path, right: &Path) -> Result<bool> {
        let left = self.fingerprint(left)?.blank_edge_fingerprint;
        let right = self.fingerprint(right)?.blank_edge_fingerprint;
        Ok(left.0 == 0 && left.1 == 0 && right.0 == 0 && right.1 == 0)
    }

    pub fn is_blank(&mut self, path: &Path) -> Result<bool> {
        let (width, height, _) = self.fingerprint(path)?.blank_edge_fingerprint;
        Ok(width == 0 && height == 0)
    }

    fn fingerprint(&mut self, path: &Path) -> Result<Pixels> {
        if let Some(pixels) = self.files.get(path) {
            return Ok(*pixels);
        }
        let bytes =
            fs::read(path).with_context(|| format!("Read captured image {}", path.display()))?;
        self.statistics.files_read += 1;
        self.statistics.encoded_bytes_read += bytes.len() as u64;
        let encoded_sha256: [u8; 32] = Sha256::digest(&bytes).into();
        let pixels = if let Some(pixels) = self.encoded.get(&encoded_sha256) {
            self.statistics.encoded_images_reused += 1;
            *pixels
        } else {
            let image = image::ImageReader::new(Cursor::new(bytes))
                .with_guessed_format()?
                .decode()
                .with_context(|| format!("Decode captured image {}", path.display()))?;
            let dimensions = image.dimensions();
            anyhow::ensure!(dimensions.0 > 0 && dimensions.1 > 0, "Empty captured image");
            let rgba = image.into_rgba8();
            let blank_edge_fingerprint = blank_edge_fingerprint(&rgba);
            let pixels = Pixels {
                dimensions,
                rgba_sha256: Sha256::digest(rgba.as_raw()).into(),
                blank_edge_fingerprint,
                uniform_vertical_profile: (blank_edge_fingerprint.0 > 0)
                    .then(|| uniform_vertical_profile(&rgba))
                    .flatten(),
                repeated_bottom_profile: repeated_bottom_profile(&rgba),
            };
            self.statistics.decoded_images += 1;
            self.encoded.insert(encoded_sha256, pixels);
            pixels
        };
        self.files.insert(path.to_path_buf(), pixels);
        Ok(pixels)
    }
}

/// Store constant-size evidence: hash the nonrepeated prefix and the final row.
/// No per-row hashes or decoded images survive fingerprinting. An opaque tail
/// avoids interpreting transparency as a background color.
fn repeated_bottom_profile(image: &image::RgbaImage) -> Option<RepeatedBottomProfile> {
    let stride = image.width() as usize * 4;
    if stride == 0 || image.height() == 0 {
        return None;
    }
    let bytes = image.as_raw();
    let last = &bytes[bytes.len() - stride..];
    if !last.chunks_exact(4).all(|pixel| pixel[3] == 255) {
        return None;
    }
    let repeated = bytes
        .chunks_exact(stride)
        .rev()
        .take_while(|row| *row == last)
        .count();
    let prefix_rows = image.height() - repeated as u32;
    Some(RepeatedBottomProfile {
        prefix_rows,
        prefix_sha256: Sha256::digest(&bytes[..prefix_rows as usize * stride]).into(),
        last_row_sha256: Sha256::digest(last).into(),
    })
}

/// A shared opaque white top scanline is retained explicitly. Every subsequent
/// scanline must repeat the same opaque profile exactly. Nonrepeating marks and
/// partial alpha reject the hint; repeated vertical strokes can still match.
/// This describes pixels, never semantic blankness or a harmless visual cause.
fn uniform_vertical_profile(image: &image::RgbaImage) -> Option<[u8; 32]> {
    if image.height() < 3 || image.width() == 0 {
        return None;
    }
    let mut rows = image.as_raw().chunks_exact(image.width() as usize * 4);
    let first = rows.next()?;
    if !first.chunks_exact(4).all(|pixel| pixel == [255; 4]) {
        return None;
    }
    let profile = rows.next()?;
    if !profile.chunks_exact(4).all(|pixel| pixel[3] == 255)
        || profile.chunks_exact(4).all(|pixel| pixel == [255; 4])
        || !rows.all(|row| row == profile)
    {
        return None;
    }
    Some(Sha256::digest(profile).into())
}

/// Keep the origin fixed. Only opaque white or fully transparent pixels are blank;
/// antialiasing, borders and overflow text remain evidence, including in the margin.
fn blank_edge_fingerprint(image: &image::RgbaImage) -> (u32, u32, [u8; 32]) {
    let mut width = 0;
    let mut height = 0;
    for (x, y, pixel) in image.enumerate_pixels() {
        if pixel[3] != 0 && pixel.0 != [255, 255, 255, 255] {
            width = width.max(x + 1);
            height = height.max(y + 1);
        }
    }
    let mut hash = Sha256::new();
    for row in image
        .as_raw()
        .chunks_exact(image.width() as usize * 4)
        .take(height as usize)
    {
        let row = &row[..width as usize * 4];
        if row.chunks_exact(4).any(|pixel| pixel[3] == 0) {
            let mut normalized = row.to_vec();
            for pixel in normalized.chunks_exact_mut(4) {
                if pixel[3] == 0 {
                    pixel.copy_from_slice(&[255; 4]);
                }
            }
            hash.update(normalized);
        } else {
            hash.update(row);
        }
    }
    (width, height, hash.finalize().into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{
        codecs::png::{CompressionType, FilterType, PngEncoder},
        ImageEncoder,
    };

    #[test]
    fn repeated_bottom_hint_keeps_verdict_and_rejects_changed_content_and_tail_marks() -> Result<()>
    {
        let directory = crate::regression::artifact_cache::unique_path(
            &std::env::temp_dir(),
            "repeated-bottom-profile",
        )?;
        fs::create_dir_all(&directory)?;
        let image = |height| {
            image::RgbaImage::from_fn(8, height, |x, y| {
                image::Rgba(if y == 2 && x == 3 {
                    [0, 0, 0, 255]
                } else if x == 0 {
                    [255; 4]
                } else {
                    [255, 255, 153, 255]
                })
            })
        };
        let left = directory.join("left.png");
        let right = directory.join("right.png");
        image(6).save(&left)?;
        image(9).save(&right)?;
        let mut comparisons = ImageComparisons::default();
        assert!(comparisons.differ(&left, &right)?);
        let before = comparisons.statistics();
        let hint = comparisons.repeated_bottom_extent(&left, &right)?.unwrap();
        assert_eq!(hint.shared_prefix_rows, 3);
        assert_eq!(
            (
                hint.image_width,
                hint.left_image_height,
                hint.right_image_height
            ),
            (8, 6, 9)
        );
        assert_eq!(
            comparisons.statistics().decoded_images,
            before.decoded_images
        );
        assert!(comparisons.differ(&left, &right)?);
        assert!(comparisons.repeated_bottom_extent(&left, &left)?.is_none());
        for (index, x, y, color) in [
            (0, 3, 1, [1, 0, 0, 255]),
            (1, 3, 7, [0, 0, 0, 255]),
            (2, 3, 8, [255, 255, 153, 128]),
        ] {
            let mut changed = image(9);
            changed.put_pixel(x, y, image::Rgba(color));
            let path = directory.join(format!("changed-{index}.png"));
            changed.save(&path)?;
            assert!(comparisons.repeated_bottom_extent(&left, &path)?.is_none());
            assert!(comparisons.differ(&left, &path)?);
        }
        fs::remove_dir_all(directory)?;
        Ok(())
    }

    #[test]
    fn reuses_encoded_images_and_still_compares_different_encodings_and_pixels() -> Result<()> {
        let directory =
            crate::regression::artifact_cache::unique_path(&std::env::temp_dir(), "image-cache")?;
        fs::create_dir_all(&directory)?;
        let image = image::RgbaImage::from_pixel(30, 20, image::Rgba([8, 30, 60, 255]));
        let a = directory.join("a.png");
        let b = directory.join("b.png");
        let c = directory.join("c.png");
        let d = directory.join("d.png");
        image.save(&a)?;
        fs::copy(&a, &b)?;
        PngEncoder::new_with_quality(
            fs::File::create(&c)?,
            CompressionType::Fast,
            FilterType::NoFilter,
        )
        .write_image(image.as_raw(), 30, 20, image::ExtendedColorType::Rgba8)?;
        assert_ne!(fs::read(&a)?, fs::read(&c)?);
        let mut changed = image.clone();
        changed.put_pixel(2, 3, image::Rgba([9, 30, 60, 255]));
        changed.save(&d)?;
        let mut comparisons = ImageComparisons::default();
        assert!(!comparisons.differ(&a, &b)?);
        assert!(!comparisons.differ(&a, &c)?);
        assert!(comparisons.differ(&a, &d)?);
        assert!(comparisons.differ(&d, &a)?);
        assert_eq!(comparisons.statistics.files_read, 4);
        assert_eq!(comparisons.statistics.decoded_images, 3);
        assert_eq!(comparisons.statistics.encoded_images_reused, 1);
        let invalid = directory.join("invalid.png");
        fs::write(&invalid, b"not an image")?;
        assert!(comparisons.differ(&invalid, &invalid).is_err());
        assert!(comparisons
            .differ(&a, &directory.join("missing.png"))
            .is_err());
        fs::remove_dir_all(directory)?;
        Ok(())
    }
}

#[cfg(test)]
mod background_profile_tests {
    use super::*;

    fn striped_background(height: u32) -> image::RgbaImage {
        image::RgbaImage::from_fn(8, height, |x, y| {
            if y == 0 || x == 0 {
                image::Rgba([255; 4])
            } else {
                image::Rgba([89, 89, 89, 255])
            }
        })
    }

    #[test]
    fn repeated_profiles_reject_text_rules_alpha_and_unshared_top_edges() {
        let image = striped_background(9);
        assert!(uniform_vertical_profile(&image).is_some());
        assert_eq!(
            uniform_vertical_profile(&image),
            uniform_vertical_profile(&striped_background(6))
        );
        for (x, y, color) in [
            (3, 4, [0, 0, 0, 255]),
            (3, 0, [89, 89, 89, 255]),
            (3, 4, [89, 89, 89, 128]),
        ] {
            let mut changed = image.clone();
            changed.put_pixel(x, y, image::Rgba(color));
            assert!(uniform_vertical_profile(&changed).is_none());
        }
        let mut rule = image.clone();
        for x in 0..rule.width() {
            rule.put_pixel(x, 4, image::Rgba([0, 0, 0, 255]));
        }
        assert!(uniform_vertical_profile(&rule).is_none());
        assert!(uniform_vertical_profile(&striped_background(2)).is_none());
        assert!(uniform_vertical_profile(&image::RgbaImage::from_pixel(
            8,
            9,
            image::Rgba([255; 4])
        ))
        .is_none());
    }

    #[test]
    fn cached_profile_hint_preserves_pixel_verdicts_and_rejects_changed_colors() -> Result<()> {
        let directory = crate::regression::artifact_cache::unique_path(
            &std::env::temp_dir(),
            "background-profile",
        )?;
        fs::create_dir_all(&directory)?;
        let left = directory.join("left.png");
        let right = directory.join("right.png");
        let changed = directory.join("changed.png");
        striped_background(6).save(&left)?;
        striped_background(9).save(&right)?;
        let mut changed_image = striped_background(9);
        for y in 1..changed_image.height() {
            for x in 1..changed_image.width() {
                changed_image.put_pixel(x, y, image::Rgba([90, 89, 89, 255]));
            }
        }
        changed_image.save(&changed)?;
        let mut comparisons = ImageComparisons::default();
        assert!(comparisons.differ(&left, &right)?);
        let before = comparisons.statistics();
        let hint = comparisons
            .uniform_background_extent(&left, &right)?
            .unwrap();
        assert_eq!(
            (
                hint.image_width,
                hint.left_image_height,
                hint.right_image_height
            ),
            (8, 6, 9)
        );
        assert_eq!(comparisons.statistics().files_read, before.files_read);
        assert_eq!(
            comparisons.statistics().decoded_images,
            before.decoded_images
        );
        assert!(comparisons.differ(&left, &right)?);
        assert!(comparisons
            .uniform_background_extent(&left, &changed)?
            .is_none());
        assert!(comparisons.differ(&left, &changed)?);
        fs::remove_dir_all(directory)?;
        Ok(())
    }
}

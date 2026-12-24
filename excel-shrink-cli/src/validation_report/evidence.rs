//! Copy only report-addressed evidence and publish its integrity manifest last.

use super::{difference_count, read_json_file, PackagedComparison, FORMAT_VERSION};
use anyhow::{bail, ensure, Context, Result};
use image::ImageEncoder;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Component, Path, PathBuf},
};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(super) struct FileIdentity {
    sha256: String,
    bytes: u64,
}

#[derive(Debug, Deserialize, Serialize)]
pub(super) struct Manifest {
    version: u32,
    report: FileIdentity,
    pub images: BTreeMap<String, FileIdentity>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    artifacts: BTreeMap<String, FileIdentity>,
}

pub(super) struct ImageStore {
    source: PathBuf,
    destination: PathBuf,
    images: BTreeMap<String, FileIdentity>,
    equal_png_results: BTreeMap<String, String>,
    artifacts: BTreeMap<String, FileIdentity>,
}

const IMAGE_PREPARATION_WORKERS: usize = 2;

/// Preparation is parallel; only the calling thread publishes files and aliases.
/// Two images bound concurrent decoders without changing encoding or verdicts.
enum PreparedImage {
    Cached(String),
    Encoded {
        original_sha256: String,
        bytes: Vec<u8>,
        extension: &'static str,
    },
    Original {
        source: PathBuf,
        identity: FileIdentity,
        extension: &'static str,
    },
}

/// An image shared with a differing or unverified finding keeps its original encoding.
fn classify_image_references(
    value: &Value,
    equal: &mut BTreeSet<String>,
    protected: &mut BTreeSet<String>,
) {
    match value {
        Value::Object(fields) => {
            let verified_equal = fields.get("pixels_compared") == Some(&Value::Bool(true))
                && [
                    "pixels_differ",
                    "geometry_differs",
                    "presence_differs",
                    "rendering_differs",
                ]
                .iter()
                .all(|key| fields.get(*key) != Some(&Value::Bool(true)));
            for key in ["left_png", "right_png", "left_image", "right_image"] {
                if let Some(path) = fields.get(key).and_then(Value::as_str) {
                    if verified_equal {
                        equal.insert(path.into());
                    } else {
                        protected.insert(path.into());
                    }
                }
            }
            for child in fields.values() {
                classify_image_references(child, equal, protected);
            }
        }
        Value::Array(values) => {
            for child in values {
                classify_image_references(child, equal, protected);
            }
        }
        _ => {}
    }
}

impl ImageStore {
    pub fn create(source: &Path, destination: &Path) -> Result<Self> {
        let source = source
            .canonicalize()
            .context("Resolve comparison evidence directory")?;
        ensure!(source.is_dir(), "Comparison evidence must be a directory");
        let destination = create_destination(&source, destination)?;
        fs::create_dir(destination.join("evidence"))?;
        Ok(Self {
            source,
            destination,
            images: BTreeMap::new(),
            equal_png_results: BTreeMap::new(),
            artifacts: BTreeMap::new(),
        })
    }

    /// Keep both sides, charts, legacy projections, and existing retention
    /// references. Paths that describe workbooks or cache provenance stay data.
    pub fn retain_report_images(&mut self, report: &mut Value) -> Result<()> {
        let mut references = BTreeSet::new();
        collect_image_references(report, &mut references)?;
        let mut equal = BTreeSet::new();
        let mut protected = BTreeSet::new();
        classify_image_references(report, &mut equal, &mut protected);
        let references: Vec<_> = references.into_iter().collect();
        let pool = rayon::ThreadPoolBuilder::new().num_threads(IMAGE_PREPARATION_WORKERS).build()?;
        let mut aliases = BTreeMap::new();
        for batch in references.chunks(IMAGE_PREPARATION_WORKERS) {
            let prepared = pool.install(|| {
                batch
                    .par_iter()
                    .map(|original| {
                        let source = self.source_image(original)?;
                        let compress = report["preserve_image_encoding"] != true
                            && equal.contains(original)
                            && !protected.contains(original);
                        self.prepare_image(&source, compress)
                    })
                    .collect::<Result<Vec<_>>>()
            })?;
            // Publish in reference order. Workers never write shared files, maps
            // or the manifest, even when two inputs encode to identical bytes.
            for (original, image) in batch.iter().zip(prepared) {
                aliases.insert(original.clone(), self.retain_prepared_image(image)?);
            }
        }
        let telemetry_path = self.source.join("telemetry.json");
        if telemetry_path.is_file() {
            let telemetry = read_json_file(&telemetry_path)?;
            let mut receipts = Vec::new();
            for lane in telemetry["lanes"].as_array().into_iter().flatten() {
                for capture in lane["recent_captures"].as_array().into_iter().flatten() {
                    if let Some(retained) =
                        capture["image"].as_str().and_then(|path| aliases.get(path))
                    {
                        let mut receipt = capture.clone();
                        receipt["image"] = Value::String(retained.clone());
                        receipts.push(receipt);
                    }
                }
            }
            report["capture_receipts"] = Value::Array(receipts);
        }
        replace_references(report, &aliases);
        report["equal_image_encoding"] = if report["preserve_image_encoding"] == true {
            serde_json::json!({
                "format":"source encoding", "compression":"unchanged",
                "pixel_preservation":"original encoded bytes retained",
                "scope":"explicit preservation requested by source report"
            })
        } else {
            serde_json::json!({
                "format": "verified smaller lossless WebP or PNG fallback",
                "compression": "lossless",
                "filter": "adaptive for PNG",
                "webp": {"method":4,"effort":75,"exact":true},
                "pixel_preservation":"decoded RGBA equality checked before accepting a smaller encoding",
                "scope":"verified equal images only; shared differing or unverified references preserve original bytes"
            })
        };
        Ok(())
    }

    /// Keep the complete compressed XML audit before disposable workbooks are removed.
    pub fn retain_change_evidence(&mut self, report: &mut Value) -> Result<()> {
        for transition in report
            .get_mut("transitions")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            let Some(recorded) = transition["changes_file"].as_str() else {
                continue;
            };
            let source = self.source_image(recorded)?;
            ensure!(
                source
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.ends_with(".jsonl.gz")),
                "XML-change evidence must be a gzip JSON-lines file"
            );
            // Validate the complete gzip stream with bounded memory.
            std::io::copy(
                &mut flate2::read::GzDecoder::new(File::open(&source)?),
                &mut std::io::sink(),
            )?;
            let identity = file_identity(&source)?;
            let relative = format!("xml-changes/{}.jsonl.gz", identity.sha256);
            if !self.artifacts.contains_key(&relative) {
                fs::create_dir_all(self.destination.join("xml-changes"))?;
                copy_verified_file(&source, &self.destination.join(&relative), &identity)?;
                self.artifacts.insert(relative.clone(), identity);
            }
            transition["changes_file"] = Value::String(relative);
        }
        Ok(())
    }

    fn copy_artifacts(&mut self, artifacts: &BTreeMap<String, FileIdentity>) -> Result<()> {
        for (relative, identity) in artifacts {
            let target = self.destination.join(relative_path(relative)?);
            fs::create_dir_all(target.parent().context("Artifact has no parent")?)?;
            copy_verified_file(&confined_file(&self.source, relative)?, &target, identity)?;
            self.artifacts.insert(relative.clone(), identity.clone());
        }
        Ok(())
    }

    fn source_image(&self, recorded: &str) -> Result<PathBuf> {
        let recorded = Path::new(recorded);
        // Raw targeted runs may have recorded paths relative to the invoking
        // working directory. Portable reports always use report-relative paths.
        let candidates = if recorded.is_absolute() {
            vec![recorded.to_owned()]
        } else {
            vec![self.source.join(recorded), recorded.to_owned()]
        };
        for candidate in candidates {
            if let Ok(path) = candidate.canonicalize() {
                ensure!(
                    path.starts_with(&self.source),
                    "Image escapes its comparison directory: {}",
                    candidate.display()
                );
                ensure!(
                    path.is_file(),
                    "Image reference is not a regular file: {}",
                    candidate.display()
                );
                return Ok(path);
            }
        }
        bail!(
            "Referenced comparison image is missing: {}",
            recorded.display()
        )
    }

    #[cfg(test)]
    fn retain_image(&mut self, source: &Path, compress: bool) -> Result<String> {
        let image = self.prepare_image(source, compress)?;
        self.retain_prepared_image(image)
    }

    fn prepare_image(&self, source: &Path, compress: bool) -> Result<PreparedImage> {
        let reader = image::ImageReader::open(source)?.with_guessed_format()?;
        let extension = match reader.format() {
            Some(image::ImageFormat::Png) => "png",
            Some(image::ImageFormat::Jpeg) => "jpg",
            Some(image::ImageFormat::WebP) => "webp",
            _ => bail!(
                "Expected retained PNG, JPEG or WebP evidence: {}",
                source.display()
            ),
        };
        if compress && extension == "png" {
            let original = fs::read(source)?;
            let identity = bytes_identity(&original);
            if let Some(relative) = self.equal_png_results.get(&identity.sha256) {
                return Ok(PreparedImage::Cached(relative.clone()));
            }
            let (bytes, extension) = encode_equal_png(original)?;
            return Ok(PreparedImage::Encoded {
                original_sha256: identity.sha256,
                bytes,
                extension,
            });
        }
        Ok(PreparedImage::Original {
            source: source.to_owned(),
            identity: file_identity(source)?,
            extension,
        })
    }

    fn retain_prepared_image(&mut self, image: PreparedImage) -> Result<String> {
        match image {
            PreparedImage::Cached(relative) => Ok(relative),
            PreparedImage::Encoded {
                original_sha256,
                bytes,
                extension,
            } => {
                if let Some(relative) = self.equal_png_results.get(&original_sha256) {
                    return Ok(relative.clone());
                }
                let identity = bytes_identity(&bytes);
                let relative = format!("evidence/{}.{}", identity.sha256, extension);
                if !self.images.contains_key(&relative) {
                    write_new(&self.destination.join(&relative), &bytes)?;
                    self.images.insert(relative.clone(), identity);
                }
                self.equal_png_results.insert(original_sha256, relative.clone());
                Ok(relative)
            }
            PreparedImage::Original {
                source,
                identity,
                extension,
            } => {
                let relative = format!("evidence/{}.{}", identity.sha256, extension);
                if !self.images.contains_key(&relative) {
                    copy_verified_file(&source, &self.destination.join(&relative), &identity)?;
                    self.images.insert(relative.clone(), identity);
                }
                Ok(relative)
            }
        }
    }

    pub fn retain_overlay(&mut self, overlay: &image::RgbaImage) -> Result<String> {
        let mut bytes = Vec::new();
        image::codecs::png::PngEncoder::new(&mut bytes).write_image(
            overlay.as_raw(),
            overlay.width(),
            overlay.height(),
            image::ExtendedColorType::Rgba8,
        )?;
        let identity = bytes_identity(&bytes);
        let relative = format!("evidence/{}.png", identity.sha256);
        if !self.images.contains_key(&relative) {
            write_new(&self.destination.join(&relative), &bytes)?;
            self.images.insert(relative.clone(), identity);
        }
        Ok(relative)
    }

    pub fn path(&self, relative: &str) -> Result<PathBuf> {
        ensure!(
            self.images.contains_key(relative),
            "Image was not retained by this package"
        );
        Ok(self.destination.join(relative))
    }

    /// The manifest is the completion marker. No caller may regard a directory
    /// left behind without it as a successfully retained comparison.
    pub fn publish(self, report: &Value) -> Result<PackagedComparison> {
        let bytes = serde_json::to_vec(report)?;
        let manifest = Manifest {
            version: FORMAT_VERSION,
            report: bytes_identity(&bytes),
            images: self.images,
            artifacts: self.artifacts,
        };
        write_new(&self.destination.join("report.json"), &bytes)?;
        write_new(
            &self.destination.join("bundle.json"),
            &serde_json::to_vec_pretty(&manifest)?,
        )?;
        Ok(PackagedComparison {
            report_path: self.destination.join("report.json"),
            image_count: manifest.images.len(),
            different_regions: difference_count(report),
        })
    }
}

/// Select a smaller presentation encoding only after exact decoded-pixel verification.
fn encode_equal_png(original: Vec<u8>) -> Result<(Vec<u8>, &'static str)> {
    let pixels = image::load_from_memory(&original)?.into_rgba8();
    // WebP dimensions are limited by its container. Larger captures retain PNG.
    if pixels.width() <= 16_383 && pixels.height() <= 16_383 {
        let mut config = webp::WebPConfig::new()
            .map_err(|_| anyhow::anyhow!("Initialize lossless WebP encoder"))?;
        config.lossless = 1;
        config.quality = 75.0;
        config.method = 4;
        config.exact = 1;
        config.near_lossless = 100;
        let webp = webp::Encoder::from_rgba(pixels.as_raw(), pixels.width(), pixels.height())
            .encode_advanced(&config)
            .map_err(|error| anyhow::anyhow!("Lossless WebP encoding failed: {error:?}"))?
            .to_vec();
        if webp.len() < original.len() && image::load_from_memory(&webp)?.into_rgba8() == pixels {
            return Ok((webp, "webp"));
        }
    }
    // Use PNG optimization when WebP cannot provide a smaller exact encoding.
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new_with_quality(
        &mut png,
        image::codecs::png::CompressionType::Best,
        image::codecs::png::FilterType::Adaptive,
    )
    .write_image(
        pixels.as_raw(),
        pixels.width(),
        pixels.height(),
        image::ExtendedColorType::Rgba8,
    )?;
    if png.len() < original.len() {
        ensure!(
            image::load_from_memory(&png)?.into_rgba8() == pixels,
            "Lossless PNG recompression changed capture pixels"
        );
        return Ok((png, "png"));
    }
    Ok((original, "png"))
}

pub(super) fn verify_package(directory: &Path) -> Result<Manifest> {
    let root = directory
        .canonicalize()
        .context("Resolve retained comparison")?;
    let manifest = read_verified_package_manifest(&root)?;
    for (relative, identity) in &manifest.images {
        verify_file(&confined_file(&root, relative)?, identity)?;
    }
    for (relative, identity) in &manifest.artifacts {
        verify_file(&confined_file(&root, relative)?, identity)?;
    }
    Ok(manifest)
}

/// Repackage verified evidence with explicit lineage for its previous encoding.
pub(super) fn reencode_verified_package(
    source: &Path,
    destination: &Path,
) -> Result<PackagedComparison> {
    let previous = verify_package(source)?;
    let source = source.canonicalize()?;
    let mut report = read_json_file(&source.join("report.json"))?;
    let differences = super::difference_count(&report);
    let mut store = ImageStore::create(&source, destination)?;
    store.retain_report_images(&mut report)?;
    store.copy_artifacts(&previous.artifacts)?;
    let images: Vec<_> = previous
        .images
        .iter()
        .map(|(relative, identity)| -> Result<Value> {
            let retained = store
                .equal_png_results
                .get(&identity.sha256)
                .unwrap_or(relative);
            let retained_identity = store
                .images
                .get(retained)
                .context("Reencoded image has no retained identity")?;
            Ok(serde_json::json!({
                "source":relative,
                "source_identity":identity,
                "retained":retained,
                "retained_identity":retained_identity,
            }))
        })
        .collect::<Result<_>>()?;
    if images
        .iter()
        .any(|image| image["source_identity"] != image["retained_identity"])
    {
        report["evidence_reencoding"] = serde_json::json!({
            "source_report":previous.report,
            "source_bundle":file_identity(&source.join("bundle.json"))?,
            "previous_reencoding":report["evidence_reencoding"],
            "preservation":"Exact decoded RGBA equality for changed encodings; original bytes for other references.",
            "images":images,
        });
    }
    ensure!(
        super::difference_count(&report) == differences,
        "Evidence reencoding changed the comparison verdict"
    );
    store.publish(&report)
}

pub(super) fn read_verified_package_manifest(root: &Path) -> Result<Manifest> {
    let manifest_path = confined_file(root, "bundle.json")?;
    let manifest: Manifest = serde_json::from_value(read_json_file(&manifest_path)?)?;
    ensure!(
        manifest.version == FORMAT_VERSION,
        "Unsupported portable comparison version"
    );
    let report_path = confined_file(root, "report.json")?;
    verify_file(&report_path, &manifest.report)?;
    let report = read_json_file(&report_path)?;
    ensure!(
        report["portable_report"]["version"] == FORMAT_VERSION,
        "Missing portable report metadata"
    );
    let mut references = BTreeSet::new();
    collect_image_references(&report, &mut references)?;
    ensure!(
        references
            .iter()
            .all(|name| manifest.images.contains_key(name)),
        "Report references an image not listed in its integrity manifest"
    );
    for relative in manifest.images.keys() {
        ensure!(
            is_package_image_path(relative),
            "Unexpected file in evidence manifest: {relative}"
        );
    }
    for relative in manifest.artifacts.keys() {
        ensure!(
            relative.starts_with("xml-changes/") && relative.ends_with(".jsonl.gz"),
            "Unexpected file in XML-change evidence manifest: {relative}"
        );
        relative_path(relative)?;
    }
    if !manifest.artifacts.is_empty() {
        for transition in report["transitions"].as_array().into_iter().flatten() {
            if let Some(relative) = transition["changes_file"].as_str() {
                ensure!(
                    manifest.artifacts.contains_key(relative),
                    "Report references XML-change evidence outside its integrity manifest"
                );
            }
        }
    }
    Ok(manifest)
}

pub(super) fn copy_verified_package(
    source: &Path,
    destination: &Path,
) -> Result<PackagedComparison> {
    let manifest = verify_package(source)?;
    let source = source.canonicalize()?;
    let destination = create_destination(&source, destination)?;
    fs::create_dir(destination.join("evidence"))?;
    for (relative, identity) in &manifest.images {
        copy_verified_file(
            &confined_file(&source, relative)?,
            &destination.join(relative),
            identity,
        )?;
    }
    for (relative, identity) in &manifest.artifacts {
        let target = destination.join(relative_path(relative)?);
        fs::create_dir_all(target.parent().context("Artifact has no parent")?)?;
        copy_verified_file(&confined_file(&source, relative)?, &target, identity)?;
    }
    copy_verified_file(
        &source.join("report.json"),
        &destination.join("report.json"),
        &manifest.report,
    )?;
    write_new(
        &destination.join("bundle.json"),
        &serde_json::to_vec_pretty(&manifest)?,
    )?;
    let report = read_json_file(&destination.join("report.json"))?;
    Ok(PackagedComparison {
        report_path: destination.join("report.json"),
        image_count: manifest.images.len(),
        different_regions: difference_count(&report),
    })
}

/// Preserve the selected-part fingerprint alongside an exported baseline. This
/// is separate from the immutable image bundle because it belongs to the run's
/// explicit reuse policy, not to the earlier scientific observation.
pub(super) fn copy_identity(
    source: &Path,
    destination: &Path,
    relative: &str,
    expected_sha256: Option<&str>,
) -> Result<()> {
    ensure!(
        relative.starts_with("identities/") && relative.ends_with(".json"),
        "Unexpected identity metadata path: {relative}"
    );
    let path = confined_file(source, relative)?;
    ensure!(
        read_json_file(&path)?.is_object(),
        "Identity metadata must be an object"
    );
    let identity = file_identity(&path)?;
    if let Some(expected) = expected_sha256 {
        ensure!(
            identity.sha256 == expected,
            "Selected-part identity changed after publication: {relative}"
        );
    }
    let target = destination.join(relative_path(relative)?);
    fs::create_dir_all(target.parent().context("Identity metadata has no parent")?)?;
    copy_verified_file(&path, &target, &identity)
}

fn collect_image_references(value: &Value, references: &mut BTreeSet<String>) -> Result<()> {
    match value {
        Value::Object(fields) => {
            for (key, child) in fields {
                if key.ends_with("_png")
                    || matches!(key.as_str(), "left_image" | "right_image" | "overlay_url")
                {
                    add_reference(child, references)?;
                } else if key == "images" && child.is_object() {
                    for image in child.as_object().unwrap().values() {
                        add_reference(image, references)?;
                    }
                } else if key == "file" && child.as_str().is_some_and(is_image_path) {
                    add_reference(child, references)?;
                } else {
                    collect_image_references(child, references)?;
                }
            }
        }
        Value::Array(children) => {
            for child in children {
                collect_image_references(child, references)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn add_reference(value: &Value, references: &mut BTreeSet<String>) -> Result<()> {
    if value.is_null() {
        return Ok(());
    }
    let path = value
        .as_str()
        .filter(|path| !path.is_empty())
        .context("Invalid retained image reference")?;
    references.insert(path.to_owned());
    Ok(())
}

fn is_image_path(value: &str) -> bool {
    let value = value.to_ascii_lowercase();
    [".png", ".jpg", ".jpeg", ".webp", ".image"]
        .iter()
        .any(|extension| value.ends_with(extension))
}

fn is_package_image_path(value: &str) -> bool {
    let Some(file) = value.strip_prefix("evidence/") else {
        return false;
    };
    let Some((hash, extension)) = file.rsplit_once('.') else {
        return false;
    };
    matches!(extension, "png" | "jpg" | "webp")
        && hash.len() == 64
        && hash
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn replace_references(value: &mut Value, aliases: &BTreeMap<String, String>) {
    match value {
        Value::String(path) => {
            if let Some(retained) = aliases.get(path) {
                *path = retained.clone();
            }
        }
        Value::Object(fields) => {
            for child in fields.values_mut() {
                replace_references(child, aliases);
            }
        }
        Value::Array(children) => {
            for child in children {
                replace_references(child, aliases);
            }
        }
        _ => {}
    }
}

/// Report manifests use URL-like relative paths on every platform. Reject
/// traversal and Windows path syntax before applying filesystem confinement.
pub(super) fn relative_path(value: &str) -> Result<&Path> {
    ensure!(
        !value.is_empty()
            && !value.contains(['\\', ':'])
            && !value.chars().any(char::is_control)
            && value
                .split('/')
                .all(|part| !part.is_empty() && part != "." && part != ".."),
        "Invalid report-relative path: {value:?}"
    );
    let path = Path::new(value);
    ensure!(
        path.components()
            .all(|part| matches!(part, Component::Normal(_))),
        "Report path must be relative: {value:?}"
    );
    Ok(path)
}

/// Resolve beneath an already canonical root, rejecting links at every level.
pub(super) fn confined_file(root: &Path, relative: &str) -> Result<PathBuf> {
    let relative = relative_path(relative)?;
    let mut path = root.to_owned();
    for part in relative.components() {
        path.push(part.as_os_str());
        let metadata = fs::symlink_metadata(&path)?;
        ensure!(
            !metadata.file_type().is_symlink(),
            "Report paths must not traverse links"
        );
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            ensure!(
                metadata.file_attributes() & 0x400 == 0,
                "Report paths must not traverse reparse points"
            );
        }
    }
    let path = path.canonicalize()?;
    ensure!(
        path.starts_with(root) && path.is_file(),
        "Report file escapes its root or is not a file"
    );
    Ok(path)
}

pub(super) fn create_destination(source: &Path, destination: &Path) -> Result<PathBuf> {
    ensure!(
        !destination.try_exists()?,
        "Report destination already exists: {}",
        destination.display()
    );
    let absolute = std::path::absolute(destination)?;
    let parent = absolute
        .parent()
        .context("Report destination has no parent")?;
    // Resolve the nearest existing ancestor before creating anything. A rejected
    // nested export must not create directories inside its read-only source.
    let mut ancestor = parent;
    let mut missing = Vec::new();
    while !ancestor.try_exists()? {
        missing.push(ancestor.file_name().context("Invalid report parent")?);
        ancestor = ancestor
            .parent()
            .context("Report destination has no existing ancestor")?;
    }
    let mut parent = ancestor.canonicalize()?;
    for name in missing.into_iter().rev() {
        parent.push(name);
    }
    let destination = parent.join(absolute.file_name().context("Invalid report destination")?);
    ensure!(
        !destination.starts_with(source),
        "Retained reports must be outside the disposable source directory"
    );
    fs::create_dir_all(&parent)?;
    fs::create_dir(&destination)?;
    Ok(destination)
}

fn bytes_identity(bytes: &[u8]) -> FileIdentity {
    FileIdentity {
        sha256: format!("{:x}", Sha256::digest(bytes)),
        bytes: bytes.len() as u64,
    }
}

fn file_identity(path: &Path) -> Result<FileIdentity> {
    let mut source = File::open(path)?;
    let mut digest = Sha256::new();
    let mut bytes = 0;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let count = source.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
        bytes += count as u64;
    }
    Ok(FileIdentity {
        sha256: format!("{:x}", digest.finalize()),
        bytes,
    })
}

pub(super) fn verify_file(path: &Path, expected: &FileIdentity) -> Result<()> {
    ensure!(
        expected.sha256.len() == 64 && expected.sha256.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "Invalid retained file digest"
    );
    let actual = file_identity(path)?;
    ensure!(
        actual.sha256 == expected.sha256 && actual.bytes == expected.bytes,
        "Retained evidence failed its integrity check: {}",
        path.display()
    );
    Ok(())
}

fn copy_verified_file(source: &Path, destination: &Path, identity: &FileIdentity) -> Result<()> {
    let mut input = File::open(source)?;
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)?;
    std::io::copy(&mut input, &mut output)?;
    output.sync_all()?;
    verify_file(destination, identity)
}

pub(super) fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut output = OpenOptions::new().write(true).create_new(true).open(path)?;
    output.write_all(bytes)?;
    output.sync_all()?;
    Ok(())
}

#[cfg(test)]
mod compression_tests {
    use super::*;

    #[test]
    fn expanded_context_evidence_survives_retention_without_clearing_raw_difference() -> Result<()> {
        let root = std::env::temp_dir().join(format!("context-retention-{}", uuid::Uuid::new_v4()));
        let raw = root.join("raw");
        fs::create_dir_all(&raw)?;
        for (index, name) in ["old-left", "old-right", "new-left", "new-right"].iter().enumerate() {
            image::RgbaImage::from_pixel(8, 8, image::Rgba([index as u8, 0, 0, 255]))
                .save(raw.join(format!("{name}.png")))?;
        }
        let mut report = serde_json::json!({
            "portable_report":{"version":FORMAT_VERSION},
            "comparisons":[{"left":"OR","right":"SDR","findings":[{
                "sheet":"Data","cell":"A1:B2","pixels_compared":true,
                "pixels_differ":true,"geometry_differs":true,
                "left_png":"old-left.png","right_png":"old-right.png",
                "capture_context_checks":[{"outcome":"capture_window_difference_proven",
                    "left_png":"new-left.png","right_png":"new-right.png"}]
            }]}]
        });
        let mut store = ImageStore::create(&raw, &root.join("retained"))?;
        store.retain_report_images(&mut report)?;
        let finding = &report["comparisons"][0]["findings"][0];
        assert_eq!(finding["pixels_differ"], true);
        assert_eq!(finding["geometry_differs"], true);
        assert_eq!(super::super::difference_count(&report), 1);
        for (name, value) in [
            ("old-left", &finding["left_png"]), ("old-right", &finding["right_png"]),
            ("new-left", &finding["capture_context_checks"][0]["left_png"]),
            ("new-right", &finding["capture_context_checks"][0]["right_png"]),
        ] {
            let retained = store.path(value.as_str().context("Missing retained context path")?)?;
            assert_eq!(fs::read(retained)?, fs::read(raw.join(format!("{name}.png")))?);
        }
        store.publish(&report)?;
        verify_package(&root.join("retained"))?;
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn existing_evidence_reencoding_is_lossless_protected_and_idempotent() -> Result<()> {
        let root = std::env::temp_dir().join(format!("reencode-evidence-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(root.join("raw"))?;
        let pixels = image::RgbaImage::from_pixel(512, 256, image::Rgba([250, 250, 250, 255]));
        let input = root.join("raw/capture.png");
        pixels.save(&input)?;
        let mut source = ImageStore::create(&root.join("raw"), &root.join("source"))?;
        let relative = source.retain_image(&input, false)?;
        source.publish(&serde_json::json!({
            "portable_report": {"version":FORMAT_VERSION},
            "comparisons": [{
                "left":"OR", "right":"SDR",
                "findings":[{
                    "sheet":"Data", "cell":"A1:B2",
                    "left_png":relative, "right_png":relative,
                    "pixels_compared":true, "pixels_differ":false
                }]
            }]
        }))?;
        let original = fs::read(root.join("source/report.json"))?;
        let encoded = reencode_verified_package(&root.join("source"), &root.join("encoded"))?;
        verify_package(&root.join("encoded"))?;
        let report = read_json_file(&encoded.report_path)?;
        let retained = report["comparisons"][0]["findings"][0]["left_png"]
            .as_str()
            .unwrap();
        assert!(retained.ends_with(".webp"));
        assert_eq!(
            image::open(root.join("encoded").join(retained))?.into_rgba8(),
            pixels
        );
        assert_eq!(fs::read(root.join("source/report.json"))?, original);
        assert_eq!(super::super::difference_count(&report), 0);
        assert!(report["evidence_reencoding"]["source_report"]["sha256"].is_string());
        reencode_verified_package(&root.join("encoded"), &root.join("repeated"))?;
        assert_eq!(
            fs::read(encoded.report_path)?,
            fs::read(root.join("repeated/report.json"))?
        );

        let mut protected = ImageStore::create(&root.join("raw"), &root.join("protected"))?;
        let reference = protected.retain_image(&input, false)?;
        protected.publish(&serde_json::json!({
            "portable_report":{"version":FORMAT_VERSION},
            "findings":[{
                "left_png":reference, "right_png":reference,
                "pixels_compared":true, "pixels_differ":true
            }]
        }))?;
        reencode_verified_package(&root.join("protected"), &root.join("protected-copy"))?;
        assert_eq!(
            fs::read(root.join("protected-copy").join(reference))?,
            fs::read(input)?
        );
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn equal_png_recompression_preserves_pixels_and_protects_differences() -> Result<()> {
        let root = std::env::temp_dir().join(format!("equal-png-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root)?;
        let source = root.join("raw");
        fs::create_dir(&source)?;
        let path = source.join("capture.png");
        let pixels = image::RgbaImage::from_pixel(512, 256, image::Rgba([255, 255, 255, 255]));
        image::codecs::png::PngEncoder::new_with_quality(
            File::create(&path)?,
            image::codecs::png::CompressionType::Fast,
            image::codecs::png::FilterType::NoFilter,
        )
        .write_image(
            pixels.as_raw(),
            pixels.width(),
            pixels.height(),
            image::ExtendedColorType::Rgba8,
        )?;
        let original = fs::read(&path)?;
        let mut store = ImageStore::create(&source, &root.join("compressed"))?;
        let retained = store.retain_image(&path, true)?;
        let encoded = fs::read(store.destination.join(&retained))?;
        assert!(encoded.len() < original.len());
        assert_eq!(image::load_from_memory(&encoded)?.into_rgba8(), pixels);
        assert_eq!(fs::read(&path)?, original);
        let already_encoded = source.join("already-compressed.png");
        fs::write(&already_encoded, &encoded)?;
        let retained_again = store.retain_image(&already_encoded, true)?;
        assert_eq!(retained_again, retained);
        assert_eq!(fs::read(store.destination.join(&retained_again))?, encoded);
        assert_eq!(
            store
                .equal_png_results
                .get(&bytes_identity(&original).sha256),
            Some(&retained)
        );
        store.publish(&serde_json::json!({
            "portable_report": {"version":FORMAT_VERSION},
            "findings": [{
                "left_png": retained,
                "right_png": retained,
                "pixels_compared": true,
                "pixels_differ": false
            }]
        }))?;
        verify_package(&root.join("compressed"))?;
        copy_verified_package(&root.join("compressed"), &root.join("copied"))?;
        verify_package(&root.join("copied"))?;
        let mut protected = ImageStore::create(&source, &root.join("protected"))?;
        let retained = protected.retain_image(&path, false)?;
        assert_eq!(fs::read(protected.destination.join(retained))?, original);
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn batched_retention_matches_serial_bytes_aliases_and_protection() -> Result<()> {
        let root = std::env::temp_dir().join(format!("retention-batches-{}", uuid::Uuid::new_v4()));
        let raw = root.join("raw");
        fs::create_dir_all(&raw)?;
        for (index, name) in ["a", "b", "c", "d", "e"].iter().enumerate() {
            let color = if index < 3 { 91 } else { index as u8 };
            image::RgbaImage::from_pixel(256, 64, image::Rgba([color, 70, 2, 255]))
                .save(raw.join(format!("{name}.png")))?;
        }
        let report = serde_json::json!({"portable_report":{"version":FORMAT_VERSION},"comparisons":[{"findings":[
            {"pixels_compared":true,"pixels_differ":false,"left_png":"a.png","right_png":"b.png"},
            {"pixels_compared":true,"pixels_differ":false,"left_png":"c.png","right_png":"d.png"},
            {"pixels_compared":true,"pixels_differ":true,"left_png":"a.png","right_png":"e.png"}
        ]}]});
        let mut serial = ImageStore::create(&raw, &root.join("serial"))?;
        let mut references = BTreeSet::new();
        collect_image_references(&report, &mut references)?;
        let mut equal = BTreeSet::new();
        let mut protected = BTreeSet::new();
        classify_image_references(&report, &mut equal, &mut protected);
        let mut aliases = BTreeMap::new();
        for original in references {
            let source = serial.source_image(&original)?;
            let compress = equal.contains(&original) && !protected.contains(&original);
            aliases.insert(original, serial.retain_image(&source, compress)?);
        }
        let mut expected = report.clone();
        replace_references(&mut expected, &aliases);
        let mut batched_report = report;
        let mut batched = ImageStore::create(&raw, &root.join("batched"))?;
        batched.retain_report_images(&mut batched_report)?;
        assert_eq!(batched_report["comparisons"], expected["comparisons"]);
        assert_eq!(serde_json::to_value(&batched.images)?, serde_json::to_value(&serial.images)?);
        for relative in batched.images.keys() {
            assert_eq!(fs::read(batched.destination.join(relative))?, fs::read(serial.destination.join(relative))?);
        }
        let protected_path = &batched_report["comparisons"][0]["findings"][2]["left_png"];
        assert!(protected_path.as_str().context("Protected path")?.ends_with(".png"));
        assert_eq!(super::super::difference_count(&batched_report), 1);
        batched.publish(&batched_report)?;
        verify_package(&root.join("batched"))?;
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn failed_batch_never_publishes_a_completion_manifest() -> Result<()> {
        let root = std::env::temp_dir().join(format!("retention-failure-{}", uuid::Uuid::new_v4()));
        let raw = root.join("raw");
        fs::create_dir_all(&raw)?;
        image::RgbaImage::from_pixel(64, 64, image::Rgba([10, 20, 30, 255]))
            .save(raw.join("a.png"))?;
        fs::write(raw.join("b.png"), b"not an image")?;
        let mut report = serde_json::json!({"comparisons":[{"findings":[{
            "pixels_compared":true,"pixels_differ":false,"left_png":"a.png","right_png":"b.png"
        }]}]});
        let mut store = ImageStore::create(&raw, &root.join("retained"))?;
        assert!(store.retain_report_images(&mut report).is_err());
        assert!(!root.join("retained/bundle.json").exists());
        assert!(!root.join("retained/report.json").exists());
        assert_eq!(fs::read(raw.join("b.png"))?, b"not an image");
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn an_image_shared_with_a_difference_is_protected() {
        let report = serde_json::json!([
            {"pixels_compared":true,"left_png":"shared.png","pixels_differ":false},
            {"pixels_compared":true,"left_png":"shared.png","pixels_differ":true}
        ]);
        let mut equal = BTreeSet::new();
        let mut protected = BTreeSet::new();
        classify_image_references(&report, &mut equal, &mut protected);
        assert!(equal.contains("shared.png") && protected.contains("shared.png"));
    }

    #[test]
    fn lossless_capture_encoding_preserves_transparent_pixels_and_large_dimensions() -> Result<()> {
        for pixels in [
            image::RgbaImage::from_pixel(512, 64, image::Rgba([91, 70, 2, 0])),
            image::RgbaImage::from_pixel(16_384, 2, image::Rgba([20, 30, 40, 255])),
        ] {
            let mut source = Vec::new();
            image::codecs::png::PngEncoder::new(&mut source).write_image(
                pixels.as_raw(),
                pixels.width(),
                pixels.height(),
                image::ExtendedColorType::Rgba8,
            )?;
            let (encoded, extension) = encode_equal_png(source)?;
            assert_eq!(image::load_from_memory(&encoded)?.into_rgba8(), pixels);
            if pixels.width() > 16_383 {
                assert_eq!(extension, "png");
            }
        }
        Ok(())
    }

    #[test]
    #[ignore = "Requires EQUAL_CAPTURE_DIAG_IMAGE retained equal capture"]
    fn retained_equal_capture_storage_encoding_preserves_all_pixels() -> Result<()> {
        let source = fs::read(std::env::var("EQUAL_CAPTURE_DIAG_IMAGE")?)?;
        let source_bytes = source.len();
        let expected = image::load_from_memory(&source)?.into_rgba8();
        let started = std::time::Instant::now();
        let (encoded, extension) = encode_equal_png(source)?;
        assert_eq!(image::load_from_memory(&encoded)?.into_rgba8(), expected);
        assert!(encoded.len() < source_bytes);
        assert_eq!(extension, "webp");
        eprintln!(
            "Retained equal capture: {source_bytes} -> {} bytes, {} ms",
            encoded.len(),
            started.elapsed().as_millis()
        );
        Ok(())
    }
}

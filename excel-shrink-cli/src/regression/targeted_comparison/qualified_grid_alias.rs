//! Opt-in logical addresses backed by an external source-scope audit.
//!
//! This is an evidence-recovery request, not a general hidden-tail proof.
//! Exact source hashes, complete native identities and live rectangle equality
//! are mandatory. Pixel and geometry comparisons still run normally.

use super::{capture_layout::Geometry, content_bounds::Rectangle, telemetry::LaneId, Candidate};
use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};
use zip::ZipArchive;

const MAX_PLAN_BYTES: u64 = 64 * 1024;
const MAX_PART_BYTES: u64 = 8 * 1024 * 1024;
const POLICY: &str = "externally-qualified-hidden-grid-alias-v1";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Plan {
    version: u8,
    policy: String,
    original_sha256: String,
    default_sha256: String,
    evidence: BTreeMap<PathBuf, String>,
    pub aliases: Vec<Alias>,
    #[serde(skip)]
    pub manifest_sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Alias {
    pub sheet: String,
    pub range: String,
    pub states: BTreeMap<String, Source>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Source {
    pub worksheet_part: String,
    parts: BTreeMap<String, String>,
    objects: Vec<Object>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Object {
    shape_id: u32,
    parent_shape_ids: Vec<u32>,
    name: String,
    shape_kind: u32,
}

pub(super) fn load(original: &Path, default: &Path) -> Result<Option<Plan>> {
    let Some(path) = std::env::var_os("EXCEL_SHRINK_CAPTURE_ALIAS_PLAN") else {
        return Ok(None);
    };
    let mut bytes = Vec::new();
    File::open(Path::new(&path))?
        .take(MAX_PLAN_BYTES + 1)
        .read_to_end(&mut bytes)?;
    let plan = parse(&bytes)?;
    ensure!(
        file_digest(original)? == plan.original_sha256,
        "Alias original input changed"
    );
    ensure!(
        file_digest(default)? == plan.default_sha256,
        "Alias transformed input changed"
    );
    for (path, expected) in &plan.evidence {
        ensure!(
            file_digest(path)? == *expected,
            "Alias source-scope evidence changed: {}",
            path.display()
        );
    }
    Ok(Some(plan))
}

fn parse(bytes: &[u8]) -> Result<Plan> {
    ensure!(
        bytes.len() as u64 <= MAX_PLAN_BYTES,
        "Alias plan exceeds its byte budget"
    );
    let mut plan: Plan = serde_json::from_slice(bytes)?;
    ensure!(
        plan.version == 1 && plan.policy == POLICY,
        "Unknown capture alias policy"
    );
    ensure!(
        valid_digest(&plan.original_sha256) && valid_digest(&plan.default_sha256),
        "Invalid alias input identity"
    );
    ensure!(
        !plan.evidence.is_empty() && plan.evidence.len() <= 16,
        "Missing or excessive external source-scope evidence"
    );
    ensure!(
        plan.evidence.values().all(|sha| valid_digest(sha)),
        "Invalid alias evidence digest"
    );
    ensure!(
        !plan.aliases.is_empty() && plan.aliases.len() <= 16,
        "Invalid alias count"
    );
    let mut sheets = BTreeSet::new();
    for alias in &plan.aliases {
        ensure!(
            !alias.sheet.is_empty() && sheets.insert(&alias.sheet),
            "Duplicate or empty alias worksheet"
        );
        let rectangle = Rectangle::parse(&alias.range)?;
        ensure!(
            rectangle.top == 1 && rectangle.left == 1,
            "Alias must start at A1"
        );
        ensure!(
            u64::from(rectangle.bottom) * u64::from(rectangle.right) <= 1_000_000,
            "Alias remains logically oversized"
        );
        ensure!(
            alias.states.keys().map(String::as_str).collect::<Vec<_>>() == ["OR", "SDR"],
            "Alias requires exactly the rebuilt original/transformed states"
        );
        for source in alias.states.values() {
            ensure!(
                !source.parts.is_empty() && source.parts.len() <= 32,
                "Invalid source part count"
            );
            ensure!(
                source.parts.contains_key(&source.worksheet_part),
                "Alias lacks its worksheet payload binding"
            );
            ensure!(
                source.parts.iter().all(|(part, sha)| {
                    part.starts_with("xl/")
                        && !part.contains("..")
                        && !part.contains('\\')
                        && valid_digest(sha)
                }),
                "Invalid alias source part binding"
            );
            ensure!(
                source.objects.len() <= 256,
                "Alias object census exceeds budget"
            );
            let mut identities = BTreeSet::new();
            for object in &source.objects {
                ensure!(
                    object.shape_id > 0 && !object.name.is_empty() && object.name.len() <= 512,
                    "Invalid alias object identity"
                );
                ensure!(
                    object.parent_shape_ids.len() <= 16,
                    "Alias group depth exceeds budget"
                );
                ensure!(
                    identities.insert((object.shape_id, object.parent_shape_ids.clone())),
                    "Duplicate alias object identity"
                );
            }
        }
    }
    plan.manifest_sha256 = format!("{:x}", Sha256::digest(bytes));
    Ok(plan)
}

pub(super) fn validate_source(path: &Path, source: &Source, worksheet_part: &str) -> Result<()> {
    ensure!(
        worksheet_part == source.worksheet_part,
        "Alias worksheet mapping changed"
    );
    let mut archive = ZipArchive::new(File::open(path)?)?;
    ensure!(
        archive.len() <= 100_000,
        "Alias package exceeds its entry budget"
    );
    let names: BTreeSet<_> = archive.file_names().map(str::to_ascii_lowercase).collect();
    ensure!(
        names.len() == archive.len(),
        "Ambiguous alias package members"
    );
    for (part, expected) in &source.parts {
        let mut entry = archive.by_name(part)?;
        ensure!(
            entry.size() <= MAX_PART_BYTES,
            "Alias metadata part exceeds its byte budget"
        );
        let actual = reader_digest(entry.by_ref().take(MAX_PART_BYTES + 1))?;
        ensure!(actual == *expected, "Alias source payload changed: {part}");
    }
    Ok(())
}

pub(super) fn validate_inventory(source: &Source, sheet: &str, observed: &Value) -> Result<()> {
    let inventory = &observed["legacy_controls"];
    ensure!(
        inventory["complete"] == true
            && inventory["source"] == "native_com"
            && inventory["sheet"] == sheet,
        "Incomplete alias native census"
    );
    ensure!(
        inventory["owned_excel_pid"]
            .as_u64()
            .is_some_and(|pid| pid > 0),
        "Alias census has no owned process"
    );
    ensure!(
        inventory["owned_excel_started_unix_ms"]
            .as_u64()
            .is_some_and(|birth| birth > 0),
        "Alias census has no process birth"
    );
    let objects = inventory["objects"]
        .as_array()
        .context("Alias census has no objects array")?;
    ensure!(
        objects.len() == source.objects.len(),
        "Alias native/source object counts differ"
    );
    let root_count = source
        .objects
        .iter()
        .filter(|object| object.parent_shape_ids.is_empty())
        .count();
    ensure!(
        inventory["top_level_shape_count"].as_u64() == Some(root_count as u64),
        "Alias root object count differs"
    );
    let mut seen = BTreeSet::new();
    for observed in objects {
        let id = observed["shape_id"]
            .as_u64()
            .context("Missing alias shape ID")?;
        let parents: Vec<u32> = serde_json::from_value(observed["parent_shape_ids"].clone())?;
        ensure!(
            seen.insert((id, parents.clone())),
            "Duplicate native alias object"
        );
        let source = source
            .objects
            .iter()
            .find(|object| u64::from(object.shape_id) == id && object.parent_shape_ids == parents)
            .context("Unexpected native alias object")?;
        ensure!(
            observed["name"] == source.name
                && observed["shape_kind"].as_u64() == Some(u64::from(source.shape_kind)),
            "Alias native identity or kind differs"
        );
        let geometry: Geometry = serde_json::from_value(observed["geometry"].clone())?;
        geometry.validate()?;
        ensure!(
            observed["rotation"].as_f64().is_some_and(f64::is_finite),
            "Invalid native alias rotation"
        );
    }
    Ok(())
}

pub(super) fn validate_rectangles(
    full: Geometry,
    alias: Geometry,
    pixel_budget: u64,
) -> Result<()> {
    full.validate()?;
    alias.validate()?;
    ensure!(
        !full.empty() && full == alias,
        "Full-grid alias changed the visible rectangle"
    );
    ensure!(
        full.fits_pixel_budget(pixel_budget),
        "Full-grid alias exceeds the existing image budget"
    );
    Ok(())
}

impl Alias {
    /// Selection uses tiles before coalescing; aliases act on one complete parent.
    pub fn requested_parent(&self, selected: &BTreeSet<Candidate>) -> Result<Candidate> {
        let matches: Vec<_> = selected
            .iter()
            .filter(|item| item.sheet == self.sheet)
            .collect();
        ensure!(
            matches.len() == 1,
            "Alias requires one coalesced requested region"
        );
        let requested = matches[0];
        let outer = Rectangle::parse(&requested.cell)?;
        let inner = Rectangle::parse(&self.range)?;
        ensure!(
            outer.top == 1
                && outer.left == 1
                && outer.bottom >= inner.bottom
                && outer.right >= inner.right,
            "Alias must be inside its original A1 request"
        );
        Ok(requested.clone())
    }

    pub fn source(&self, lane: LaneId) -> Result<&Source> {
        self.states
            .get(lane.key())
            .context("Alias is missing a compared state")
    }
}

fn valid_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn file_digest(path: &Path) -> Result<String> {
    reader_digest(File::open(path)?)
}

fn reader_digest(mut reader: impl Read) -> Result<String> {
    let mut hash = Sha256::new();
    let mut buffer = [0; 64 * 1024];
    loop {
        let count = reader.read(&mut buffer)?;
        if count == 0 {
            return Ok(format!("{:x}", hash.finalize()));
        }
        hash.update(&buffer[..count]);
    }
}

#[cfg(test)]
#[path = "qualified_grid_alias_tests.rs"]
mod tests;

//! Explicitly requested views of hidden worksheets, separate from source identity.
#[path = "worksheet_view_group.rs"]
mod group;

use super::WorkingPaths;
use crate::regression::{
    office_plan,
    xml_views::{Attributes, Kind, Reader, Tag},
};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Read, Write},
    ops::Range,
    path::Path,
};
use zip::{write::FileOptions, CompressionMethod, ZipArchive, ZipWriter};

const MAX_REQUEST_BYTES: u64 = 64 * 1024;
const MAX_METADATA_BYTES: u64 = 8 * 1024 * 1024;
const SHEET_NAMESPACE: &[u8] = b"http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const PACKAGE_REL_NAMESPACE: &[u8] =
    b"http://schemas.openxmlformats.org/package/2006/relationships";
const CONTENT_TYPES_NAMESPACE: &[u8] =
    b"http://schemas.openxmlformats.org/package/2006/content-types";
const WORKSHEET_CONTENT_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml";
const REL_NAMESPACE: &[u8] = b"http://schemas.openxmlformats.org/officeDocument/2006/relationships";
type Namespaces = BTreeMap<Vec<u8>, Vec<u8>>;

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub(super) enum StoredVisibility {
    #[serde(rename = "hidden")]
    Hidden,
    #[serde(rename = "veryHidden")]
    VeryHidden,
}

impl StoredVisibility {
    fn xml_value(self) -> &'static [u8] {
        match self {
            Self::Hidden => b"hidden",
            Self::VeryHidden => b"veryHidden",
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    version: u8,
    worksheet: String,
    original_sha256: String,
    default_sha256: String,
    stored_visibility: StoredVisibility,
}

#[derive(Serialize)]
pub(super) struct InputPreparation {
    pub source_sha256: String,
    prepared_sha256: String,
    workbook_xml_before_sha256: String,
    workbook_xml_after_sha256: String,
    worksheet_part: String,
    worksheet_relationship_id: String,
    preserved_member_payloads: usize,
    changed_parts: [&'static str; 1],
}

#[derive(Serialize)]
pub(super) struct SinglePreparation {
    version: u8,
    policy: &'static str,
    request_sha256: String,
    pub worksheet: String,
    worksheet_index: usize,
    stored_visibility: StoredVisibility,
    displayed_visibility: &'static str,
    pub original: InputPreparation,
    default: InputPreparation,
    scope: &'static str,
}

impl SinglePreparation {
    /// Saving or rebuilding must not silently hide the requested sheet again.
    pub(super) fn verify_working_copy_declarations(&self, paths: &WorkingPaths) -> Result<()> {
        for path in [&paths.original, &paths.default] {
            verify_visible_declarations(path, &[(self.worksheet.as_str(), self.worksheet_index)])?;
        }
        Ok(())
    }

    pub(super) fn verify_native_inventory(&self, inventory: &serde_json::Value) -> Result<()> {
        verify_native_target(inventory, &self.worksheet, self.worksheet_index)
    }
}

#[derive(Serialize)]
#[serde(untagged)]
pub(super) enum Preparation {
    Single(SinglePreparation),
    Group(group::Preparation),
}

impl Preparation {
    pub(super) fn original_source_sha256(&self) -> &str {
        match self {
            Self::Single(view) => &view.original.source_sha256,
            Self::Group(view) => view.original_source_sha256(),
        }
    }

    pub(super) fn description(&self) -> String {
        match self {
            Self::Single(view) => format!(
                "Observation view: {:?} is shown in both private copies; this is not the stored default view.",
                view.worksheet),
            Self::Group(view) => format!(
                "Observation group: {} requested worksheets are shown together; captures are restricted to this declared set. This is not the stored default view.",
                view.worksheet_names().count()),
        }
    }

    pub(super) fn includes_capture_sheet(&self, name: &str) -> bool {
        match self {
            Self::Single(_) => true,
            Self::Group(view) => view.worksheet_names().any(|worksheet| worksheet == name),
        }
    }

    pub(super) fn verify_working_copy_declarations(&self, paths: &WorkingPaths) -> Result<()> {
        match self {
            Self::Single(view) => view.verify_working_copy_declarations(paths),
            Self::Group(view) => view.verify_working_copy_declarations(paths),
        }
    }

    pub(super) fn verify_native_inventory(&self, inventory: &serde_json::Value) -> Result<()> {
        match self {
            Self::Single(view) => view.verify_native_inventory(inventory),
            Self::Group(view) => view.verify_native_inventory(inventory),
        }
    }
}

fn verify_visible_declarations(path: &Path, expected: &[(&str, usize)]) -> Result<()> {
    let mut package = ZipArchive::new(fs::File::open(path)?)?;
    let bytes = read_bounded(package.by_name("xl/workbook.xml")?, MAX_METADATA_BYTES)?;
    let inventory = office_plan::workbook_sheet_inventory(&bytes)?;
    for (name, index) in expected {
        let matches: Vec<_> = inventory.iter().filter(|sheet| sheet["name"] == *name).collect();
        ensure!(matches.len() == 1, "Requested view disappeared from a working copy");
        ensure!(matches[0]["state"] == "visible", "Requested view was hidden again");
        ensure!(matches[0]["order"].as_u64().and_then(|order| order.checked_add(1)) == Some(*index as u64),
            "Requested view's saved order changed");
    }
    Ok(())
}

fn verify_native_target(inventory: &serde_json::Value, name: &str, index: usize) -> Result<()> {
    ensure!(inventory["complete"] == true, "Worksheet-view native inventory is incomplete");
    let items = inventory["items"].as_array().context("Worksheet-view native items missing")?;
    let matches: Vec<_> = items.iter().filter(|item| item["name"] == name).collect();
    ensure!(matches.len() == 1, "Requested worksheet view is missing or ambiguous in Excel");
    let item = matches[0];
    ensure!(item["visibility"] == "Visible", "Requested worksheet was not shown in Excel");
    ensure!(item["position"].as_u64().and_then(|position| position.checked_add(1)) == Some(index as u64),
        "Requested worksheet's native position changed");
    Ok(())
}

struct XmlEdit {
    bytes: Vec<u8>,
    original_sha256: String,
    index: usize,
    relationship_id: String,
}

struct InspectedInput {
    source_sha256: String,
    edit: XmlEdit,
    part: String,
    members: usize,
}

/// Prepare both copies only after both source-bound requests pass inspection.
/// This chooses an observation context; it does not assert that hiding is inert.
pub(super) fn prepare(
    request_path: Option<&Path>,
    paths: &WorkingPaths,
) -> Result<Option<Preparation>> {
    let Some(request_path) = request_path else {
        return Ok(None);
    };
    let raw = read_bounded(fs::File::open(request_path)?, MAX_REQUEST_BYTES)?;
    let version = serde_json::from_slice::<serde_json::Value>(&raw)?["version"].as_u64();
    if version == Some(2) {
        return Ok(Some(Preparation::Group(group::prepare(&raw, paths)?)));
    }
    let request: Request = serde_json::from_slice(&raw)?;
    ensure!(
        request.version == 1,
        "Unknown worksheet-view request version"
    );
    ensure!(
        !request.worksheet.is_empty(),
        "Worksheet-view name is empty"
    );
    let original = inspect_input(&paths.original, &request.original_sha256, &request)?;
    let default = inspect_input(&paths.default, &request.default_sha256, &request)?;
    ensure!(
        original.edit.index == default.edit.index,
        "Requested worksheet order differs between inputs"
    );
    let worksheet_index = original.edit.index;
    let original = write_working_copy(&paths.original, original)?;
    let default = write_working_copy(&paths.default, default)?;
    if original.source_sha256 == default.source_sha256 {
        ensure!(
            original.prepared_sha256 == default.prepared_sha256,
            "Identical inputs received different worksheet-view preparations"
        );
    }
    Ok(Some(Preparation::Single(SinglePreparation {
        version: 1, policy: "explicit-hidden-worksheet-view-v1", request_sha256: digest(&raw),
        worksheet: request.worksheet, worksheet_index,
        stored_visibility: request.stored_visibility, displayed_visibility: "visible",
        original, default,
        scope: "One named worksheet is shown in both private working copies. All other member payloads remain unchanged. This is an explicit view, not the untouched stored default or a claim that visibility is semantically irrelevant.",
    })))
}

fn inspect_input(path: &Path, expected: &str, request: &Request) -> Result<InspectedInput> {
    let source_sha256 = deltasieve_engine::reuse::file_sha256(path)?;
    ensure!(
        source_sha256 == expected,
        "Worksheet-view request does not match an input hash"
    );
    let mut package = ZipArchive::new(fs::File::open(path)?)?;
    let names: BTreeSet<_> = package.file_names().collect();
    ensure!(
        names.len() == package.len(),
        "Duplicate ZIP members in worksheet-view input"
    );
    drop(names);
    let workbook = read_bounded(package.by_name("xl/workbook.xml")?, MAX_METADATA_BYTES)?;
    let edit = edit_workbook_xml(&workbook, &request.worksheet, request.stored_visibility)?;
    let relationships = read_bounded(
        package.by_name("xl/_rels/workbook.xml.rels")?,
        MAX_METADATA_BYTES,
    )?;
    let part = resolve_worksheet_relationship(&relationships, &edit.relationship_id)?;
    let content_types = read_bounded(package.by_name("[Content_Types].xml")?, MAX_METADATA_BYTES)?;
    require_worksheet_content_type(&content_types, &part)?;
    verify_worksheet_root(&mut package, &part)?;
    Ok(InspectedInput {
        source_sha256,
        edit,
        part,
        members: package.len(),
    })
}

fn verify_worksheet_root(package: &mut ZipArchive<fs::File>, part: &str) -> Result<()> {
    verify_worksheet_root_prefix(package.by_name(part)?)
}

fn verify_worksheet_root_prefix(input: impl Read) -> Result<()> {
    // This check establishes the root owner, not validity of the whole sheet.
    // Large sheetData bodies must not consume the metadata budget. The ZIP
    // rewrite still reads every preserved payload and checks its CRC.
    let mut sheet = Vec::new();
    input.take(MAX_METADATA_BYTES).read_to_end(&mut sheet)?;
    let mut reader = Reader::<64>::new(&sheet)?;
    let root = reader
        .next()?
        .context("Requested worksheet part is empty")?;
    let namespaces = root_namespaces(root)?;
    ensure!(
        root.depth == 0
            && root.kind != Kind::End
            && element_in_namespace(root, b"worksheet", SHEET_NAMESPACE, &namespaces),
        "Requested part is not an ordinary worksheet"
    );
    Ok(())
}

/// Formula inspection also includes legacy sheet families. A displayed worksheet
/// needs an ordinary worksheet relationship, content declaration and XML root.
fn resolve_worksheet_relationship(bytes: &[u8], requested_id: &str) -> Result<String> {
    let mut reader = Reader::<64>::new(bytes)?;
    let mut namespaces = Namespaces::new();
    let mut root_seen = false;
    let mut identifiers = BTreeSet::new();
    let mut selected = None;
    while let Some(tag) = reader.next()? {
        if tag.kind == Kind::End {
            continue;
        }
        if tag.depth == 0 {
            ensure!(!root_seen, "Multiple relationship roots");
            namespaces = root_namespaces(tag)?;
            ensure!(
                element_in_namespace(tag, b"Relationships", PACKAGE_REL_NAMESPACE, &namespaces),
                "Unsupported workbook relationship namespace"
            );
            root_seen = true;
            continue;
        }
        require_inherited_namespaces(tag)?;
        ensure!(
            tag.depth == 1
                && tag.kind == Kind::Empty
                && element_in_namespace(tag, b"Relationship", PACKAGE_REL_NAMESPACE, &namespaces),
            "Unsupported workbook relationship owner"
        );
        let identifier =
            office_plan::decode_attr(tag.attr(b"Id")?.context("Relationship Id missing")?)?;
        ensure!(
            identifiers.insert(identifier.clone()),
            "Duplicate workbook relationship Id"
        );
        if identifier != requested_id {
            continue;
        }
        let relationship_type =
            office_plan::decode_attr(tag.attr(b"Type")?.context("Relationship Type missing")?)?;
        ensure!(
            relationship_type == format!("{}/worksheet", String::from_utf8_lossy(REL_NAMESPACE)),
            "Requested view is not an ordinary worksheet relationship"
        );
        ensure!(
            matches!(tag.attr(b"TargetMode")?, None | Some(b"Internal")),
            "Requested worksheet relationship is external"
        );
        let target =
            office_plan::decode_attr(tag.attr(b"Target")?.context("Worksheet target missing")?)?;
        ensure!(
            !target
                .bytes()
                .any(|byte| matches!(byte, b'%' | b'\\' | b':' | b'?' | b'#')),
            "Encoded or external worksheet targets are unsupported for this view"
        );
        selected = Some(office_plan::resolve_part_target(
            "xl/workbook.xml",
            &target,
        )?);
    }
    ensure!(root_seen, "Workbook relationship root missing");
    selected.context("Requested worksheet relationship was not found")
}

fn require_worksheet_content_type(bytes: &[u8], part: &str) -> Result<()> {
    let expected_part = format!("/{part}");
    let mut reader = Reader::<64>::new(bytes)?;
    let mut namespaces = Namespaces::new();
    let mut root_seen = false;
    let mut overrides = BTreeSet::new();
    let mut selected = false;
    while let Some(tag) = reader.next()? {
        if tag.kind == Kind::End {
            continue;
        }
        if tag.depth == 0 {
            ensure!(!root_seen, "Multiple content-type roots");
            namespaces = root_namespaces(tag)?;
            ensure!(
                element_in_namespace(tag, b"Types", CONTENT_TYPES_NAMESPACE, &namespaces),
                "Unsupported content-type namespace"
            );
            root_seen = true;
            continue;
        }
        require_inherited_namespaces(tag)?;
        ensure!(
            tag.depth == 1 && tag.kind == Kind::Empty,
            "Unsupported content-type declaration owner"
        );
        if element_in_namespace(tag, b"Default", CONTENT_TYPES_NAMESPACE, &namespaces) {
            continue;
        }
        ensure!(
            element_in_namespace(tag, b"Override", CONTENT_TYPES_NAMESPACE, &namespaces),
            "Unknown content-type declaration"
        );
        let name = office_plan::decode_attr(
            tag.attr(b"PartName")?
                .context("Content-type part missing")?,
        )?;
        ensure!(
            overrides.insert(name.clone()),
            "Duplicate content-type override"
        );
        if name != expected_part {
            continue;
        }
        let content_type = office_plan::decode_attr(
            tag.attr(b"ContentType")?
                .context("Worksheet content type missing")?,
        )?;
        ensure!(
            content_type == WORKSHEET_CONTENT_TYPE,
            "Requested part does not declare ordinary worksheet content"
        );
        selected = true;
    }
    ensure!(
        root_seen && selected,
        "Explicit ordinary worksheet content declaration missing"
    );
    Ok(())
}

/// Change only the selected, schema-owned state attribute's value bytes.
fn edit_workbook_xml(
    bytes: &[u8],
    worksheet: &str,
    visibility: StoredVisibility,
) -> Result<XmlEdit> {
    ensure!(
        bytes.len() as u64 <= MAX_METADATA_BYTES,
        "Workbook XML exceeds the view budget"
    );
    let inventory = office_plan::workbook_sheet_inventory(bytes)?;
    let unique: BTreeSet<_> = inventory
        .iter()
        .map(|sheet| sheet["name"].as_str())
        .collect();
    ensure!(
        unique.len() == inventory.len(),
        "Ambiguous worksheet names in view input"
    );
    let mut reader = Reader::<64>::new(bytes)?;
    let mut namespaces = Namespaces::new();
    let mut root_seen = false;
    let mut sheets_seen = false;
    let mut in_sheets = false;
    let mut count = 0;
    let mut selected: Option<(Range<usize>, usize, String)> = None;
    while let Some(tag) = reader.next()? {
        if tag.kind == Kind::End {
            if tag.depth == 1 && element_in_namespace(tag, b"sheets", SHEET_NAMESPACE, &namespaces)
            {
                in_sheets = false;
            }
            continue;
        }
        if tag.depth == 0 {
            ensure!(!root_seen, "Multiple workbook roots");
            namespaces = root_namespaces(tag)?;
            ensure!(
                element_in_namespace(tag, b"workbook", SHEET_NAMESPACE, &namespaces),
                "Unknown workbook namespace"
            );
            root_seen = true;
        } else if tag.depth == 1
            && element_in_namespace(tag, b"sheets", SHEET_NAMESPACE, &namespaces)
        {
            ensure!(!sheets_seen, "Multiple workbook sheet collections");
            require_inherited_namespaces(tag)?;
            sheets_seen = true;
            in_sheets = tag.kind == Kind::Start;
        } else if in_sheets && tag.depth == 2 {
            require_inherited_namespaces(tag)?;
            ensure!(
                element_in_namespace(tag, b"sheet", SHEET_NAMESPACE, &namespaces)
                    && tag.kind == Kind::Empty,
                "Unsupported workbook sheet declaration"
            );
            let declared = inventory
                .get(count)
                .context("Workbook inventory mismatch")?;
            count += 1;
            if declared["name"] != worksheet {
                continue;
            }
            ensure!(selected.is_none(), "Requested worksheet is ambiguous");
            let state = tag
                .attr(b"state")?
                .context("Requested worksheet is already visible")?;
            ensure!(
                state == visibility.xml_value(),
                "Stored worksheet visibility differs from the request"
            );
            let mut relationship_id = None;
            for entry in Attributes::new(tag.attrs) {
                let (name, value) = entry?;
                if let Some((prefix, local)) = split_qualified(name) {
                    if local == b"id"
                        && namespaces
                            .get(prefix)
                            .is_some_and(|uri| uri == REL_NAMESPACE)
                    {
                        ensure!(
                            !value.is_empty(),
                            "Requested worksheet relationship is empty"
                        );
                        ensure!(
                            relationship_id.is_none(),
                            "Requested worksheet has duplicate relationship attributes"
                        );
                        relationship_id = Some(office_plan::decode_attr(value)?);
                    }
                }
            }
            let relationship_id =
                relationship_id.context("Requested worksheet needs one bound relationship")?;
            let start = state.as_ptr() as usize - bytes.as_ptr() as usize;
            selected = Some((start..start + state.len(), count, relationship_id));
        }
    }
    ensure!(
        root_seen && sheets_seen && count == inventory.len(),
        "Unowned workbook sheet markup"
    );
    let (range, index, relationship_id) =
        selected.context("Requested hidden worksheet was not found")?;
    let mut prepared = bytes.to_vec();
    prepared.splice(range, b"visible".iter().copied());
    Ok(XmlEdit {
        bytes: prepared,
        original_sha256: digest(bytes),
        index,
        relationship_id,
    })
}

fn root_namespaces(tag: Tag<'_>) -> Result<Namespaces> {
    let mut result = Namespaces::new();
    let mut names = BTreeSet::new();
    for entry in Attributes::new(tag.attrs) {
        let (name, value) = entry?;
        ensure!(
            names.insert(name),
            "Duplicate XML attribute in view metadata"
        );
        let prefix = if name == b"xmlns" {
            Some(&b""[..])
        } else {
            name.strip_prefix(b"xmlns:")
        };
        if let Some(prefix) = prefix {
            result.insert(prefix.to_vec(), value.to_vec());
        }
    }
    Ok(result)
}

fn split_qualified(name: &[u8]) -> Option<(&[u8], &[u8])> {
    let at = name.iter().position(|byte| *byte == b':')?;
    Some((&name[..at], &name[at + 1..]))
}

fn element_in_namespace(
    tag: Tag<'_>,
    local: &[u8],
    namespace: &[u8],
    namespaces: &Namespaces,
) -> bool {
    let (prefix, actual) = split_qualified(tag.name).unwrap_or((&b""[..], tag.name));
    actual == local
        && namespaces
            .get(prefix)
            .is_some_and(|uri| uri.as_slice() == namespace)
}

fn require_inherited_namespaces(tag: Tag<'_>) -> Result<()> {
    let mut names = BTreeSet::new();
    for entry in Attributes::new(tag.attrs) {
        let (name, _) = entry?;
        ensure!(
            names.insert(name),
            "Duplicate XML attribute in view metadata"
        );
        ensure!(
            name != b"xmlns" && !name.starts_with(b"xmlns:"),
            "Nested namespace declarations are unsupported in worksheet-view metadata"
        );
    }
    Ok(())
}

fn write_working_copy(path: &Path, inspected: InspectedInput) -> Result<InputPreparation> {
    let prepared_sha256 = write_workbook_member(path, &inspected.source_sha256, &inspected.edit.bytes)?;
    Ok(InputPreparation {
        source_sha256: inspected.source_sha256,
        prepared_sha256,
        workbook_xml_before_sha256: inspected.edit.original_sha256,
        workbook_xml_after_sha256: digest(&inspected.edit.bytes),
        worksheet_part: inspected.part,
        worksheet_relationship_id: inspected.edit.relationship_id,
        preserved_member_payloads: inspected.members - 1,
        changed_parts: ["xl/workbook.xml"],
    })
}

fn write_workbook_member(path: &Path, expected: &str, workbook: &[u8]) -> Result<String> {
    ensure!(
        deltasieve_engine::reuse::file_sha256(path)? == expected,
        "Working copy changed during worksheet-view preparation"
    );
    let pending = path.with_extension("worksheet-view.pending");
    let file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&pending)?;
    let mut input = ZipArchive::new(fs::File::open(path)?)?;
    let mut output = ZipWriter::new(file);
    for index in 0..input.len() {
        let member = input.by_index(index)?;
        if member.name() == "xl/workbook.xml" {
            output.start_file(
                "xl/workbook.xml",
                FileOptions::default()
                    .compression_method(CompressionMethod::Deflated)
                    .compression_level(Some(6)),
            )?;
            output.write_all(workbook)?;
        } else {
            output.raw_copy_file(member)?;
        }
    }
    output.finish()?.sync_all()?;
    drop(input);
    fs::rename(&pending, path)?;
    deltasieve_engine::reuse::file_sha256(path)
}

fn read_bounded(mut input: impl Read, limit: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    input.by_ref().take(limit + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= limit,
        "Worksheet-view metadata exceeds its read budget"
    );
    Ok(bytes)
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
        time::{SystemTime, UNIX_EPOCH},
    };

    #[test]
    fn worksheet_root_check_is_bounded_independently_of_body_size() -> Result<()> {
        let root = format!(
            "<worksheet xmlns=\"{}\"><sheetData>",
            String::from_utf8_lossy(SHEET_NAMESPACE)
        );
        let mut input = std::io::Cursor::new(root.into_bytes())
            .chain(std::io::repeat(b' ').take(MAX_METADATA_BYTES * 2));
        verify_worksheet_root_prefix(&mut input)?;
        let mut remaining = Vec::new();
        input.read_to_end(&mut remaining)?;
        assert!(remaining.len() as u64 > MAX_METADATA_BYTES);
        Ok(())
    }

    #[test]
    fn worksheet_root_check_rejects_foreign_or_unbounded_prologs() {
        for bytes in [
            b"<worksheet xmlns=\"urn:foreign\">".as_slice(),
            b"<!DOCTYPE worksheet><worksheet/>".as_slice(),
            b"<worksheet".as_slice(),
            b"".as_slice(),
        ] {
            assert!(verify_worksheet_root_prefix(bytes).is_err());
        }
        assert!(verify_worksheet_root_prefix(
            std::io::repeat(b' ').take(MAX_METADATA_BYTES + 1)
        )
        .is_err());
    }

    fn workbook(state: &str) -> Vec<u8> {
        format!(
            r#"<workbook xmlns="{}" xmlns:r="{}">
  <sheets>
    <sheet name="Visible" sheetId="1" r:id="rId1"/>
    <sheet name="Hidden &amp; values" sheetId="2" state="{state}" r:id="rId2"/>
  </sheets>
</workbook>"#,
            String::from_utf8_lossy(SHEET_NAMESPACE),
            String::from_utf8_lossy(REL_NAMESPACE)
        )
        .into_bytes()
    }

    fn edit(bytes: &[u8]) -> Result<XmlEdit> {
        edit_workbook_xml(bytes, "Hidden & values", StoredVisibility::Hidden)
    }

    #[test]
    fn changes_only_the_owned_visibility_value() -> Result<()> {
        let before = workbook("hidden");
        let after = edit(&before)?;
        assert_eq!(after.index, 2);
        assert_eq!(after.original_sha256, digest(&before));
        assert_eq!(
            after.bytes,
            String::from_utf8(before)?
                .replace("state=\"hidden\"", "state=\"visible\"")
                .into_bytes()
        );
        Ok(())
    }

    #[test]
    fn supports_very_hidden_and_consistently_prefixed_elements() -> Result<()> {
        let before = workbook("veryHidden");
        let after = edit_workbook_xml(&before, "Hidden & values", StoredVisibility::VeryHidden)?;
        assert!(String::from_utf8(after.bytes)?.contains("state=\"visible\""));
        let prefixed = String::from_utf8(workbook("hidden"))?
            .replace("xmlns=", "xmlns:x=")
            .replace("<workbook", "<x:workbook")
            .replace("</workbook", "</x:workbook")
            .replace("<sheets", "<x:sheets")
            .replace("</sheets", "</x:sheets")
            .replace("<sheet ", "<x:sheet ");
        assert_eq!(edit(prefixed.as_bytes())?.index, 2);
        Ok(())
    }

    #[test]
    fn rejects_visibility_mismatch_missing_target_and_duplicate_names() -> Result<()> {
        assert!(edit(&workbook("visible")).is_err());
        assert!(edit(&workbook("veryHidden")).is_err());
        assert!(
            edit_workbook_xml(&workbook("hidden"), "Absent", StoredVisibility::Hidden).is_err()
        );
        let duplicate = String::from_utf8(workbook("hidden"))?
            .replace("name=\"Visible\"", "name=\"Hidden &amp; values\"");
        assert!(edit(duplicate.as_bytes()).is_err());
        Ok(())
    }

    #[test]
    fn rejects_foreign_rebound_and_unowned_sheet_markup() -> Result<()> {
        let original = String::from_utf8(workbook("hidden"))?;
        for invalid in [
            original.replace("/spreadsheetml/2006/main", "/foreign"),
            original.replace("<sheets>", "<sheets xmlns=\"foreign\">"),
            original.replace("<sheets>", "<sheets xmlns:r=\"foreign\">"),
            original.replace("xmlns:r=", "xmlns:foreign="),
            original.replace(
                "</workbook>",
                "<foreign><sheet name=\"Other\" sheetId=\"3\"/></foreign></workbook>",
            ),
            original.replace("</sheets>", "</sheets><sheets/>"),
            original.replace("</workbook>", ""),
            format!("<!DOCTYPE workbook [<!ENTITY x 'bad'>]>{original}"),
        ] {
            assert!(edit(invalid.as_bytes()).is_err(), "Accepted {invalid}");
        }
        Ok(())
    }

    #[test]
    fn no_view_has_no_input_io_or_mutation() -> Result<()> {
        let paths = WorkingPaths {
            original: PathBuf::from("absent-original"),
            default: PathBuf::from("absent-default"),
        };
        assert!(prepare(None, &paths)?.is_none());
        assert_eq!(read_bounded(&b"abc"[..], 3)?, b"abc");
        assert!(read_bounded(&b"abcd"[..], 3).is_err());
        Ok(())
    }

    #[test]
    fn worksheet_relationship_and_content_owners_are_explicit() -> Result<()> {
        let relationships = format!(
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId2" Type="{}/worksheet" Target="worksheets/sheet2.xml"/>
</Relationships>"#,
            String::from_utf8_lossy(REL_NAMESPACE)
        );
        assert_eq!(
            resolve_worksheet_relationship(relationships.as_bytes(), "rId2")?,
            "xl/worksheets/sheet2.xml"
        );
        for invalid in [
            relationships.replace("/worksheet\"", "/dialogsheet\""),
            relationships.replace("/worksheet\"", "/macrosheet\""),
            relationships.replace("Target=", "TargetMode=\"External\" Target="),
            relationships.replace("Target=", "xmlns=\"foreign\" Target="),
            relationships.replace("package/2006/relationships", "foreign/relationships"),
            relationships.replace("worksheets/sheet2.xml", "../../outside.xml"),
            relationships.replace("worksheets/sheet2.xml", "https://example.invalid/sheet.xml"),
            relationships.replace("worksheets/sheet2.xml", "worksheets/sheet%32.xml"),
        ] {
            assert!(resolve_worksheet_relationship(invalid.as_bytes(), "rId2").is_err());
        }
        assert!(resolve_worksheet_relationship(relationships.as_bytes(), "missing").is_err());
        let types = r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Override PartName="/xl/worksheets/sheet2.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
</Types>"#;
        require_worksheet_content_type(types.as_bytes(), "xl/worksheets/sheet2.xml")?;
        for invalid in [
            types.replace(
                "spreadsheetml.worksheet+xml",
                "spreadsheetml.dialogsheet+xml",
            ),
            types.replace(
                "spreadsheetml.worksheet+xml",
                "spreadsheetml.macrosheet+xml",
            ),
            types.replace("sheet2.xml", "other.xml"),
            types.replace("<Override ", "<Override xmlns=\"foreign\" "),
            types.replace("package/2006/content-types", "foreign/content-types"),
        ] {
            assert!(
                require_worksheet_content_type(invalid.as_bytes(), "xl/worksheets/sheet2.xml")
                    .is_err()
            );
        }
        Ok(())
    }

    fn package(path: &Path, state: &str) -> Result<()> {
        let mut writer = ZipWriter::new(fs::File::create(path)?);
        let relationships = format!(
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="{}/worksheet" Target="worksheets/sheet1.xml"/>
  <Relationship Id="rId2" Type="{}/worksheet" Target="worksheets/sheet2.xml"/>
</Relationships>"#,
            String::from_utf8_lossy(REL_NAMESPACE),
            String::from_utf8_lossy(REL_NAMESPACE)
        );
        let sheet = format!(
            "<worksheet xmlns=\"{}\"><sheetData/></worksheet>",
            String::from_utf8_lossy(SHEET_NAMESPACE)
        );
        for (name, bytes) in [
            ("xl/workbook.xml", workbook(state)),
            (
                "[Content_Types].xml",
                format!(
                    r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Override PartName="/xl/worksheets/sheet1.xml" ContentType="{WORKSHEET_CONTENT_TYPE}"/>
  <Override PartName="/xl/worksheets/sheet2.xml" ContentType="{WORKSHEET_CONTENT_TYPE}"/>
</Types>"#
                )
                .into_bytes(),
            ),
            ("xl/_rels/workbook.xml.rels", relationships.into_bytes()),
            ("xl/worksheets/sheet1.xml", sheet.as_bytes().to_vec()),
            ("xl/worksheets/sheet2.xml", sheet.into_bytes()),
            ("preserved.bin", b"unchanged opaque payload".to_vec()),
        ] {
            writer.start_file(
                name,
                FileOptions::default().compression_method(CompressionMethod::Deflated),
            )?;
            writer.write_all(&bytes)?;
        }
        writer.finish()?;
        Ok(())
    }

    pub(super) fn temporary_inputs(default_state: &str) -> Result<(PathBuf, WorkingPaths, PathBuf)> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let root = std::env::temp_dir().join(format!(
            "worksheet-view-{}-{nonce}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root)?;
        let paths = WorkingPaths {
            original: root.join("original.xlsx"),
            default: root.join("default.xlsx"),
        };
        package(&paths.original, "hidden")?;
        package(&paths.default, default_state)?;
        let request = root.join("request.json");
        fs::write(
            &request,
            serde_json::to_vec(&serde_json::json!({
                "version":1, "worksheet":"Hidden & values", "stored_visibility":"hidden",
                "original_sha256":deltasieve_engine::reuse::file_sha256(&paths.original)?,
                "default_sha256":deltasieve_engine::reuse::file_sha256(&paths.default)?
            }))?,
        )?;
        Ok((root, paths, request))
    }

    pub(super) fn remove_test_directory(root: &Path) -> Result<()> {
        let resolved = root.canonicalize()?;
        assert_eq!(
            resolved.parent(),
            Some(std::env::temp_dir().canonicalize()?.as_path())
        );
        assert!(resolved
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("worksheet-view-"));
        fs::remove_dir_all(resolved)?;
        Ok(())
    }

    pub(super) fn payloads(path: &Path) -> Result<BTreeMap<String, Vec<u8>>> {
        let mut package = ZipArchive::new(fs::File::open(path)?)?;
        let mut result = BTreeMap::new();
        for index in 0..package.len() {
            let mut member = package.by_index(index)?;
            result.insert(
                member.name().into(),
                read_bounded(&mut member, MAX_METADATA_BYTES)?,
            );
        }
        Ok(result)
    }

    #[test]
    fn package_rewrite_preserves_other_payloads_and_raw_source_identity() -> Result<()> {
        let (root, paths, request) = temporary_inputs("hidden")?;
        let before = payloads(&paths.original)?;
        let source = deltasieve_engine::reuse::file_sha256(&paths.original)?;
        let view = prepare(Some(&request), &paths)?.unwrap();
        let Preparation::Single(single) = &view else {
            panic!("Expected a legacy single-worksheet view");
        };
        assert_eq!(single.original.source_sha256, source);
        assert_eq!(single.default.source_sha256, source);
        assert_eq!(single.original.prepared_sha256, single.default.prepared_sha256);
        assert_eq!(single.original.worksheet_part, "xl/worksheets/sheet2.xml");
        view.verify_working_copy_declarations(&paths)?;
        let after = payloads(&paths.original)?;
        let changed: Vec<_> = before
            .keys()
            .filter(|name| before[*name] != after[*name])
            .collect();
        assert_eq!(changed, ["xl/workbook.xml"]);
        assert_eq!(payloads(&paths.default)?, after);
        remove_test_directory(&root)
    }

    #[test]
    fn candidate_visibility_changes_cannot_be_normalized_away() -> Result<()> {
        let (root, paths, request) = temporary_inputs("visible")?;
        let before = [payloads(&paths.original)?, payloads(&paths.default)?];
        assert!(prepare(Some(&request), &paths).is_err());
        assert_eq!(payloads(&paths.original)?, before[0]);
        assert_eq!(payloads(&paths.default)?, before[1]);
        remove_test_directory(&root)
    }

    #[test]
    fn input_hash_and_request_schema_fail_before_rewriting() -> Result<()> {
        let (root, paths, request) = temporary_inputs("hidden")?;
        let before = payloads(&paths.original)?;
        let default_before = payloads(&paths.default)?;
        let original = fs::read(&request)?;
        let mut invalid: serde_json::Value = serde_json::from_slice(&original)?;
        invalid["original_sha256"] = serde_json::json!("0".repeat(64));
        fs::write(&request, serde_json::to_vec(&invalid)?)?;
        assert!(prepare(Some(&request), &paths).is_err());
        invalid = serde_json::from_slice(&original)?;
        invalid["ignore_visibility_changes"] = serde_json::json!(true);
        fs::write(&request, serde_json::to_vec(&invalid)?)?;
        assert!(prepare(Some(&request), &paths).is_err());
        assert_eq!(payloads(&paths.original)?, before);
        assert_eq!(payloads(&paths.default)?, default_before);
        remove_test_directory(&root)
    }

    #[test]
    fn a_dialog_relationship_is_not_an_ordinary_worksheet_view() -> Result<()> {
        let (root, paths, request) = temporary_inputs("hidden")?;
        let entries = payloads(&paths.default)?;
        let mut writer = ZipWriter::new(fs::File::create(&paths.default)?);
        for (name, mut bytes) in entries {
            if name == "xl/_rels/workbook.xml.rels" {
                let xml = String::from_utf8(bytes)?;
                let ordinary = format!(
                    "Id=\"rId2\" Type=\"{}/worksheet\"",
                    String::from_utf8_lossy(REL_NAMESPACE)
                );
                let dialog = ordinary.replace("/worksheet\"", "/dialogsheet\"");
                assert_eq!(xml.matches(&ordinary).count(), 1);
                bytes = xml.replace(&ordinary, &dialog).into_bytes();
            }
            writer.start_file(name, FileOptions::default())?;
            writer.write_all(&bytes)?;
        }
        writer.finish()?;
        let mut input: serde_json::Value = serde_json::from_slice(&fs::read(&request)?)?;
        input["default_sha256"] =
            serde_json::json!(deltasieve_engine::reuse::file_sha256(&paths.default)?);
        fs::write(&request, serde_json::to_vec(&input)?)?;
        let before = [payloads(&paths.original)?, payloads(&paths.default)?];
        assert!(prepare(Some(&request), &paths).is_err());
        assert_eq!(payloads(&paths.original)?, before[0]);
        assert_eq!(payloads(&paths.default)?, before[1]);
        remove_test_directory(&root)
    }

    #[test]
    fn native_target_must_be_unique_visible_and_at_the_expected_position() -> Result<()> {
        let (root, paths, request) = temporary_inputs("hidden")?;
        let view = prepare(Some(&request), &paths)?.unwrap();
        let valid = serde_json::json!({"complete":true,"items":[
            {"name":"Hidden & values","position":1,"visibility":"Visible"}
        ]});
        view.verify_native_inventory(&valid)?;
        for invalid in [
            serde_json::json!({"complete":false,"items":valid["items"]}),
            serde_json::json!({"complete":true,"items":[]}),
            serde_json::json!({"complete":true,"items":[valid["items"][0],valid["items"][0]]}),
            serde_json::json!({"complete":true,"items":[{"name":"Hidden & values","position":1,"visibility":"Hidden"}]}),
            serde_json::json!({"complete":true,"items":[{"name":"Hidden & values","position":0,"visibility":"Visible"}]}),
        ] {
            assert!(view.verify_native_inventory(&invalid).is_err());
        }
        package(&paths.default, "hidden")?;
        assert!(view.verify_working_copy_declarations(&paths).is_err());
        remove_test_directory(&root)
    }
}

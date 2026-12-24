//! Hash worksheet-owned drawing parts and their package dependencies.
//! Binary media are streamed as bytes; external targets are never fetched.
use super::ole_metadata::namespaces::Namespaces;
use crate::regression::{
    office_plan::{decode_attr, resolve_part_target},
    xml_views::{Attributes, Kind, Reader},
};
use anyhow::{ensure, Context, Result};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs::File,
    io::Read,
};
use zip::ZipArchive;

const PACKAGE_REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const OFFICE_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/";
const MAX_PARTS: usize = 4096;
const MAX_BYTES: u64 = 1024 * 1024 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub(super) struct Dependencies {
    pub parts: BTreeMap<String, String>,
    pub external_graphics: bool,
}

#[derive(Serialize)]
struct Relationship {
    id: String,
    kind: String,
    target: String,
    external: bool,
}

pub(super) fn read(archive: &mut ZipArchive<File>, worksheet: &str) -> Result<Dependencies> {
    ensure!(
        archive.len() <= 100_000,
        "Object dependency package exceeds entry budget"
    );
    let duplicates = duplicate_parts(archive)?;
    let mut roots: Vec<_> = relationships(archive, worksheet, &duplicates)?
        .into_iter()
        .filter(|relation| is_graphic_relationship(&relation.kind))
        .collect();
    if roots.is_empty() {
        return Ok(Dependencies::default());
    }
    ensure!(
        !duplicates.contains(worksheet),
        "Ambiguous object-owning worksheet part"
    );
    // Only explicit drawing/VML links are eligible for reachability pruning.
    // Unknown relationship types remain conservative dependencies.
    if let Some(referenced) = worksheet_relationship_ids(archive, worksheet)? {
        roots.retain(|relation| {
            !matches!(
                relation.kind.strip_prefix(OFFICE_REL),
                Some("drawing" | "vmlDrawing")
            ) || referenced.contains(&relation.id)
        });
    }
    if roots.is_empty() {
        return Ok(Dependencies::default());
    }
    let mut result = Dependencies::default();
    result.parts.insert(
        format!("relationships:{worksheet}"),
        digest(&serde_json::to_vec(&roots)?),
    );
    let mut queue = VecDeque::new();
    enqueue(&roots, 0, &mut queue, &mut result)?;
    let mut visited = BTreeSet::new();
    let mut total_bytes = 0u64;
    while let Some((part, depth)) = queue.pop_front() {
        if !visited.insert(part.clone()) {
            continue;
        }
        ensure!(
            depth <= 32 && visited.len() <= MAX_PARTS,
            "Object dependency graph exceeds budget"
        );
        ensure!(
            !duplicates.contains(&part),
            "Ambiguous object dependency part"
        );
        let mut entry = archive
            .by_name(&part)
            .with_context(|| format!("Object dependency part missing: {part}"))?;
        let declared_bytes = entry.size();
        let identity = hash_bounded_part(&mut entry, declared_bytes, MAX_BYTES - total_bytes)?;
        total_bytes = total_bytes
            .checked_add(declared_bytes)
            .context("Object dependency byte count overflow")?;
        drop(entry);
        result.parts.insert(part.clone(), identity);
        let children = relationships(archive, &part, &duplicates)?;
        if !children.is_empty() {
            result.parts.insert(
                format!("relationships:{part}"),
                digest(&serde_json::to_vec(&children)?),
            );
        }
        enqueue(&children, depth + 1, &mut queue, &mut result)?;
    }
    Ok(result)
}


/// Inspect small worksheets without adding unbounded memory to dependency discovery.
/// Large worksheets keep the conservative relationship graph unchanged.
fn worksheet_relationship_ids(
    archive: &mut ZipArchive<File>,
    worksheet: &str,
) -> Result<Option<BTreeSet<String>>> {
    const MAX_WORKSHEET_BYTES: u64 = 16 * 1024 * 1024;
    let mut entry = archive.by_name(worksheet)?;
    if entry.size() > MAX_WORKSHEET_BYTES {
        return Ok(None);
    }
    let mut bytes = Vec::new();
    entry.by_ref().take(MAX_WORKSHEET_BYTES + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= MAX_WORKSHEET_BYTES, "Worksheet exceeds declared size");
    super::shared_string_append::require_known_processing_instructions(&bytes)?;
    let mut reader = Reader::<64>::new(&bytes)?;
    let mut namespaces = Namespaces::default();
    let mut referenced = BTreeSet::new();
    while let Some(tag) = reader.next()? {
        namespaces.observe(tag)?;
        if tag.kind == Kind::End {
            continue;
        }
        for attribute in Attributes::new(tag.attrs) {
            let (name, value) = attribute?;
            if !name.contains(&b':') || name.starts_with(b"xmlns:") {
                continue;
            }
            match namespaces.element(name)?.as_deref() {
                Some("http://schemas.openxmlformats.org/officeDocument/2006/relationships") => {
                    referenced.insert(decode_attr(value)?);
                }
                None => return Ok(None),
                _ => {}
            }
        }
    }
    Ok(Some(referenced))
}

fn hash_bounded_part(
    mut input: impl Read,
    declared_bytes: u64,
    remaining_budget: u64,
) -> Result<String> {
    ensure!(
        declared_bytes <= remaining_budget,
        "Object dependency bytes exceed budget"
    );
    let mut hash = Sha256::new();
    let mut read_bytes = 0u64;
    let mut buffer = [0u8; 32 * 1024];
    loop {
        let count = input.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        read_bytes += count as u64;
        ensure!(
            read_bytes <= declared_bytes,
            "Object dependency exceeds declared size"
        );
        hash.update(&buffer[..count]);
    }
    ensure!(
        read_bytes == declared_bytes,
        "Truncated object dependency part"
    );
    Ok(format!("{:x}", hash.finalize()))
}

fn enqueue(
    relationships: &[Relationship],
    depth: usize,
    queue: &mut VecDeque<(String, usize)>,
    result: &mut Dependencies,
) -> Result<()> {
    for relation in relationships {
        // A hyperlink affects navigation, not the pixels of the drawing.
        if relation.kind == format!("{OFFICE_REL}hyperlink") {
            continue;
        }
        if relation.external {
            result.external_graphics = true;
        } else {
            ensure!(
                queue.len() < MAX_PARTS,
                "Object dependency queue exceeds budget"
            );
            queue.push_back((relation.target.clone(), depth));
        }
    }
    Ok(())
}

fn is_graphic_relationship(kind: &str) -> bool {
    // Navigation and printer settings have no worksheet-screen representation.
    // Unknown relationships remain dependencies rather than silently disappearing.
    !matches!(
        kind.strip_prefix(OFFICE_REL),
        Some("hyperlink" | "printerSettings")
    )
}

fn duplicate_parts(archive: &mut ZipArchive<File>) -> Result<BTreeSet<String>> {
    if archive.file_names().count() == archive.len() {
        return Ok(BTreeSet::new());
    }
    let mut seen = BTreeSet::new();
    let mut duplicates = BTreeSet::new();
    for index in 0..archive.len() {
        let entry = archive.by_index_raw(index)?;
        let name = entry.name().to_owned();
        if !seen.insert(name.clone()) {
            duplicates.insert(name);
        }
    }
    Ok(duplicates)
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn relationships(
    archive: &mut ZipArchive<File>,
    part: &str,
    duplicates: &BTreeSet<String>,
) -> Result<Vec<Relationship>> {
    let (directory, file) = part
        .rsplit_once('/')
        .context("Object part directory missing")?;
    let name = format!("{directory}/_rels/{file}.rels");
    ensure!(
        !duplicates.contains(&name),
        "Ambiguous object relationship part"
    );
    let mut entry = match archive.by_name(&name) {
        Ok(entry) => entry,
        Err(zip::result::ZipError::FileNotFound) => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    ensure!(
        entry.size() <= 1024 * 1024,
        "Object relationships exceed byte budget"
    );
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes)?;
    super::shared_string_append::require_known_processing_instructions(&bytes)?;
    let mut reader = Reader::<64>::new(&bytes)?;
    let mut namespace = Namespaces::default();
    let mut root = false;
    let mut result = BTreeMap::new();
    while let Some(tag) = reader.next()? {
        namespace.observe(tag)?;
        if tag.kind == Kind::End {
            continue;
        }
        ensure!(
            namespace.element(tag.name)?.as_deref() == Some(PACKAGE_REL),
            "Foreign object relationship namespace"
        );
        let mut attrs = BTreeMap::new();
        for attribute in Attributes::new(tag.attrs) {
            let (key, value) = attribute?;
            if key == b"xmlns" || key.starts_with(b"xmlns:") {
                continue;
            }
            let key = std::str::from_utf8(key)?.to_owned();
            ensure!(
                attrs.insert(key, decode_attr(value)?).is_none(),
                "Duplicate object relationship attribute"
            );
        }
        if tag.depth == 0 {
            ensure!(
                !root && tag.local() == b"Relationships" && attrs.is_empty(),
                "Unknown object relationship root"
            );
            root = true;
            continue;
        }
        ensure!(
            root && tag.depth == 1 && tag.local() == b"Relationship",
            "Unknown object relationship element"
        );
        ensure!(
            attrs
                .keys()
                .all(|key| matches!(key.as_str(), "Id" | "Type" | "Target" | "TargetMode")),
            "Unknown object relationship attribute"
        );
        let id = attrs
            .remove("Id")
            .context("Object relationship ID missing")?;
        let kind = attrs
            .remove("Type")
            .context("Object relationship type missing")?;
        let target = attrs
            .remove("Target")
            .context("Object relationship target missing")?;
        let mode = attrs.remove("TargetMode");
        ensure!(
            mode.as_deref()
                .is_none_or(|mode| matches!(mode, "Internal" | "External")),
            "Unknown object relationship target mode"
        );
        let external = mode.as_deref() == Some("External");
        let target = if external {
            target
        } else {
            resolve_part_target(part, &target)?
        };
        ensure!(
            result
                .insert(
                    id.clone(),
                    Relationship {
                        id,
                        kind,
                        target,
                        external
                    }
                )
                .is_none(),
            "Duplicate object relationship ID"
        );
    }
    ensure!(root, "Object relationship root missing");
    Ok(result.into_values().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Write, path::PathBuf};

    fn package(parts: &[(&str, &[u8])]) -> Result<PathBuf> {
        let path = std::env::temp_dir().join(format!("object-deps-{}.xlsx", uuid::Uuid::new_v4()));
        let mut archive = zip::ZipWriter::new(File::create(&path)?);
        for (name, bytes) in parts {
            archive.start_file(*name, zip::write::FileOptions::default())?;
            archive.write_all(bytes)?;
        }
        if !parts.iter().any(|(name, _)| *name == "xl/worksheets/sheet1.xml") {
            archive.start_file("xl/worksheets/sheet1.xml", zip::write::FileOptions::default())?;
            archive.write_all(br#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><drawing r:id="d"/></worksheet>"#)?;
        }
        archive.finish()?;
        Ok(path)
    }

    fn observed(parts: &[(&str, &[u8])]) -> Result<Dependencies> {
        let path = package(parts)?;
        let result = read(
            &mut ZipArchive::new(File::open(&path)?)?,
            "xl/worksheets/sheet1.xml",
        );
        std::fs::remove_file(path)?;
        result
    }

    const SHEET_RELS: &[u8] = br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="d" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/drawing" Target="../drawings/drawing1.xml"/></Relationships>"#;
    const DRAWING_RELS: &[u8] = br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="i" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/image1.jpg"/></Relationships>"#;

    #[test]
    fn unreferenced_missing_drawing_is_ignored_but_referenced_missing_drawing_fails() -> Result<()> {
        let empty = br#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"/>"#;
        let orphan = [
            ("xl/worksheets/sheet1.xml", empty.as_slice()),
            ("xl/worksheets/_rels/sheet1.xml.rels", SHEET_RELS),
        ];
        assert_eq!(observed(&orphan)?, Dependencies::default());
        assert!(observed(&[("xl/worksheets/_rels/sheet1.xml.rels", SHEET_RELS)]).is_err());
        Ok(())
    }

    #[test]
    fn relationship_prefix_aliases_and_nested_references_are_resolved() -> Result<()> {
        let worksheet = br#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><wrapper xmlns:link="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><drawing link:id="d"/></wrapper></worksheet>"#;
        assert!(observed(&[
            ("xl/worksheets/sheet1.xml", worksheet.as_slice()),
            ("xl/worksheets/_rels/sheet1.xml.rels", SHEET_RELS),
        ]).is_err());
        Ok(())
    }

    #[test]
    fn shared_cell_cache_does_not_hide_changed_picture_payloads() -> Result<()> {
        use super::super::{
            content_bounds::ContentBounds, layout_candidates, snapshot_cache::Snapshots,
        };

        let workbook =
            br#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"
            xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
            <sheets><sheet name="Data" sheetId="1" r:id="sheet"/></sheets></workbook>"#;
        let workbook_relationships = br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
            <Relationship Id="sheet" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet"
                Target="worksheets/sheet1.xml"/></Relationships>"#;
        let worksheet =
            br#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"
            xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
            <sheetData><row r="1"><c r="A1"><v>7</v></c></row></sheetData>
            <drawing r:id="d"/></worksheet>"#;
        let drawing = br#"<xdr:wsDr xmlns:xdr="http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing"
            xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"
            xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
            <xdr:oneCellAnchor>
                <xdr:from><xdr:col>0</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>0</xdr:row><xdr:rowOff>0</xdr:rowOff></xdr:from>
                <xdr:ext cx="127000" cy="127000"/>
                <xdr:pic><xdr:blipFill><a:blip r:embed="i"/></xdr:blipFill></xdr:pic>
                <xdr:clientData/>
            </xdr:oneCellAnchor></xdr:wsDr>"#;
        let picture_workbook = |image: &[u8]| {
            package(&[
                ("xl/workbook.xml", workbook.as_slice()),
                (
                    "xl/_rels/workbook.xml.rels",
                    workbook_relationships.as_slice(),
                ),
                ("xl/worksheets/sheet1.xml", worksheet.as_slice()),
                ("xl/worksheets/_rels/sheet1.xml.rels", SHEET_RELS),
                ("xl/drawings/drawing1.xml", drawing.as_slice()),
                ("xl/drawings/_rels/drawing1.xml.rels", DRAWING_RELS),
                ("xl/media/image1.jpg", image),
            ])
        };
        // These are synthetic binary payloads: this checks planning, not rendering.
        let original = picture_workbook(b"first synthetic picture")?;
        let transformed = picture_workbook(b"changed synthetic picture")?;
        let scratch = std::env::temp_dir().join(format!("object-cache-{}", uuid::Uuid::new_v4()));
        let mut snapshots = Snapshots::new(scratch.clone());
        let before = snapshots.read(&original)?;
        let after = snapshots.read(&transformed)?;

        assert_eq!(snapshots.statistics().reused_cell_streams, 1);
        assert!(before.changes(&after)?.iter().any(|change| {
            change.sheet == "Data" && change.location == "drawing-package-dependencies"
        }));
        let mut content = ContentBounds::default();
        content.include(&before);
        content.include(&after);
        let mut selected = BTreeSet::new();
        layout_candidates::select_with_shared_string_append(
            &before,
            &after,
            &content,
            &mut selected,
            &BTreeSet::from(["Data".into()]),
        )?;
        assert!(!selected.is_empty());

        drop((before, after, snapshots));
        std::fs::remove_dir(scratch)?;
        std::fs::remove_file(original)?;
        std::fs::remove_file(transformed)?;
        Ok(())
    }

    #[test]
    fn binary_image_change_is_detected_without_any_xml_change() -> Result<()> {
        let parts = [
            ("xl/worksheets/_rels/sheet1.xml.rels", SHEET_RELS),
            ("xl/drawings/drawing1.xml", b"same drawing XML".as_slice()),
            ("xl/drawings/_rels/drawing1.xml.rels", DRAWING_RELS),
            ("xl/media/image1.jpg", b"binary picture one".as_slice()),
            ("xl/media/unrelated.jpg", b"unrelated".as_slice()),
        ];
        let before = observed(&parts)?;
        let mut changed = parts;
        changed[3].1 = b"binary picture two";
        let after = observed(&changed)?;
        assert_ne!(before, after);
        assert_eq!(
            before
                .parts
                .iter()
                .filter(|(name, hash)| after.parts.get(*name) != Some(*hash))
                .map(|(name, _)| name.as_str())
                .collect::<Vec<_>>(),
            ["xl/media/image1.jpg"]
        );
        changed = parts;
        changed[4].1 = b"changed unrelated picture";
        assert_eq!(before, observed(&changed)?);
        Ok(())
    }

    #[test]
    fn external_picture_is_recorded_without_fetching_and_missing_internal_part_fails() -> Result<()>
    {
        let external = String::from_utf8(DRAWING_RELS.to_vec())?.replace(
            "Target=\"../media/image1.jpg\"",
            "Target=\"https://example.invalid/picture.jpg\" TargetMode=\"External\"",
        );
        let parts = [
            ("xl/worksheets/_rels/sheet1.xml.rels", SHEET_RELS),
            ("xl/drawings/drawing1.xml", b"same drawing XML".as_slice()),
            ("xl/drawings/_rels/drawing1.xml.rels", external.as_bytes()),
        ];
        assert!(observed(&parts)?.external_graphics);
        let mut internal = parts;
        internal[2].1 = DRAWING_RELS;
        assert!(observed(&internal).is_err());
        Ok(())
    }

    #[test]
    fn duplicate_relevant_media_is_rejected_but_unrelated_duplicates_are_not_dependencies(
    ) -> Result<()> {
        let parts = [
            ("xl/worksheets/_rels/sheet1.xml.rels", SHEET_RELS),
            ("xl/drawings/drawing1.xml", b"drawing".as_slice()),
            ("xl/drawings/_rels/drawing1.xml.rels", DRAWING_RELS),
            ("xl/media/image1.jpg", b"first image".as_slice()),
            ("xl/media/image1.jpg", b"second image".as_slice()),
        ];
        let path = package(&parts)?;
        let error = read(
            &mut ZipArchive::new(File::open(&path)?)?,
            "xl/worksheets/sheet1.xml",
        )
        .unwrap_err();
        assert!(format!("{error:#}").contains("Ambiguous object dependency part"));
        std::fs::remove_file(path)?;
        let mut unrelated = parts.to_vec();
        unrelated[4] = ("unrelated.bin", b"first unrelated");
        unrelated.push(("unrelated.bin", b"second unrelated"));
        assert!(observed(&unrelated).is_ok());
        Ok(())
    }

    #[test]
    fn unknown_worksheet_relationships_stay_in_the_dependency_graph() -> Result<()> {
        let unknown = String::from_utf8(SHEET_RELS.to_vec())?.replace(
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships/drawing",
            "urn:future-visual-representation",
        );
        let parts = [
            ("xl/worksheets/_rels/sheet1.xml.rels", unknown.as_bytes()),
            (
                "xl/drawings/drawing1.xml",
                b"future representation".as_slice(),
            ),
        ];
        assert!(observed(&parts)?
            .parts
            .contains_key("xl/drawings/drawing1.xml"));
        Ok(())
    }

    #[test]
    fn dependency_queue_is_bounded_before_traversal() {
        let relationships: Vec<_> = (0..=MAX_PARTS)
            .map(|index| Relationship {
                id: index.to_string(),
                kind: format!("{OFFICE_REL}image"),
                target: format!("xl/media/{index}.jpg"),
                external: false,
            })
            .collect();
        let mut queue = VecDeque::new();
        assert!(enqueue(&relationships, 0, &mut queue, &mut Dependencies::default()).is_err());
        assert_eq!(queue.len(), MAX_PARTS);
    }

    #[test]
    fn binary_payload_hashing_keeps_invalid_utf8_and_rejects_size_mismatches() -> Result<()> {
        let bytes = [0u8, 255, 128, 1];
        assert_eq!(hash_bounded_part(bytes.as_slice(), 4, 4)?, digest(&bytes));
        assert!(hash_bounded_part(bytes.as_slice(), 3, 4).is_err());
        assert!(hash_bounded_part(bytes.as_slice(), 5, 5).is_err());
        Ok(())
    }

    #[test]
    fn oversized_header_is_rejected_before_reading_the_payload() {
        struct MustNotRead;
        impl Read for MustNotRead {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                panic!("Oversized part must fail before reading payload");
            }
        }
        assert!(hash_bounded_part(MustNotRead, MAX_BYTES + 1, MAX_BYTES).is_err());
    }
}

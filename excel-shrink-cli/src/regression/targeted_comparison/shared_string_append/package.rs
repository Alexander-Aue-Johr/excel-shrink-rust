//! Prove shared catalogue/style facts while preserving worksheet-local obligations.
//!
//! An accepted package is not permission to skip captures. Each selected worksheet
//! still needs a closed non-cell consumer proof, and all independent layout,
//! conditional-formatting, chart and changed-cell decisions remain applicable.

use super::super::{chart_dependencies, style_identity::StyleIdentity};
use super::{references, table::Table};
use crate::regression::{
    office_plan::{decode_attr, resolve_part_target},
    xml_views::{Attributes, Kind, Reader},
};
use anyhow::{ensure, Context, Result};
use std::{collections::BTreeSet, fs::File, io::Read, path::Path};
use zip::ZipArchive;

const MAX_PART_BYTES: u64 = 32 * 1024 * 1024;
const MAX_PACKAGE_BYTES: u64 = 512 * 1024 * 1024;
const PACKAGE_REL: &[u8] = b"http://schemas.openxmlformats.org/package/2006/relationships";
const OFFICE_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/";

#[derive(Debug)]
pub(super) struct SharedState {
    pub before_layout_context: String,
    pub after_layout_context: String,
    pub before_entries: usize,
    pub after_entries: usize,
    pub appended_entries: usize,
    pub references: u64,
    pub worksheets: BTreeSet<String>,
}

#[derive(Debug, PartialEq, Eq, serde::Serialize)]
pub(super) struct DrawingFacts {
    pub part: Option<String>,
    pub static_shapes: u64,
}

/// Local object closure is separate from unchanged package/global facts.
pub(super) fn inspect_worksheet_consumers(path: &Path, sheet: &str) -> Result<DrawingFacts> {
    let mut package = Package::open(path)?;
    ensure!(
        numbered(sheet, "xl/worksheets/sheet", ".xml"),
        "Nonordinary worksheet part"
    );
    let drawing_id = super::worksheet::inspect(&package.load(sheet)?)?;
    let (directory, file) = sheet
        .rsplit_once('/')
        .context("Worksheet directory missing")?;
    let relationships = format!("{directory}/_rels/{file}.rels");
    let mut drawing_part = None;
    if package.names.contains(&relationships) {
        let bytes = package.load(&relationships)?;
        validate_relationships(&relationships, &bytes, &package.names)?;
        let mut reader = Reader::<16>::new(&bytes)?;
        while let Some(tag) = reader.next()? {
            if tag.kind == Kind::End || tag.depth != 1 {
                continue;
            }
            let kind = decode_attr(tag.attr(b"Type")?.context("Relationship type missing")?)?;
            if kind == format!("{OFFICE_REL}printerSettings") {
                continue;
            }
            ensure!(
                kind == format!("{OFFICE_REL}drawing"),
                "Worksheet retains an unclosed object family"
            );
            let id = decode_attr(
                tag.attr(b"Id")?
                    .context("Drawing relationship ID missing")?,
            )?;
            ensure!(
                drawing_id.as_ref() == Some(&id) && drawing_part.is_none(),
                "Worksheet drawing ID does not have one exact owner"
            );
            let target = decode_attr(tag.attr(b"Target")?.context("Drawing target missing")?)?;
            drawing_part = Some(resolve_part_target(sheet, &target)?);
        }
    }
    ensure!(
        drawing_id.is_some() == drawing_part.is_some(),
        "Unbound worksheet drawing"
    );
    let mut static_shapes = 0;
    if let Some(part) = &drawing_part {
        let (directory, file) = part.rsplit_once('/').context("Drawing directory missing")?;
        let relationships = format!("{directory}/_rels/{file}.rels");
        ensure!(
            !package.names.contains(&relationships),
            "Static drawing has relationships"
        );
        static_shapes = super::static_drawing::inspect(&package.load(part)?)?;
    }
    Ok(DrawingFacts {
        part: drawing_part,
        static_shapes,
    })
}

pub(super) fn inspect(before: &Path, after: &Path) -> Result<SharedState> {
    let mut before = Package::open(before)?;
    let mut after = Package::open(after)?;
    ensure!(
        before.names == after.names,
        "Shared-string package membership changed"
    );
    let a = before.load("xl/sharedStrings.xml")?;
    let b = after.load("xl/sharedStrings.xml")?;
    let a = Table::read(&a)?;
    let b = Table::read(&b)?;
    let appended_entries = a.appended_plain_entries(&b)?;
    let before_entries = a.len();
    let after_entries = b.len();
    ensure!(
        a.references == b.references,
        "Shared-string reference count changed"
    );
    let expected_references = a.references;
    let a = StyleIdentity::read(&before.load("xl/styles.xml")?)?;
    let b = StyleIdentity::read(&after.load("xl/styles.xml")?)?;
    ensure!(
        a.conditional_context == b.conditional_context,
        "Global stylesheet context changed"
    );
    let before_layout_context = before.layout_context(&a)?;
    let after_layout_context = after.layout_context(&b)?;

    let mut worksheets = BTreeSet::new();
    let mut reference_counts = [0_u64; 2];
    for name in before.names.clone() {
        ensure!(
            known_part(&name),
            "Unknown shared-string package consumer: {name}"
        );
        if numbered(&name, "xl/worksheets/sheet", ".xml") {
            for (lane, package, entries) in [
                (0, &mut before, before_entries),
                (1, &mut after, after_entries),
            ] {
                let bytes = package.load(&name)?;
                reference_counts[lane] +=
                    references::inspect(bytes.as_slice(), entries)?.shared_cells;
            }
            worksheets.insert(name);
            continue;
        }
        if matches!(name.as_str(), "xl/sharedStrings.xml" | "xl/styles.xml") {
            continue;
        }
        let a = before.load(&name)?;
        let b = after.load(&name)?;
        match name.as_str() {
            "docProps/core.xml" => {}
            "xl/calcChain.xml" => {
                validate_chain(&a)?;
                validate_chain(&b)?;
            }
            "xl/workbook.xml" => ensure!(
                chart_dependencies::workbook_identity(&a)?
                    == chart_dependencies::workbook_identity(&b)?,
                "Workbook dependency context changed"
            ),
            _ => {
                ensure!(a == b, "Shared package dependency changed: {name}");
                if name.ends_with(".rels") {
                    validate_relationships(&name, &a, &before.names)?;
                }
            }
        }
    }
    ensure!(
        !worksheets.is_empty(),
        "No ordinary worksheets in shared-string package"
    );
    ensure!(
        reference_counts == [expected_references; 2],
        "Shared-string count disagrees with worksheet references"
    );
    Ok(SharedState {
        before_layout_context,
        after_layout_context,
        before_entries,
        after_entries,
        appended_entries,
        references: expected_references,
        worksheets,
    })
}

struct Package {
    archive: ZipArchive<File>,
    names: BTreeSet<String>,
    remaining: u64,
}

impl Package {
    fn layout_context(&mut self, styles: &StyleIdentity) -> Result<String> {
        let size = self.archive.by_name("xl/sharedStrings.xml")?.size();
        ensure!(
            size <= self.remaining,
            "Shared context reread exceeds package budget"
        );
        self.remaining -= size;
        Ok(super::super::xml_changes::read_value_context(&mut self.archive, styles)?.1)
    }

    fn open(path: &Path) -> Result<Self> {
        let archive = ZipArchive::new(File::open(path)?)?;
        let names: BTreeSet<_> = archive.file_names().map(str::to_owned).collect();
        ensure!(names.len() == archive.len(), "Duplicate package member");
        Ok(Self {
            archive,
            names,
            remaining: MAX_PACKAGE_BYTES,
        })
    }

    fn load(&mut self, name: &str) -> Result<Vec<u8>> {
        let part = self.archive.by_name(name)?;
        ensure!(
            part.size() <= MAX_PART_BYTES && part.size() <= self.remaining,
            "Shared-string package inspection budget exceeded"
        );
        let declared_size = part.size();
        let mut bytes = Vec::new();
        part.take(MAX_PART_BYTES + 1).read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() as u64 == declared_size,
            "Package member size mismatch"
        );
        self.remaining -= declared_size;
        if name.ends_with(".xml") || name.ends_with(".rels") || name.ends_with(".vml") {
            super::require_known_processing_instructions(&bytes)?;
        }
        Ok(bytes)
    }
}

fn numbered(name: &str, prefix: &str, suffix: &str) -> bool {
    name.strip_prefix(prefix)
        .and_then(|tail| tail.strip_suffix(suffix))
        .is_some_and(|index| !index.is_empty() && index.bytes().all(|byte| byte.is_ascii_digit()))
}

fn known_part(name: &str) -> bool {
    matches!(
        name,
        "[Content_Types].xml"
            | "_rels/.rels"
            | "docProps/core.xml"
            | "docProps/app.xml"
            | "xl/workbook.xml"
            | "xl/_rels/workbook.xml.rels"
            | "xl/styles.xml"
            | "xl/sharedStrings.xml"
            | "xl/calcChain.xml"
    ) || [
        ("xl/worksheets/sheet", ".xml"),
        ("xl/worksheets/_rels/sheet", ".xml.rels"),
        ("xl/drawings/drawing", ".xml"),
        ("xl/drawings/vmlDrawing", ".vml"),
        ("xl/comments", ".xml"),
        ("xl/ctrlProps/ctrlProp", ".xml"),
        ("xl/printerSettings/printerSettings", ".bin"),
        ("xl/theme/theme", ".xml"),
    ]
    .iter()
    .any(|(prefix, suffix)| numbered(name, prefix, suffix))
}

fn relationship_owner(name: &str) -> Result<String> {
    if name == "_rels/.rels" {
        return Ok(String::new());
    }
    let (directory, tail) = name
        .split_once("/_rels/")
        .context("Invalid relationship location")?;
    let file = tail
        .strip_suffix(".rels")
        .context("Invalid relationship suffix")?;
    ensure!(!file.contains('/'), "Nested relationship member");
    Ok(format!("{directory}/{file}"))
}

fn validate_relationships(name: &str, bytes: &[u8], members: &BTreeSet<String>) -> Result<()> {
    let owner = relationship_owner(name)?;
    ensure!(
        owner.is_empty() || members.contains(&owner),
        "Relationship owner missing"
    );
    let mut reader = Reader::<16>::new(bytes)?;
    let mut seen = BTreeSet::new();
    let mut root = false;
    while let Some(tag) = reader.next()? {
        if tag.kind == Kind::End {
            continue;
        }
        if tag.depth == 0 {
            ensure!(
                !root && tag.name == b"Relationships" && tag.attr(b"xmlns")? == Some(PACKAGE_REL),
                "Unknown relationship root"
            );
            root = true;
        } else {
            ensure!(
                root && tag.depth == 1 && tag.name == b"Relationship" && tag.kind == Kind::Empty,
                "Unknown relationship child"
            );
        }
        let mut keys = BTreeSet::new();
        for attribute in Attributes::new(tag.attrs) {
            let (key, value) = attribute?;
            ensure!(keys.insert(key), "Duplicate relationship attribute");
            if tag.depth == 0 {
                ensure!(
                    key == b"xmlns" && value == PACKAGE_REL,
                    "Unknown relationship root attribute"
                );
            } else {
                ensure!(
                    matches!(key, b"Id" | b"Type" | b"Target"),
                    "Unknown or external relationship attribute"
                );
            }
        }
        if tag.depth == 0 {
            continue;
        }
        let id = decode_attr(tag.attr(b"Id")?.context("Relationship ID required")?)?;
        ensure!(
            !id.is_empty() && seen.insert(id),
            "Ambiguous relationship ID"
        );
        let kind = decode_attr(tag.attr(b"Type")?.context("Relationship type required")?)?;
        let target = decode_attr(
            tag.attr(b"Target")?
                .context("Relationship target required")?,
        )?;
        let target = resolve_part_target(&owner, &target)?;
        ensure!(
            members.contains(&target) && relationship_kind_matches(&owner, &kind, &target),
            "Unknown relationship target/type/owner"
        );
    }
    ensure!(root, "Missing relationship root");
    Ok(())
}

fn relationship_kind_matches(owner: &str, kind: &str, target: &str) -> bool {
    if owner.is_empty() {
        return (kind == format!("{OFFICE_REL}officeDocument") && target == "xl/workbook.xml")
            || (kind == format!("{OFFICE_REL}extended-properties") && target == "docProps/app.xml")
            || (kind == "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties"
                && target == "docProps/core.xml");
    }
    let Some(kind) = kind.strip_prefix(OFFICE_REL) else {
        return false;
    };
    if owner == "xl/workbook.xml" {
        return match kind {
            "worksheet" => numbered(target, "xl/worksheets/sheet", ".xml"),
            "theme" => numbered(target, "xl/theme/theme", ".xml"),
            "styles" => target == "xl/styles.xml",
            "sharedStrings" => target == "xl/sharedStrings.xml",
            "calcChain" => target == "xl/calcChain.xml",
            _ => false,
        };
    }
    if !numbered(owner, "xl/worksheets/sheet", ".xml") {
        return false;
    }
    match kind {
        "drawing" => numbered(target, "xl/drawings/drawing", ".xml"),
        "vmlDrawing" => numbered(target, "xl/drawings/vmlDrawing", ".vml"),
        "comments" => numbered(target, "xl/comments", ".xml"),
        "ctrlProp" => numbered(target, "xl/ctrlProps/ctrlProp", ".xml"),
        "printerSettings" => numbered(target, "xl/printerSettings/printerSettings", ".bin"),
        _ => false,
    }
}

fn validate_chain(bytes: &[u8]) -> Result<()> {
    let mut reader = Reader::<8>::new(bytes)?;
    let mut root = false;
    while let Some(tag) = reader.next()? {
        if tag.kind == Kind::End {
            continue;
        }
        ensure!(
            (tag.depth == 0 && !root && tag.name == b"calcChain")
                || (tag.depth == 1 && root && tag.name == b"c" && tag.kind == Kind::Empty),
            "Unknown calculation-chain consumer"
        );
        if tag.depth == 0 {
            ensure!(
                tag.attr(b"xmlns")?
                    == Some(b"http://schemas.openxmlformats.org/spreadsheetml/2006/main"),
                "Unknown calculation-chain namespace"
            );
            root = true;
        }
        let mut seen = BTreeSet::new();
        for attribute in Attributes::new(tag.attrs) {
            let (key, _) = attribute?;
            ensure!(
                seen.insert(key)
                    && if tag.depth == 0 {
                        key == b"xmlns"
                    } else {
                        matches!(key, b"r" | b"i" | b"l" | b"s" | b"t" | b"a")
                    },
                "Unknown calculation-chain attribute"
            );
        }
    }
    ensure!(root, "Missing calculation-chain root");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_drawing_ownership_rejects_mismatched_ids_links_and_hidden_relationships() -> Result<()>
    {
        use std::{collections::BTreeMap, io::Write};
        let worksheet = r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheetData/><drawing r:id="d1"/></worksheet>"#;
        let relationships = format!(
            r#"<Relationships xmlns="{}"><Relationship Id="d1" Type="{OFFICE_REL}drawing" Target="../drawings/drawing1.xml"/></Relationships>"#,
            std::str::from_utf8(PACKAGE_REL)?
        );
        let drawing = r#"<wsDr xmlns="http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing"><twoCellAnchor><sp macro="" textlink=""/></twoCellAnchor></wsDr>"#;
        let base: BTreeMap<_, _> = [
            ("xl/worksheets/sheet1.xml", worksheet.to_owned()),
            ("xl/worksheets/_rels/sheet1.xml.rels", relationships),
            ("xl/drawings/drawing1.xml", drawing.to_owned()),
        ]
        .into();
        let root =
            std::env::temp_dir().join(format!("sst-object-ownership-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&root)?;
        let mutations = [
            ("xl/worksheets/sheet1.xml", "r:id=\"d1\"", "r:id=\"other\""),
            (
                "xl/worksheets/sheet1.xml",
                "<sheetData/>",
                "<sheetData/><legacyDrawing r:id=\"v1\"/>",
            ),
            (
                "xl/worksheets/_rels/sheet1.xml.rels",
                "Id=\"d1\"",
                "Id=\"other\"",
            ),
            (
                "xl/worksheets/_rels/sheet1.xml.rels",
                "drawing1.xml",
                "drawing2.xml",
            ),
            (
                "xl/worksheets/_rels/sheet1.xml.rels",
                "Target=",
                "TargetMode=\"External\" Target=",
            ),
            (
                "xl/worksheets/_rels/sheet1.xml.rels",
                "relationships/drawing",
                "relationships/chart",
            ),
            (
                "xl/drawings/drawing1.xml",
                "textlink=\"\"",
                "textlink=\"Sheet1!A1\"",
            ),
            ("xl/drawings/drawing1.xml", "macro=\"\"", "macro=\"Run\""),
        ];
        // After the payload mutations, add an unclosed relationship part, then
        // run the unchanged positive control.
        for index in 0..=mutations.len() + 1 {
            let mut parts = base.clone();
            if index < mutations.len() {
                let (part, from, to) = mutations[index];
                ensure!(parts[part].contains(from), "Fixture mutation did not match");
                parts.insert(part, parts[part].replace(from, to));
            } else if index == mutations.len() {
                parts.insert(
                    "xl/drawings/_rels/drawing1.xml.rels",
                    "<Relationships/>".into(),
                );
            }
            let path = root.join(format!("case-{index}.xlsx"));
            let mut archive = zip::ZipWriter::new(File::create(&path)?);
            for (name, bytes) in parts {
                archive.start_file(name, zip::write::FileOptions::default())?;
                archive.write_all(bytes.as_bytes())?;
            }
            archive.finish()?;
            let result = inspect_worksheet_consumers(&path, "xl/worksheets/sheet1.xml");
            if index == mutations.len() + 1 {
                assert_eq!(result?.static_shapes, 1);
            } else {
                assert!(result.is_err(), "Mutation {index} unexpectedly qualified");
            }
        }
        Ok(())
    }

    #[test]
    fn package_member_scope_excludes_active_unknown_and_aliased_parts() {
        for name in [
            "xl/worksheets/sheet1.xml",
            "xl/drawings/drawing26.xml",
            "xl/ctrlProps/ctrlProp1.xml",
        ] {
            assert!(known_part(name), "{name}");
        }
        for name in [
            "xl/vbaProject.bin",
            "xl/activeX/activeX1.bin",
            "xl/externalLinks/externalLink1.xml",
            "xl/embeddings/object1.bin",
            "xl/charts/chart1.xml",
            "xl/drawings/_rels/drawing1.xml.rels",
            "xl/worksheets/sheet1.xml/extra",
            "xl/worksheets/sheet.xml",
            "xl/worksheets/sheet-1.xml",
            "xl/worksheets/../unknown.xml",
            "xl/worksheets/sheet1.XML",
        ] {
            assert!(!known_part(name), "{name}");
        }
    }

    #[test]
    fn relationship_scope_requires_exact_owner_type_target_and_closed_metadata() -> Result<()> {
        let members = [
            "xl/workbook.xml",
            "xl/worksheets/sheet1.xml",
            "xl/drawings/drawing1.xml",
        ]
        .map(str::to_owned)
        .into();
        let xml = format!(
            r#"<Relationships xmlns="{}"><Relationship Id="r1" Type="{OFFICE_REL}drawing" Target="../drawings/drawing1.xml"/></Relationships>"#,
            std::str::from_utf8(PACKAGE_REL)?
        );
        let name = "xl/worksheets/_rels/sheet1.xml.rels";
        validate_relationships(name, xml.as_bytes(), &members)?;
        for candidate in [
            xml.replace("Type=", "TargetMode=\"External\" Type="),
            xml.replace("Type=", "unknown=\"1\" Type="),
            xml.replace("Id=\"r1\"", "Id=\"r1\" Id=\"r2\""),
            xml.replace("../drawings/drawing1.xml", "../drawings/drawing2.xml"),
            xml.replace("../drawings/drawing1.xml", "../../../escape.xml"),
            xml.replace("relationships/drawing", "relationships/worksheet"),
            xml.replace("<Relationship Id", "<foreign Id"),
            xml.replace("<Relationship Id", "<Relationship xmlns=\"foreign\" Id"),
        ] {
            assert!(
                validate_relationships(name, candidate.as_bytes(), &members).is_err(),
                "{candidate}"
            );
        }
        assert!(
            validate_relationships("xl/_rels/workbook.xml.rels", xml.as_bytes(), &members).is_err()
        );
        Ok(())
    }

    #[test]
    fn calculation_chain_cannot_hide_unknown_consumers() -> Result<()> {
        let xml = r#"<calcChain xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><c r="A1" i="1"/></calcChain>"#;
        validate_chain(xml.as_bytes())?;
        for candidate in [
            xml.replace("<c r", "<c textlink=\"A1\" r"),
            xml.replace("<c r", "<c xmlns=\"foreign\" r"),
            xml.replace("<c r=\"A1\" i=\"1\"/>", "<extLst/>"),
        ] {
            assert!(validate_chain(candidate.as_bytes()).is_err(), "{candidate}");
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires hash-bound saved native inputs supplied by the experiment runner"]
    fn recorded_pair_has_closed_shared_package_facts() -> Result<()> {
        let before = std::env::var("DELTASIEVE_SST_APPEND_REAL_BEFORE")?;
        let after = std::env::var("DELTASIEVE_SST_APPEND_REAL_AFTER")?;
        let proof = inspect(Path::new(&before), Path::new(&after))?;
        assert_eq!((proof.before_entries, proof.after_entries), (1513, 1514));
        assert_eq!(proof.appended_entries, 1);
        assert_eq!(proof.references, 3873);
        assert_eq!(proof.worksheets.len(), 34);
        Ok(())
    }

    #[test]
    #[ignore = "requires hash-bound saved native inputs supplied by the experiment runner"]
    fn recorded_local_objects_close_only_the_same_32_ordinary_sheets() -> Result<()> {
        let before = std::env::var("DELTASIEVE_SST_APPEND_REAL_BEFORE")?;
        let after = std::env::var("DELTASIEVE_SST_APPEND_REAL_AFTER")?;
        let shared = inspect(Path::new(&before), Path::new(&after))?;
        let mut qualified = 0;
        let mut rejected = Vec::new();
        for sheet in shared.worksheets {
            let a = inspect_worksheet_consumers(Path::new(&before), &sheet);
            let b = inspect_worksheet_consumers(Path::new(&after), &sheet);
            match (a, b) {
                (Ok(a), Ok(b)) => {
                    assert_eq!(a, b);
                    qualified += 1;
                }
                (Err(_), Err(_)) => rejected.push(sheet),
                _ => anyhow::bail!("One-sided worksheet closure"),
            }
        }
        assert_eq!(qualified, 32);
        assert_eq!(
            rejected,
            ["xl/worksheets/sheet3.xml", "xl/worksheets/sheet7.xml"]
        );
        Ok(())
    }
}

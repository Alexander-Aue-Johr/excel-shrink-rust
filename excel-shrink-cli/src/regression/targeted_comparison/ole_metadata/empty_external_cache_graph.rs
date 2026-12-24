//! Close stored empty-cache references without fetching or authorizing their targets.
//! Object templates, inert macro-label correspondence and native bounds require
//! separate checks. A successful graph read is not a package or capture waiver.
use super::{
    attributes, empty_external_cache, mixed_static_package::relationships,
    namespaces::Namespaces, package_parts, Relationship,
};
use crate::regression::{
    office_plan::resolve_part_target,
    streaming_xml::{self, Event},
    xml_views::{Kind, Reader},
};
use anyhow::{ensure, Context, Result};
use serde::Serialize;
use std::{collections::BTreeSet, fs::File, io::Read};
use zip::ZipArchive;

const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const OFFICE_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PACKAGE_REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const WORKBOOK: &str = "xl/workbook.xml";

#[derive(Debug, Serialize)]
pub(super) struct Graph {
    pub books: Vec<Book>,
    pub parts: BTreeSet<String>,
}

#[derive(Debug, Serialize)]
pub(super) struct Book {
    pub external_index: u32,
    pub workbook_relationship: String,
    pub cache_part: String,
    pub external_target: String,
    pub cache: empty_external_cache::Cache,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Edge {
    owner: String,
    id: String,
    kind: String,
    target: String,
    external: bool,
}

impl Edge {
    fn new(owner: &str, id: &str, relation: &Relationship) -> Self {
        Self {
            owner: owner.into(), id: id.into(), kind: relation.kind.clone(),
            target: relation.target.clone(), external: relation.external,
        }
    }
}

pub(super) fn read(archive: &mut ZipArchive<File>) -> Result<Graph> {
    let names = package_parts::canonical_names(archive)?;
    let actual: BTreeSet<_> = names.iter()
        .filter(|name| name.to_ascii_lowercase().starts_with("xl/externallinks/"))
        .cloned().collect();
    ensure!(actual.len() <= 64, "External cache part budget exceeded");
    let ids = workbook_references(&read_part(archive, WORKBOOK, 4 * 1024 * 1024)?)?;
    let links = relationships(archive, WORKBOOK)?;
    let mut books = Vec::new();
    let mut expected_parts = BTreeSet::new();
    let mut allowed_edges = BTreeSet::new();
    for (offset, id) in ids.iter().enumerate() {
        let link = links.get(id).context("External workbook reference is unresolved")?;
        ensure!(internal(link, "externalLink"), "Unknown external workbook relationship role");
        ensure!(link.target.starts_with("xl/externalLinks/") && link.target.ends_with(".xml"),
            "Unknown external cache part path");
        let relation_part = relationship_part(&link.target)?;
        ensure!(expected_parts.insert(link.target.clone())
            && expected_parts.insert(relation_part), "Aliased external workbook caches");
        let cache = empty_external_cache::read(&read_part(archive, &link.target, 64 * 1024)?)?;
        let outgoing = relationships(archive, &link.target)?;
        ensure!(outgoing.len() == 1, "Additional or missing external cache relationship");
        let target = outgoing.get(&cache.relationship_id)
            .context("External cache path reference is unresolved")?;
        ensure!(target.external && target.element_namespace.as_deref() == Some(PACKAGE_REL)
            && target.kind == format!("{OFFICE_REL}/externalLinkPath"),
            "Unknown external cache path relationship");
        ensure!(!target.target.is_empty() && target.target.len() <= 4096
            && !target.target.chars().any(char::is_control), "Invalid stored external path");
        allowed_edges.insert(Edge::new(WORKBOOK, id, link));
        allowed_edges.insert(Edge::new(&link.target, &cache.relationship_id, target));
        books.push(Book {
            external_index: offset as u32 + 1,
            workbook_relationship: id.clone(), cache_part: link.target.clone(),
            external_target: target.target.clone(), cache,
        });
    }
    ensure!(expected_parts == actual, "Orphan or missing external cache part");
    require_isolated_edges(archive, &names, &allowed_edges)?;
    Ok(Graph { books, parts: actual })
}

fn workbook_references(bytes: &[u8]) -> Result<Vec<String>> {
    super::super::shared_string_append::require_known_processing_instructions(bytes)?;
    let mut namespace = Namespaces::default();
    let mut root = false;
    let mut container = false;
    let mut inside = false;
    let mut ids = Vec::new();
    let mut unique = BTreeSet::new();
    let mut tokens = 0;
    streaming_xml::scan(bytes, |event| {
        match event {
            Event::Tag(tag) => {
                tokens += 1;
                ensure!(tokens <= 65_536, "Workbook reference inspection exceeds token budget");
                namespace.observe(tag)?;
                if tag.kind == Kind::End {
                    if tag.local() == b"externalReferences" {
                        ensure!(inside && tag.depth == 1, "Unbalanced external references");
                        inside = false;
                    }
                    return Ok(());
                }
                if tag.depth == 0 {
                    ensure!(!root && tag.local() == b"workbook"
                        && namespace.element(tag.name)?.as_deref() == Some(MAIN),
                        "Unknown workbook reference root");
                    root = true;
                }
                if tag.local() == b"externalReferences" {
                    ensure!(!container && tag.depth == 1 && tag.kind == Kind::Start
                        && namespace.element(tag.name)?.as_deref() == Some(MAIN),
                        "Unknown external reference catalogue");
                    ensure!(attributes(tag.attrs)?.is_empty(), "Unknown reference catalogue attributes");
                    container = true;
                    inside = true;
                } else if tag.local() == b"externalReference" || inside {
                    ensure!(inside && tag.depth == 2 && tag.local() == b"externalReference"
                        && tag.kind == Kind::Empty
                        && namespace.element(tag.name)?.as_deref() == Some(MAIN)
                        && namespace.element(b"r:id")?.as_deref() == Some(OFFICE_REL),
                        "Unknown external workbook reference");
                    let attrs = attributes(tag.attrs)?;
                    ensure!(attrs.len() == 1, "Unknown external reference attributes");
                    let id = attrs.get("r:id").context("External reference ID missing")?;
                    ensure!(!id.is_empty() && id.len() <= 128 && ids.len() < 32
                        && unique.insert(id.clone()), "Ambiguous or excessive external references");
                    ids.push(id.clone());
                }
            }
            Event::Text(text) if inside => ensure!(text.iter().all(u8::is_ascii_whitespace),
                "Unexpected external reference text"),
            Event::Cdata(_) if inside => anyhow::bail!("Unsupported external reference CDATA"),
            _ => {}
        }
        Ok(())
    })?;
    ensure!(root && !inside, "Incomplete workbook reference catalogue");
    Ok(ids)
}

fn internal(link: &Relationship, kind: &str) -> bool {
    !link.external && link.element_namespace.as_deref() == Some(PACKAGE_REL)
        && link.kind == format!("{OFFICE_REL}/{kind}")
}

fn relationship_part(part: &str) -> Result<String> {
    let (directory, file) = part.rsplit_once('/').context("Cache directory missing")?;
    Ok(format!("{directory}/_rels/{file}.rels"))
}

fn read_part(archive: &mut ZipArchive<File>, part: &str, budget: u64) -> Result<Vec<u8>> {
    let mut entry = archive.by_name(part)?;
    ensure!(entry.size() <= budget, "External cache graph part exceeds byte budget");
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn require_isolated_edges(
    archive: &mut ZipArchive<File>, names: &[String], allowed: &BTreeSet<Edge>,
) -> Result<()> {
    let parts: Vec<_> = names.iter().filter(|name| name.ends_with(".rels")).collect();
    ensure!(parts.len() <= 256, "External graph relationship-part budget exceeded");
    let mut total_bytes = 0;
    for part in parts {
        total_bytes += archive.by_name(part)?.size();
        ensure!(total_bytes <= 8 * 1024 * 1024, "External graph relationship byte budget exceeded");
        let edges = if part == "_rels/.rels" {
            root_edges(&read_part(archive, part, 64 * 1024)?)?
        } else {
            let (directory, file) = part.rsplit_once("/_rels/")
                .context("Unknown relationship-part layout")?;
            let owner = format!("{directory}/{}", file.strip_suffix(".rels").unwrap());
            relationships(archive, &owner)?.iter()
                .map(|(id, relation)| Edge::new(&owner, id, relation)).collect()
        };
        for edge in edges {
            let touches_cache = edge.owner.to_ascii_lowercase().starts_with("xl/externallinks/")
                || (!edge.external && edge.target.to_ascii_lowercase().starts_with("xl/externallinks/"))
                || edge.kind == format!("{OFFICE_REL}/externalLink")
                || edge.kind == format!("{OFFICE_REL}/externalLinkPath");
            ensure!(!touches_cache || allowed.contains(&edge),
                "Unclosed incoming or outgoing external cache relationship");
        }
    }
    Ok(())
}

fn root_edges(bytes: &[u8]) -> Result<Vec<Edge>> {
    super::super::shared_string_append::require_known_processing_instructions(bytes)?;
    streaming_xml::scan(bytes, |event| {
        match event {
            Event::Text(text) => ensure!(text.iter().all(u8::is_ascii_whitespace),
                "Unexpected package relationship text"),
            Event::Cdata(_) => anyhow::bail!("Unsupported package relationship CDATA"),
            _ => {}
        }
        Ok(())
    })?;
    let mut reader = Reader::<16>::new(bytes)?;
    let mut namespace = Namespaces::default();
    let mut root = false;
    let mut ids = BTreeSet::new();
    let mut result = Vec::new();
    while let Some(tag) = reader.next()? {
        namespace.observe(tag)?;
        if tag.kind == Kind::End { continue; }
        ensure!(namespace.element(tag.name)?.as_deref() == Some(PACKAGE_REL),
            "Unknown package relationship namespace");
        let attrs: std::collections::BTreeMap<_, _> = attributes(tag.attrs)?.into_iter()
            .filter(|(name, _)| name != "xmlns" && !name.starts_with("xmlns:")).collect();
        if tag.depth == 0 {
            ensure!(!root && tag.local() == b"Relationships" && attrs.is_empty(),
                "Unknown package relationship root");
            root = true;
            continue;
        }
        ensure!(root && tag.depth == 1 && tag.local() == b"Relationship" && tag.kind == Kind::Empty
            && attrs.keys().all(|key| matches!(key.as_str(), "Id" | "Type" | "Target" | "TargetMode")),
            "Unknown package relationship record");
        let id = attrs.get("Id").context("Package relationship ID missing")?;
        ensure!(!id.is_empty() && ids.insert(id.clone()) && ids.len() <= 256,
            "Ambiguous or excessive package relationships");
        let kind = attrs.get("Type").context("Package relationship type missing")?;
        let target = attrs.get("Target").context("Package relationship target missing")?;
        let external = match attrs.get("TargetMode").map(String::as_str) {
            None | Some("Internal") => false,
            Some("External") => true,
            _ => anyhow::bail!("Unknown package relationship mode"),
        };
        result.push(Edge { owner: String::new(), id: id.clone(), kind: kind.clone(),
            target: if external { target.clone() } else { resolve_part_target("", target)? }, external });
    }
    ensure!(root, "Missing package relationship root");
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::BTreeMap, fs, io::Write};

    fn fixture_parts() -> BTreeMap<String, Vec<u8>> {
        let caches: [&[u8]; 3] = [
            include_bytes!("fixtures/power-east-empty-external-cache-1.xml"),
            include_bytes!("fixtures/power-east-empty-external-cache-2.xml"),
            include_bytes!("fixtures/power-east-empty-external-cache-3.xml"),
        ];
        let mut parts = BTreeMap::new();
        let mut references = String::new();
        let mut links = String::new();
        for (index, cache) in caches.into_iter().enumerate() {
            let number = index + 1;
            references.push_str(&format!(r#"<externalReference r:id="book{number}"/>"#));
            links.push_str(&format!(r#"<Relationship Id="book{number}" Type="{OFFICE_REL}/externalLink" Target="externalLinks/externalLink{number}.xml"/>"#));
            parts.insert(format!("xl/externalLinks/externalLink{number}.xml"), cache.to_vec());
            parts.insert(format!("xl/externalLinks/_rels/externalLink{number}.xml.rels"),
                format!(r#"<Relationships xmlns="{PACKAGE_REL}"><Relationship Id="rId1" Type="{OFFICE_REL}/externalLinkPath" Target="file:///not-accessed/book{number}.xls" TargetMode="External"/></Relationships>"#).into_bytes());
        }
        parts.insert(WORKBOOK.into(), format!(
            r#"<workbook xmlns="{MAIN}" xmlns:r="{OFFICE_REL}"><externalReferences>{references}</externalReferences></workbook>"#
        ).into_bytes());
        parts.insert("xl/_rels/workbook.xml.rels".into(),
            format!(r#"<Relationships xmlns="{PACKAGE_REL}">{links}</Relationships>"#).into_bytes());
        parts
    }

    fn inspect(parts: BTreeMap<String, Vec<u8>>) -> Result<Graph> {
        let root = std::env::temp_dir().join(format!("empty-external-graph-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root)?;
        let path = root.join("cache.xlsx");
        let mut writer = zip::ZipWriter::new(File::create(&path)?);
        for (name, bytes) in parts {
            writer.start_file(name, zip::write::FileOptions::default())?;
            writer.write_all(&bytes)?;
        }
        writer.finish()?;
        let result = {
            let mut archive = ZipArchive::new(File::open(&path)?)?;
            read(&mut archive)
        };
        ensure!(root.canonicalize()?.starts_with(std::env::temp_dir().canonicalize()?),
            "Test cleanup escaped its temporary directory");
        fs::remove_dir_all(root)?;
        result
    }

    fn replace(parts: &mut BTreeMap<String, Vec<u8>>, part: &str, before: &str, after: &str) {
        let original = String::from_utf8(parts[part].clone()).unwrap();
        let changed = original.replace(before, after);
        assert_ne!(original, changed, "Mutation did not match its graph fixture");
        parts.insert(part.into(), changed.into_bytes());
    }

    #[test]
    fn ordered_cache_indices_preserve_external_labels_without_opening_targets() -> Result<()> {
        let graph = inspect(fixture_parts())?;
        assert_eq!(graph.parts.len(), 6);
        assert_eq!(graph.books.len(), 3);
        assert_eq!(graph.books.iter().map(|book| book.external_index).collect::<Vec<_>>(), [1, 2, 3]);
        assert!(graph.books[1].cache.defined_names.contains("Button23_Click"));
        assert!(graph.books[2].cache.defined_names.contains("PublishPowerEastPL"));
        assert_eq!(graph.books[2].external_target, "file:///not-accessed/book3.xls");
        Ok(())
    }

    #[test]
    fn orphan_alias_external_mode_and_cross_owner_links_remain_rejected() {
        for mutation in 0..12 {
            let mut parts = fixture_parts();
            match mutation {
                0 => { parts.remove("xl/externalLinks/externalLink1.xml"); }
                1 => { parts.remove("xl/externalLinks/_rels/externalLink1.xml.rels"); }
                2 => { parts.insert("xl/externalLinks/orphan.xml".into(), b"<unknown/>".to_vec()); }
                3 => replace(&mut parts, "xl/_rels/workbook.xml.rels", "/externalLink\"", "/hyperlink\""),
                4 => replace(&mut parts, WORKBOOK, "r:id=\"book2\"", "r:id=\"book1\""),
                5 => replace(&mut parts, WORKBOOK, "r:id=\"book3\"", "r:id=\"missing\""),
                6 => replace(&mut parts, "xl/externalLinks/_rels/externalLink1.xml.rels", "TargetMode=\"External\"", "TargetMode=\"Internal\""),
                7 => replace(&mut parts, "xl/externalLinks/externalLink3.xml", "name=\"PublishPowerEastPL\"", "name=\"PublishPowerEastPL\" refersTo=\"A1\""),
                8 => {
                    parts.insert("xl/worksheets/_rels/sheet1.xml.rels".into(), format!(
                        r#"<Relationships xmlns="{PACKAGE_REL}"><Relationship Id="unexpected" Type="{OFFICE_REL}/image" Target="../externalLinks/externalLink1.xml"/></Relationships>"#
                    ).into_bytes());
                }
                9 => replace(&mut parts, "xl/externalLinks/_rels/externalLink1.xml.rels", "</Relationships>",
                    &format!(r#"<Relationship Id="extra" Type="{OFFICE_REL}/externalLinkPath" Target="file:///not-accessed/extra.xls" TargetMode="External"/></Relationships>"#)),
                10 => {
                    parts.insert("_rels/.rels".into(), format!(
                        r#"<Relationships xmlns="{PACKAGE_REL}"><Relationship Id="root" Type="{OFFICE_REL}/image" Target="xl/./externalLinks/externalLink1.xml"/></Relationships>"#
                    ).into_bytes());
                }
                _ => replace(&mut parts, "xl/_rels/workbook.xml.rels", "externalLink2.xml", "externalLink1.xml"),
            }
            assert!(inspect(parts).is_err(), "Accepted mutation {mutation}");
        }
    }

    #[test]
    #[ignore = "Requires hash-bound EMPTY_EXTERNAL_GRAPH_PLAN and EMPTY_EXTERNAL_GRAPH_OUTPUT"]
    fn actual_power_east_cache_graphs_keep_all_indices_and_parts() -> Result<()> {
        let plan: serde_json::Value = serde_json::from_slice(
            &fs::read(std::env::var("EMPTY_EXTERNAL_GRAPH_PLAN")?)?)?;
        let mut observations = Vec::new();
        for state in plan["records"].as_array().context("Cache graph states missing")? {
            let path = std::path::Path::new(state["source"].as_str().context("Source missing")?);
            ensure!(deltasieve_engine::reuse::file_sha256(path)? == state["sha256"], "Source changed");
            let mut archive = ZipArchive::new(File::open(path)?)?;
            let graph = read(&mut archive)?;
            assert_eq!(graph.books.len(), 3);
            assert_eq!(graph.parts.len(), 6);
            assert!(graph.books[1].cache.defined_names.contains("Button23_Click"));
            assert!(graph.books[2].cache.defined_names.contains("PublishPowerEastPL"));
            observations.push(serde_json::json!({"source_sha256": state["sha256"],
                "lane": state["lane"], "graph": graph, "capture_permission_granted": false}));
        }
        assert_eq!(observations.len(), 4);
        fs::write(std::env::var("EMPTY_EXTERNAL_GRAPH_OUTPUT")?, serde_json::to_vec_pretty(&observations)?)?;
        Ok(())
    }
}

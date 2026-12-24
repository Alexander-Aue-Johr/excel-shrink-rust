//! Recognize only the three retained SharePoint document-metadata templates.
//! This is not a general Custom XML waiver. Worksheet object/binding closure,
//! active-part checks and native coverage remain the caller's responsibility.
use super::{mixed_static_package::relationships, Relationship};
use anyhow::{ensure, Context, Result};
use std::{collections::BTreeSet, fs::File, io::Read};
use zip::ZipArchive;

const PACKAGE_REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const OFFICE_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const KNOWN: &[(&[u8], &[u8])] = &[
    (
        include_bytes!("fixtures/sharepoint-properties.xml"),
        include_bytes!("fixtures/sharepoint-properties-props.xml"),
    ),
    (
        include_bytes!("fixtures/sharepoint-forms.xml"),
        include_bytes!("fixtures/sharepoint-forms-props.xml"),
    ),
    (
        include_bytes!("fixtures/sharepoint-schema.xml"),
        include_bytes!("fixtures/sharepoint-schema-props.xml"),
    ),
];

type Edge = (String, String, String, String);

pub(super) fn read(archive: &mut ZipArchive<File>) -> Result<BTreeSet<String>> {
    let names: Vec<_> = archive.file_names().map(str::to_owned).collect();
    let actual: BTreeSet<_> = names
        .iter()
        .filter(|name| name.to_ascii_lowercase().starts_with("customxml/"))
        .cloned()
        .collect();
    ensure!(
        actual.len()
            == names
                .iter()
                .filter(|name| name.to_ascii_lowercase().starts_with("customxml/"))
                .count(),
        "Duplicate Custom XML part names"
    );
    if actual.is_empty() {
        return Ok(actual);
    }
    ensure!(
        actual.len() == 9 && actual.iter().all(|name| name.starts_with("customXml/")),
        "Unknown SharePoint metadata part set"
    );
    ensure!(
        !names
            .iter()
            .any(|name| name.eq_ignore_ascii_case("xl/xmlMaps.xml")),
        "Custom XML maps remain outside the passive metadata family"
    );
    let workbook_links = relationships(archive, "xl/workbook.xml")?;
    let mut allowed = BTreeSet::new();
    let mut expected = BTreeSet::new();
    let mut templates = BTreeSet::new();
    for (id, relation) in workbook_links
        .iter()
        .filter(|(_, relation)| relation.kind == format!("{OFFICE_REL}/customXml"))
    {
        require_internal(relation, "customXml")?;
        ensure!(
            actual.contains(&relation.target),
            "Metadata item target missing"
        );
        let part = &relation.target;
        let data = read_part(archive, part)?;
        let properties = relationships(archive, part)?;
        ensure!(
            properties.len() == 1,
            "Additional or missing metadata item relationship"
        );
        let (property_id, property) = properties.iter().next().unwrap();
        require_internal(property, "customXmlProps")?;
        ensure!(
            actual.contains(&property.target),
            "Metadata property target missing"
        );
        ensure!(
            relationships(archive, &property.target)?.is_empty(),
            "Metadata properties have relationships"
        );
        let property_bytes = read_part(archive, &property.target)?;
        ensure!(
            templates.insert(template_index(&data, &property_bytes)?),
            "Duplicate logical metadata store"
        );
        ensure!(
            expected.insert(part.clone())
                && expected.insert(property.target.clone())
                && expected.insert(relationship_part(part)?),
            "Aliased metadata parts"
        );
        allowed.insert(edge("xl/workbook.xml", id, relation));
        allowed.insert(edge(part, property_id, property));
    }
    ensure!(
        templates.len() == 3 && expected == actual,
        "Incomplete or additional SharePoint metadata"
    );
    require_isolated_relationships(archive, &names, &allowed)?;
    Ok(actual)
}

fn template_index(data: &[u8], properties: &[u8]) -> Result<usize> {
    KNOWN
        .iter()
        .position(|(known_data, known_properties)| {
            data == *known_data && properties == *known_properties
        })
        .context("Unknown SharePoint metadata payload or datastore properties")
}

fn require_internal(relation: &Relationship, kind: &str) -> Result<()> {
    ensure!(
        !relation.external
            && relation.element_namespace.as_deref() == Some(PACKAGE_REL)
            && relation.kind == format!("{OFFICE_REL}/{kind}"),
        "External or unknown metadata relationship"
    );
    Ok(())
}

fn edge(owner: &str, id: &str, relation: &Relationship) -> Edge {
    (
        owner.into(),
        id.into(),
        relation.kind.clone(),
        relation.target.clone(),
    )
}

fn relationship_part(part: &str) -> Result<String> {
    let (directory, file) = part
        .rsplit_once('/')
        .context("Metadata item directory missing")?;
    Ok(format!("{directory}/_rels/{file}.rels"))
}

fn read_part(archive: &mut ZipArchive<File>, part: &str) -> Result<Vec<u8>> {
    let mut entry = archive.by_name(part)?;
    ensure!(
        entry.size() <= 64 * 1024,
        "SharePoint metadata part exceeds byte budget"
    );
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn require_isolated_relationships(
    archive: &mut ZipArchive<File>,
    names: &[String],
    allowed: &BTreeSet<Edge>,
) -> Result<()> {
    let parts: Vec<_> = names
        .iter()
        .filter(|name| name.ends_with(".rels"))
        .collect();
    ensure!(
        parts.len() <= 256,
        "Metadata relationship-part budget exceeded"
    );
    let mut bytes = 0;
    for part in parts {
        bytes += archive.by_name(part)?.size();
        ensure!(
            bytes <= 8 * 1024 * 1024,
            "Metadata relationship byte budget exceeded"
        );
        if part == "_rels/.rels" {
            let root = read_part(archive, part)?;
            ensure!(
                !String::from_utf8_lossy(&root)
                    .to_ascii_lowercase()
                    .contains("customxml"),
                "Package-root Custom XML references remain unqualified"
            );
            continue;
        }
        let (directory, file) = part
            .rsplit_once("/_rels/")
            .context("Unknown relationship-part layout")?;
        let owner = format!("{directory}/{}", file.strip_suffix(".rels").unwrap());
        for (id, relation) in relationships(archive, &owner)? {
            if relation
                .target
                .to_ascii_lowercase()
                .starts_with("customxml/")
                || relation.kind.ends_with("/customXml")
                || relation.kind.ends_with("/customXmlProps")
            {
                ensure!(
                    !relation.external && allowed.contains(&edge(&owner, &id, &relation)),
                    "Unclosed incoming or outgoing Custom XML relationship"
                );
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::BTreeMap, fs, io::Write};

    fn fixture_parts(order: [usize; 3]) -> BTreeMap<String, Vec<u8>> {
        let mut parts = BTreeMap::new();
        let mut links = String::new();
        for (index, template) in order.into_iter().enumerate() {
            let number = index + 1;
            parts.insert(
                format!("customXml/item{number}.xml"),
                KNOWN[template].0.to_vec(),
            );
            parts.insert(
                format!("customXml/itemProps{number}.xml"),
                KNOWN[template].1.to_vec(),
            );
            parts.insert(format!("customXml/_rels/item{number}.xml.rels"), format!(
                r#"<Relationships xmlns="{PACKAGE_REL}"><Relationship Id="props" Type="{OFFICE_REL}/customXmlProps" Target="itemProps{number}.xml"/></Relationships>"#).into_bytes());
            links.push_str(&format!(r#"<Relationship Id="item{number}" Type="{OFFICE_REL}/customXml" Target="../customXml/item{number}.xml"/>"#));
        }
        parts.insert("xl/workbook.xml".into(), b"<workbook/>".to_vec());
        parts.insert(
            "xl/_rels/workbook.xml.rels".into(),
            format!(r#"<Relationships xmlns="{PACKAGE_REL}">{links}</Relationships>"#).into_bytes(),
        );
        parts
    }

    fn inspect_fixture(parts: BTreeMap<String, Vec<u8>>) -> Result<BTreeSet<String>> {
        let root =
            std::env::temp_dir().join(format!("sharepoint-metadata-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root)?;
        let path = root.join("metadata.xlsx");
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
        fs::remove_dir_all(root)?;
        result
    }

    #[test]
    fn complete_known_stores_allow_path_permutations() -> Result<()> {
        assert_eq!(inspect_fixture(fixture_parts([0, 1, 2]))?.len(), 9);
        assert_eq!(inspect_fixture(fixture_parts([2, 1, 0]))?.len(), 9);
        Ok(())
    }

    #[test]
    fn mutations_missing_parts_external_links_and_extra_bindings_reject() {
        for mutation in 0..7 {
            let mut parts = fixture_parts([0, 1, 2]);
            match mutation {
                0 => {
                    parts.remove("customXml/itemProps1.xml");
                }
                1 => {
                    parts.insert("customXml/extra.xml".into(), b"<unknown/>".to_vec());
                }
                2 => {
                    parts.insert("xl/xmlMaps.xml".into(), b"<maps/>".to_vec());
                }
                3 => {
                    let name = "customXml/_rels/item1.xml.rels";
                    let xml = String::from_utf8(parts[name].clone())
                        .unwrap()
                        .replace("Target=", "TargetMode=\"External\" Target=");
                    parts.insert(name.into(), xml.into_bytes());
                }
                4 => {
                    parts.insert("xl/worksheets/_rels/sheet1.xml.rels".into(), format!(
                        r#"<Relationships xmlns="{PACKAGE_REL}"><Relationship Id="extra" Type="{OFFICE_REL}/image" Target="../../customXml/item1.xml"/></Relationships>"#).into_bytes());
                }
                5 => {
                    parts.insert("customXml/itemProps1.xml".into(), KNOWN[1].1.to_vec());
                }
                6 => {
                    parts.get_mut("customXml/item1.xml").unwrap().push(b' ');
                }
                _ => unreachable!(),
            }
            assert!(
                inspect_fixture(parts).is_err(),
                "Accepted mutation {mutation}"
            );
        }
        assert!(inspect_fixture(fixture_parts([0, 0, 2])).is_err());
    }

    #[test]
    #[ignore = "Requires hash-bound SHAREPOINT_OR and SHAREPOINT_SDR retained packages"]
    fn retained_custom_metadata_graph() -> Result<()> {
        for lane in ["OR", "SDR"] {
            let path = std::path::PathBuf::from(std::env::var(format!("SHAREPOINT_{lane}"))?);
            ensure!(
                deltasieve_engine::reuse::file_sha256(&path)?
                    == std::env::var(format!("SHAREPOINT_{lane}_SHA256"))?,
                "Retained SharePoint package changed"
            );
            let mut archive = ZipArchive::new(File::open(&path)?)?;
            assert_eq!(read(&mut archive)?.len(), 9);
        }
        Ok(())
    }

    #[test]
    fn exact_metadata_templates_are_identified_by_payload_pair_not_filename() -> Result<()> {
        for (index, (data, properties)) in KNOWN.iter().enumerate() {
            assert_eq!(template_index(data, properties)?, index);
            let mut altered = data.to_vec();
            altered.push(b' ');
            assert!(template_index(&altered, properties).is_err());
            assert!(template_index(data, KNOWN[(index + 1) % KNOWN.len()].1).is_err());
        }
        Ok(())
    }
}

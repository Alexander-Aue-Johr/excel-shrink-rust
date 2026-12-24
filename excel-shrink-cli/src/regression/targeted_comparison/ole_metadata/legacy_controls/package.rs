//! Close every package role before native control/ink containment is considered.
use super::metadata;
use crate::regression::{
    office_plan::formula_worksheet_parts,
    targeted_comparison::ole_metadata::{
        chart_frames, form_buttons::read_selection_controls, mixed_static_package::relationships,
        package_parts, passive_sharepoint_metadata, Relationship,
    },
};
use anyhow::{ensure, Context, Result};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::Read,
    path::Path,
};
use zip::ZipArchive;

const PACKAGE_REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const OFFICE_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

#[derive(Debug, Serialize)]
pub(in crate::regression::targeted_comparison) struct Chart {
    pub shape_id: u32,
    pub name: String,
    pub part: String,
    pub border_outset_points: f64,
}

#[derive(Debug, Serialize)]
pub(in crate::regression::targeted_comparison) struct Package {
    pub worksheet_part: String,
    pub drawing_part: String,
    pub legacy_part: String,
    pub property_parts: BTreeMap<String, String>,
    pub custom_metadata_parts: BTreeSet<String>,
    pub metadata: metadata::Metadata,
    pub charts: Vec<Chart>,
}

pub(in crate::regression::targeted_comparison) fn read(
    path: &Path,
    sheet: &str,
) -> Result<Package> {
    let mut archive = ZipArchive::new(File::open(path)?)?;
    let names = package_parts::canonical_names(&mut archive)?;
    let custom_metadata_parts = passive_sharepoint_metadata::read(&mut archive)?;
    package_parts::require_passive(&names, &custom_metadata_parts)?;
    let names: BTreeSet<_> = names.into_iter().collect();
    let sheets: Vec<_> = formula_worksheet_parts(&mut archive)?
        .into_iter()
        .filter_map(|(name, part)| (name == sheet).then_some(part))
        .collect();
    ensure!(
        sheets.len() == 1,
        "Missing or ambiguous selection-control worksheet"
    );
    let worksheet_part = sheets.into_iter().next().unwrap();
    let worksheet = read_part(&mut archive, &worksheet_part, 32 * 1024 * 1024)?;
    let controls = read_selection_controls(&worksheet)?;
    let links = relationships(&mut archive, &worksheet_part)?;
    let drawing_part = require_relation(&links, &controls.drawing_relationship, "drawing")?
        .target
        .clone();
    let legacy_part = require_relation(&links, &controls.legacy_relationship, "vmlDrawing")?
        .target
        .clone();
    let mut roles = BTreeSet::from([
        controls.drawing_relationship.clone(),
        controls.legacy_relationship.clone(),
    ]);
    ensure!(
        roles.len() == 2 && drawing_part != legacy_part,
        "Selection drawing roles alias"
    );
    let mut property_parts = BTreeMap::new();
    let mut properties = BTreeMap::new();
    let mut targets = BTreeSet::from([drawing_part.clone(), legacy_part.clone()]);
    for control in &controls.controls {
        ensure!(
            roles.insert(control.relationship_id.clone()),
            "Selection-control relationship roles alias"
        );
        let link = require_relation(&links, &control.relationship_id, "ctrlProp")?;
        ensure!(
            link.target.starts_with("xl/ctrlProps/")
                && link.target.ends_with(".xml")
                && targets.insert(link.target.clone()),
            "Unknown or aliased control-property part"
        );
        ensure!(
            relationships(&mut archive, &link.target)?.is_empty(),
            "Control properties have attachments"
        );
        properties.insert(
            control.relationship_id.clone(),
            read_part(&mut archive, &link.target, 64 * 1024)?,
        );
        property_parts.insert(control.relationship_id.clone(), link.target.clone());
    }
    for (id, relation) in &links {
        if roles.contains(id) {
            continue;
        }
        require_internal(relation, "printerSettings")?;
        ensure!(
            relation.target.starts_with("xl/printerSettings/") && relation.target.ends_with(".bin"),
            "Additional selection worksheet relationship"
        );
        ensure!(
            archive.by_name(&relation.target)?.size() <= 2 * 1024 * 1024,
            "Printer settings exceed byte budget"
        );
        ensure!(
            relationships(&mut archive, &relation.target)?.is_empty(),
            "Printer settings have attachments"
        );
    }
    ensure!(
        relationships(&mut archive, &legacy_part)?.is_empty(),
        "Control VML has attachments"
    );
    let vml = read_part(&mut archive, &legacy_part, 1024 * 1024)?;
    let drawing = read_part(&mut archive, &drawing_part, 1024 * 1024)?;
    let metadata = metadata::read(&worksheet, &vml, &drawing, &properties)?;
    let chart_links = relationships(&mut archive, &drawing_part)?;
    let mut used = BTreeSet::new();
    let mut chart_targets = BTreeSet::new();
    let mut charts = Vec::new();
    for object in metadata
        .drawing_anchors
        .iter()
        .flat_map(|anchor| &anchor.objects)
    {
        let Some(id) = &object.chart_relationship else {
            continue;
        };
        ensure!(
            used.insert(id.clone()),
            "Chart relationship reused by multiple frames"
        );
        let link = require_relation(&chart_links, id, "chart")?;
        ensure!(
            link.target.starts_with("xl/charts/")
                && link.target.ends_with(".xml")
                && chart_targets.insert(link.target.clone()),
            "Unknown or aliased chart part"
        );
        let border_outset_points = chart_frames::require_bounded_solid_surface(&read_part(
            &mut archive,
            &link.target,
            1024 * 1024,
        )?)?;
        chart_frames::require_style_attachments(&mut archive, &link.target, &names)?;
        charts.push(Chart {
            shape_id: object.shape_id,
            name: object.name.clone(),
            part: link.target.clone(),
            border_outset_points,
        });
    }
    ensure!(
        used.len() == chart_links.len() && chart_links.keys().all(|id| used.contains(id)),
        "Unmatched drawing relationships"
    );
    Ok(Package {
        worksheet_part,
        drawing_part,
        legacy_part,
        property_parts,
        custom_metadata_parts,
        metadata,
        charts,
    })
}

fn require_internal(relation: &Relationship, kind: &str) -> Result<()> {
    ensure!(
        !relation.external
            && relation.element_namespace.as_deref() == Some(PACKAGE_REL)
            && relation.kind == format!("{OFFICE_REL}/{kind}"),
        "External or unknown selection relationship"
    );
    Ok(())
}

fn require_relation<'a>(
    links: &'a BTreeMap<String, Relationship>,
    id: &str,
    kind: &str,
) -> Result<&'a Relationship> {
    let link = links
        .get(id)
        .context("Missing selection package relationship")?;
    require_internal(link, kind)?;
    Ok(link)
}

fn read_part(archive: &mut ZipArchive<File>, part: &str, budget: u64) -> Result<Vec<u8>> {
    let mut entry = archive.by_name(part)?;
    ensure!(
        entry.size() <= budget,
        "Selection metadata part exceeds byte budget"
    );
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes)?;
    super::super::super::shared_string_append::require_known_processing_instructions(&bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, io::Write};

    fn relationship_name(part: &str) -> String {
        let (directory, file) = part.rsplit_once('/').unwrap();
        format!("{directory}/_rels/{file}.rels")
    }

    fn replace_bytes(bytes: Vec<u8>, before: &str, after: &str) -> Result<Vec<u8>> {
        let text = String::from_utf8(bytes)?;
        ensure!(
            text.contains(before),
            "Package counterexample did not change its source"
        );
        Ok(text.replace(before, after).into_bytes())
    }

    fn write_mutated_package(
        source: &Path,
        destination: &Path,
        package: &Package,
        mutation: &str,
    ) -> Result<()> {
        let sheet_links = relationship_name(&package.worksheet_part);
        let drawing_links = relationship_name(&package.drawing_part);
        let properties: Vec<_> = package.property_parts.values().collect();
        let mut archive = ZipArchive::new(File::open(source)?)?;
        let mut writer = zip::ZipWriter::new(File::create(destination)?);
        let options =
            zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index)?;
            let name = entry.name().to_owned();
            if mutation == "missing_property" && name == *properties[0] {
                continue;
            }
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes)?;
            if name == sheet_links && mutation == "external_drawing" {
                let target = format!(
                    "Target=\"../{}\"",
                    package.drawing_part.strip_prefix("xl/").unwrap()
                );
                bytes =
                    replace_bytes(bytes, &target, &format!("TargetMode=\"External\" {target}"))?;
            }
            if name == sheet_links && mutation == "aliased_property" {
                let before = format!(
                    "Target=\"../{}\"",
                    properties[1].strip_prefix("xl/").unwrap()
                );
                let after = format!(
                    "Target=\"../{}\"",
                    properties[0].strip_prefix("xl/").unwrap()
                );
                bytes = replace_bytes(bytes, &before, &after)?;
            }
            if name == drawing_links && mutation == "extra_drawing_link" {
                let extra = format!(
                    r#"<Relationship Id="unmatched" Type="{OFFICE_REL}/chart" Target="../charts/missing.xml"/></Relationships>"#
                );
                bytes = replace_bytes(bytes, "</Relationships>", &extra)?;
            }
            if name == drawing_links && mutation == "external_chart" {
                let target = format!(
                    "Target=\"../{}\"",
                    package.charts[0].part.strip_prefix("xl/").unwrap()
                );
                bytes =
                    replace_bytes(bytes, &target, &format!("TargetMode=\"External\" {target}"))?;
            }
            writer.start_file(name, options)?;
            writer.write_all(&bytes)?;
        }
        let extra = match mutation {
            "extra_vml_link" => Some((relationship_name(&package.legacy_part), format!(
                r#"<Relationships xmlns="{PACKAGE_REL}"><Relationship Id="extra" Type="{OFFICE_REL}/image" Target="../media/missing.png"/></Relationships>"#).into_bytes())),
            "unknown_custom" => Some(("customXml/unexpected.xml".into(), b"<unknown/>".to_vec())),
            "active_vba" => Some(("xl/vbaProject.bin".into(), vec![0])),
            "case_alias" => Some(("XL/WORKBOOK.XML".into(), b"<workbook/>".to_vec())),
            _ => None,
        };
        if let Some((name, bytes)) = extra {
            writer.start_file(name, options)?;
            writer.write_all(&bytes)?;
        }
        writer.finish()?;
        Ok(())
    }

    #[test]
    #[ignore = "Requires hash-bound SELECTION_OR retained package"]
    fn actual_package_mutations_do_not_cross_the_closed_family() -> Result<()> {
        let source = std::path::PathBuf::from(std::env::var("SELECTION_OR")?);
        let expected = std::env::var("SELECTION_OR_SHA256")?;
        ensure!(
            deltasieve_engine::reuse::file_sha256(&source)? == expected,
            "Package source changed"
        );
        let package = read(&source, "By Country")?;
        let root = std::env::temp_dir().join(format!(
            "selection-package-controls-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir(&root)?;
        for mutation in [
            "missing_property",
            "external_drawing",
            "aliased_property",
            "extra_drawing_link",
            "external_chart",
            "extra_vml_link",
            "unknown_custom",
            "active_vba",
            "case_alias",
        ] {
            let path = root.join(format!("{mutation}.xlsx"));
            write_mutated_package(&source, &path, &package, mutation)?;
            assert!(read(&path, "By Country").is_err(), "Accepted {mutation}");
        }
        ensure!(
            deltasieve_engine::reuse::file_sha256(&source)? == expected,
            "Package source changed"
        );
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    #[ignore = "Requires hash-bound SELECTION_OR/SDR packages and SELECTION_PACKAGE_OUTPUT"]
    fn actual_dashboard_packages_close_all_representations() -> Result<()> {
        let mut observations = Vec::new();
        for lane in ["OR", "SDR"] {
            let path = std::path::PathBuf::from(std::env::var(format!("SELECTION_{lane}"))?);
            ensure!(
                deltasieve_engine::reuse::file_sha256(&path)?
                    == std::env::var(format!("SELECTION_{lane}_SHA256"))?,
                "Retained dashboard package changed"
            );
            let package = read(&path, "By Country")?;
            assert_eq!(package.metadata.controls.len(), 18);
            assert_eq!(package.metadata.drawing_anchors.len(), 18);
            assert_eq!(package.charts.len(), 7);
            assert_eq!(package.custom_metadata_parts.len(), 9);
            observations.push(serde_json::json!({"lane": lane, "package": package}));
        }
        std::fs::write(
            std::env::var("SELECTION_PACKAGE_OUTPUT")?,
            serde_json::to_vec_pretty(&observations)?,
        )?;
        Ok(())
    }
}

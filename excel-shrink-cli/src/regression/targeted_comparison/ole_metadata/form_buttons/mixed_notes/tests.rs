use super::*;
use std::{
    fs,
    io::{Read, Write},
    path::PathBuf,
};

fn load(archive: &mut ZipArchive<File>, part: &str) -> Result<Vec<u8>> {
    let mut entry = archive.by_name(part)?;
    ensure!(
        entry.size() <= 2 * 1024 * 1024,
        "Test metadata part exceeds budget"
    );
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn changed(bytes: &[u8], before: &str, after: &str) -> Result<Vec<u8>> {
    let text = std::str::from_utf8(bytes)?;
    let result = text.replacen(before, after, 1);
    ensure!(
        result != text,
        "Negative control did not mutate input: {before}"
    );
    Ok(result.into_bytes())
}

fn rewrite(
    source: &Path,
    destination: &Path,
    mut edits: BTreeMap<String, Option<Vec<u8>>>,
) -> Result<()> {
    let mut source = ZipArchive::new(File::open(source)?)?;
    let mut output = zip::ZipWriter::new(File::create(destination)?);
    ensure!(
        source.len() <= 1000,
        "Test package part count exceeds budget"
    );
    let mut total = 0;
    for index in 0..source.len() {
        let mut entry = source.by_index(index)?;
        total += entry.size();
        ensure!(
            total <= 64 * 1024 * 1024,
            "Test package exceeds byte budget"
        );
        if let Some(replacement) = edits.remove(entry.name()) {
            if let Some(bytes) = replacement {
                output.start_file(entry.name(), zip::write::FileOptions::default())?;
                output.write_all(&bytes)?;
            }
        } else {
            output.start_file(entry.name(), zip::write::FileOptions::default())?;
            std::io::copy(&mut entry, &mut output)?;
        }
    }
    for (name, replacement) in edits {
        let bytes = replacement.context("Cannot remove nonexistent test part")?;
        output.start_file(name, zip::write::FileOptions::default())?;
        output.write_all(&bytes)?;
    }
    output.finish()?;
    Ok(())
}

#[test]
#[ignore = "Requires hash-bound POWER_EAST_CONTROL_PLAN and POWER_EAST_MIXED_PACKAGE_OUTPUT"]
fn actual_mixed_packages_close_all_representations_and_reject_mutations() -> Result<()> {
    let plan: serde_json::Value =
        serde_json::from_slice(&fs::read(std::env::var("POWER_EAST_CONTROL_PLAN")?)?)?;
    let records = plan["records"]
        .as_array()
        .context("Actual inventory missing")?;
    ensure!(records.len() == 4, "Expected four actual saved states");
    let mut observations = Vec::new();
    for (index, record) in records.iter().enumerate() {
        let path = PathBuf::from(record["source"].as_str().context("Actual source missing")?);
        let expected = record["sha256"].as_str().context("Actual SHA missing")?;
        ensure!(
            deltasieve_engine::reuse::file_sha256(&path)? == expected,
            "Actual source changed"
        );
        let sheet = record["sheet"]
            .as_str()
            .context("Actual worksheet missing")?;
        let package = read(&path, sheet)?;
        ensure!(
            package.buttons.len() == 2 && package.notes.len() == if index < 2 { 18 } else { 16 },
            "Lost actual buttons or notes"
        );
        observations.push(
            serde_json::json!({"source_sha256": expected, "sheet": sheet, "package": package}),
        );
    }
    let record = &records[0];
    let source = PathBuf::from(record["source"].as_str().unwrap());
    let sheet = record["sheet"].as_str().unwrap();
    let part = record["part"].as_str().unwrap();
    let mut archive = ZipArchive::new(File::open(&source)?)?;
    let relations = relationships(&mut archive, part)?;
    let comment_part = relations
        .values()
        .find(|relation| package::internal(relation, "comments"))
        .context("Comment part missing")?
        .target
        .clone();
    let property_part = relations
        .values()
        .find(|relation| package::internal(relation, "ctrlProp"))
        .context("Control property missing")?
        .target
        .clone();
    let comments = load(&mut archive, &comment_part)?;
    let properties = load(&mut archive, &property_part)?;
    let vml = load(&mut archive, "xl/drawings/vmlDrawing1.vml")?;
    let worksheet = load(&mut archive, part)?;
    let mut reader = crate::regression::xml_views::Reader::<32>::new(&comments)?;
    let mut first_ref = None;
    while let Some(tag) = reader.next()? {
        if tag.local() == b"comment" && tag.kind != crate::regression::xml_views::Kind::End {
            first_ref = Some(
                std::str::from_utf8(tag.attr(b"ref")?.context("Comment reference missing")?)?
                    .to_owned(),
            );
            break;
        }
    }
    let first_ref = first_ref.context("No actual comment reference")?;
    let comment_owner = Path::new(&comment_part);
    let comment_rels = format!(
        "{}/_rels/{}.rels",
        comment_owner
            .parent()
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/"),
        comment_owner.file_name().unwrap().to_string_lossy()
    );
    let outgoing = br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="unclosed" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="https://invalid.example/never-fetched" TargetMode="External"/></Relationships>"#.to_vec();
    let mutations = vec![
        ("missing-comments", comment_part.clone(), None),
        (
            "wrong-comment-anchor",
            comment_part,
            Some(changed(
                &comments,
                &format!("ref=\"{first_ref}\""),
                "ref=\"XFD1048576\"",
            )?),
        ),
        (
            "changed-button-caption",
            "xl/drawings/vmlDrawing1.vml".into(),
            Some(changed(&vml, "Publish", "Changed")?),
        ),
        (
            "mismatched-vml-anchor",
            "xl/drawings/vmlDrawing1.vml".into(),
            Some(changed(
                &vml,
                "21, 45, 2, 3, 24, 44, 4, 7",
                "21, 44, 2, 3, 24, 44, 4, 7",
            )?),
        ),
        (
            "mismatched-control-anchor",
            part.into(),
            Some(changed(
                &worksheet,
                "<xdr:col>21</xdr:col>",
                "<xdr:col>20</xdr:col>",
            )?),
        ),
        (
            "wrong-control-property",
            property_part,
            Some(changed(
                &properties,
                "objectType=\"Button\"",
                "objectType=\"Checkbox\"",
            )?),
        ),
        ("unclosed-comment-edge", comment_rels, Some(outgoing)),
        (
            "unclosed-activex",
            "xl/activeX/activeX99.bin".into(),
            Some(vec![0]),
        ),
        (
            "unclosed-custom-part",
            "customXml/item99.xml".into(),
            Some(b"<unknown/>".to_vec()),
        ),
        (
            "orphan-cache",
            "xl/externalLinks/externalLink99.xml".into(),
            Some(b"<unknown/>".to_vec()),
        ),
    ];
    let temp_root = std::env::temp_dir().canonicalize()?;
    let directory = temp_root.join(format!(
        "mixed-button-note-package-{}",
        uuid::Uuid::new_v4()
    ));
    fs::create_dir(&directory)?;
    let result = (|| -> Result<Vec<String>> {
        let mut rejected = Vec::new();
        for (index, (label, name, bytes)) in mutations.into_iter().enumerate() {
            let target = directory.join(format!("mutation-{index}.xlsx"));
            rewrite(&source, &target, BTreeMap::from([(name, bytes)]))?;
            ensure!(
                read(&target, sheet).is_err(),
                "Accepted negative control {label}"
            );
            rejected.push(label.into());
        }
        Ok(rejected)
    })();
    let resolved = directory.canonicalize()?;
    ensure!(
        resolved.starts_with(&temp_root) && resolved.parent() == Some(temp_root.as_path()),
        "Test cleanup escaped owned temp directory"
    );
    fs::remove_dir_all(&resolved)?;
    let rejected = result?;
    fs::write(
        std::env::var("POWER_EAST_MIXED_PACKAGE_OUTPUT")?,
        serde_json::to_vec_pretty(
            &serde_json::json!({"actual": observations, "rejected": rejected}),
        )?,
    )?;
    Ok(())
}

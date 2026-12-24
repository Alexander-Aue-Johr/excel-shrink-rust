//! Shared ZIP identity and active-part gates for closed control families.
use anyhow::{ensure, Result};
use std::{collections::BTreeSet, fs::File};
use zip::ZipArchive;

pub(super) fn canonical_names(archive: &mut ZipArchive<File>) -> Result<Vec<String>> {
    ensure!(
        archive.len() <= 100_000,
        "Button package exceeds part budget"
    );
    let mut identities = BTreeSet::new();
    let mut names = Vec::new();
    for index in 0..archive.len() {
        let entry = archive.by_index(index)?;
        let name = entry.name();
        ensure!(
            !name.starts_with('/')
                && !name.contains('\\')
                && name
                    .split('/')
                    .all(|segment| segment != "." && segment != ".."),
            "Noncanonical button package path"
        );
        ensure!(
            identities.insert(name.to_ascii_lowercase()),
            "Ambiguous button package parts"
        );
        names.push(name.to_owned());
    }
    Ok(names)
}

/// A custom-part set must come from a complete, separate metadata graph check.
/// Empty preserves the original macro-button policy. Other active features
/// remain rejected regardless of that set.
pub(super) fn require_passive(
    names: &[String],
    permitted_custom_parts: &BTreeSet<String>,
) -> Result<()> {
    for name in names {
        let folded = name.to_ascii_lowercase();
        ensure!(
            !folded.contains("vbaproject")
                && (!folded.starts_with("customxml/") || permitted_custom_parts.contains(name))
                && !folded.starts_with("customui/")
                && !folded.starts_with("xl/activex/")
                && !folded.starts_with("xl/embeddings/")
                && !folded.starts_with("xl/macrosheets/")
                && !folded.starts_with("xl/dialogsheets/")
                && !folded.starts_with("xl/externallinks/")
                && !folded.starts_with("xl/querytables/")
                && folded != "xl/connections.xml"
                && folded != "xl/xmlmaps.xml",
            "Active or unclosed package feature with legacy buttons"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_custom_permissions_do_not_admit_other_custom_or_active_parts() {
        let allowed = BTreeSet::from(["customXml/item1.xml".to_owned()]);
        assert!(require_passive(&["customXml/item1.xml".into()], &BTreeSet::new()).is_err());
        assert!(require_passive(&["customXml/item1.xml".into()], &allowed).is_ok());
        for name in [
            "customXml/item2.xml",
            "customUI/customUI.xml",
            "xl/activeX/activeX1.bin",
            "xl/embeddings/oleObject1.bin",
            "xl/macrosheets/sheet1.xml",
            "xl/dialogsheets/sheet1.xml",
            "xl/externalLinks/externalLink1.xml",
            "xl/queryTables/queryTable1.xml",
            "xl/connections.xml",
            "xl/xmlMaps.xml",
            "xl/vbaProject.bin",
        ] {
            assert!(
                require_passive(&[name.into()], &allowed).is_err(),
                "Accepted {name}"
            );
        }
    }
}

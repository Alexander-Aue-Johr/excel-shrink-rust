//! Reuse immutable workbook analyses by complete archive content, not mutable filenames.
use super::{cell_stream::Cells, xml_changes::Snapshot};
use crate::regression::artifact_cache;
use anyhow::{ensure, Result};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::Instant,
};

#[derive(Clone, Default, Serialize)]
pub(super) struct Statistics {
    pub reads: usize,
    pub parsed_versions: usize,
    pub reused_versions: usize,
    pub reused_cell_streams: usize,
    pub elapsed_ms: u64,
    /// Counts parsed workbook versions, not differences or cache hits.
    pub stylesheet_editor_metadata_qualifications: BTreeMap<&'static str, usize>,
}

pub(super) struct Snapshots {
    versions: BTreeMap<String, Snapshot>,
    cell_streams: BTreeMap<[u8; 32], Cells>,
    scratch: PathBuf,
    statistics: Statistics,
}

impl Snapshots {
    pub fn new(scratch: PathBuf) -> Self {
        Self {
            versions: BTreeMap::new(),
            cell_streams: BTreeMap::new(),
            scratch,
            statistics: Statistics::default(),
        }
    }

    /// Hash on every read so save/rebuild of the same path cannot reuse stale cell values.
    /// Snapshot clones share owned cell streams and immutable layout metadata.
    pub fn read(&mut self, path: &Path) -> Result<Snapshot> {
        let started = Instant::now();
        self.statistics.reads += 1;
        let digest = artifact_cache::hash_file(path)?;
        let snapshot = if let Some(snapshot) = self.versions.get(&digest) {
            self.statistics.reused_versions += 1;
            snapshot.clone()
        } else {
            let mut snapshot = Snapshot::read_with_scratch(path, &self.scratch)?;
            ensure!(
                artifact_cache::hash_file(path)? == digest,
                "Workbook changed during XML analysis"
            );
            self.statistics.parsed_versions += 1;
            for sheet in snapshot.sheets.values_mut() {
                self.statistics.reused_cell_streams +=
                    usize::from(sheet.cells.intern(&mut self.cell_streams));
            }
            for &qualification in &snapshot.stylesheet_editor_metadata {
                *self.statistics.stylesheet_editor_metadata_qualifications
                    .entry(qualification).or_default() += 1;
            }
            self.versions.insert(digest, snapshot.clone());
            snapshot
        };
        self.statistics.elapsed_ms += started.elapsed().as_millis() as u64;
        Ok(snapshot)
    }

    pub fn statistics(&self) -> Statistics {
        self.statistics.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, io::Write};

    fn workbook(path: &Path, height: u32) -> Result<()> {
        let mut archive = zip::ZipWriter::new(fs::File::create(path)?);
        for (name, contents) in [
            ("xl/workbook.xml", r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Data" sheetId="1" r:id="rId1"/></sheets></workbook>"#.to_owned()),
            ("xl/_rels/workbook.xml.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#.to_owned()),
            ("xl/worksheets/sheet1.xml", format!(r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1" ht="{height}" customHeight="1"><c r="A1"><v>7</v></c></row></sheetData></worksheet>"#)),
        ] {
            archive.start_file(name, zip::write::FileOptions::default())?;
            archive.write_all(contents.as_bytes())?;
        }
        archive.finish()?;
        Ok(())
    }

    #[test]
    fn shared_cell_records_preserve_independent_snapshot_layout_changes() -> Result<()> {
        let root = std::env::temp_dir().join(format!("snapshot-interning-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root)?;
        let left = root.join("left.xlsx");
        let right = root.join("right.xlsx");
        workbook(&left, 20)?;
        workbook(&right, 30)?;
        let scratch = root.join("scratch");
        let mut cache = Snapshots::new(scratch.clone());
        let before = cache.read(&left)?;
        let after = cache.read(&right)?;
        assert_eq!(before.sheets["Data"].rows[&1]["ht"], "20");
        assert_eq!(after.sheets["Data"].rows[&1]["ht"], "30");
        assert!(!before.changes(&after)?.is_empty());
        assert_eq!(fs::read_dir(&scratch)?.count(), 1);
        assert_eq!(cache.statistics().reused_cell_streams, 1);
        let repeated = cache.read(&right)?;
        assert_eq!(cache.statistics().parsed_versions, 2);
        assert_eq!(cache.statistics().reused_versions, 1);
        drop(cache);
        assert_eq!(fs::read_dir(&scratch)?.count(), 1);
        drop((before, after, repeated));
        assert_eq!(fs::read_dir(&scratch)?.count(), 0);
        fs::remove_dir(scratch)?;
        fs::remove_file(left)?;
        fs::remove_file(right)?;
        fs::remove_dir(root)?;
        Ok(())
    }
}

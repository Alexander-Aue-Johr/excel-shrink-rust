//! Complete XML-change audit outside compact progress and comparison reports.
use super::xml_changes::XmlChange;
use anyhow::Result;
use flate2::{write::GzEncoder, Compression};
use std::{
    collections::BTreeMap,
    fs,
    io::{BufWriter, Write},
    path::{Path, PathBuf},
};

/// Write every change once, with shared contexts and compact named columns.
/// A completed gzip is published before the report can reference it.
#[cfg(test)]
pub(super) fn write(directory: &Path, index: usize, changes: &[XmlChange]) -> Result<PathBuf> {
    let directory = directory.join("xml-changes");
    fs::create_dir_all(&directory)?;
    let path = directory.join(format!("{index:02}.jsonl.gz"));
    let pending = path.with_extension("gz.pending");
    let mut contexts = BTreeMap::new();
    for change in changes {
        for context in [&change.context_before, &change.context_after] {
            let next = contexts.len();
            contexts.entry(context.as_str()).or_insert(next);
        }
    }
    let mut ordered = vec![""; contexts.len()];
    for (&context, &index) in &contexts {
        ordered[index] = context;
    }
    let file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&pending)?;
    // JSON serialization emits many small writes. Batch them before compression.
    let mut output = BufWriter::new(GzEncoder::new(BufWriter::new(file), Compression::new(6)));
    serde_json::to_writer(
        &mut output,
        &serde_json::json!({"schema":1,"contexts":ordered,
        "cell_digest_scope":"payload-with-separate-coordinate-key-v2",
        "columns":["sheet","location","before","after","context_before","context_after","also_in_original_open_save"]}),
    )?;
    output.write_all(b"\n")?;
    for change in changes {
        serde_json::to_writer(
            &mut output,
            &(
                &change.sheet,
                &change.location,
                &change.before,
                &change.after,
                contexts[change.context_before.as_str()],
                contexts[change.context_after.as_str()],
                change.also_in_original_open_save,
            ),
        )?;
        output.write_all(b"\n")?;
    }
    let encoder = output.into_inner().map_err(|error| error.into_error())?;
    let mut writer = encoder.finish()?;
    writer.flush()?;
    writer.get_ref().sync_all()?;
    drop(writer);
    fs::rename(&pending, &path)?;
    Ok(path)
}

/// Stream complete records; publish only after compression and disk synchronization finish.
pub(super) struct ChangeWriter {
    output: BufWriter<GzEncoder<BufWriter<fs::File>>>,
    contexts: BTreeMap<String, usize>,
    pending: PathBuf,
    path: PathBuf,
    count: usize,
}

impl ChangeWriter {
    pub fn new(directory: &Path, index: usize, contexts: &[&str]) -> Result<Self> {
        let directory = directory.join("xml-changes");
        fs::create_dir_all(&directory)?;
        let path = directory.join(format!("{index:02}.jsonl.gz"));
        let pending = path.with_extension("gz.pending");
        let mut indices = BTreeMap::new();
        let mut ordered = Vec::new();
        for &context in contexts {
            if !indices.contains_key(context) {
                indices.insert(context.to_owned(), ordered.len());
                ordered.push(context);
            }
        }
        let file = fs::OpenOptions::new().write(true).create_new(true).open(&pending)?;
        let mut output = BufWriter::new(GzEncoder::new(BufWriter::new(file), Compression::new(6)));
        serde_json::to_writer(&mut output, &serde_json::json!({
            "schema": 1, "contexts": ordered,
            "cell_digest_scope": "payload-with-separate-coordinate-key-v2",
            "columns": ["sheet", "location", "before", "after", "context_before", "context_after", "also_in_original_open_save"]
        }))?;
        output.write_all(b"\n")?;
        Ok(Self { output, contexts: indices, pending, path, count: 0 })
    }

    pub fn push(&mut self, change: &XmlChange) -> Result<()> {
        let before = self.contexts.get(&change.context_before)
            .ok_or_else(|| anyhow::anyhow!("Unregistered before context in XML audit"))?;
        let after = self.contexts.get(&change.context_after)
            .ok_or_else(|| anyhow::anyhow!("Unregistered after context in XML audit"))?;
        serde_json::to_writer(&mut self.output, &(
            &change.sheet, &change.location, &change.before, &change.after,
            before, after, change.also_in_original_open_save,
        ))?;
        self.output.write_all(b"\n")?;
        self.count += 1;
        Ok(())
    }

    pub fn finish(self) -> Result<(PathBuf, usize)> {
        let encoder = self.output.into_inner().map_err(|error| error.into_error())?;
        let mut writer = encoder.finish()?;
        writer.flush()?;
        writer.get_ref().sync_all()?;
        drop(writer);
        fs::rename(&self.pending, &self.path)?;
        Ok((self.path, self.count))
    }
}

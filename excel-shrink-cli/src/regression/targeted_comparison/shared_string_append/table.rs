//! Borrow closed shared-string entries; compare existing entries byte-for-byte.

use crate::regression::xml_views::{Attributes, Kind, Reader, Tag};
use anyhow::{ensure, Context, Result};
use std::collections::BTreeSet;

const MAIN: &[u8] = b"http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const MAX_BYTES: usize = 32 * 1024 * 1024;
const MAX_ENTRIES: usize = 1_000_000;

pub(super) struct Table<'a> {
    entries: Vec<&'a [u8]>,
    plain: Vec<bool>,
    pub references: u64,
}

#[derive(Default)]
struct Run {
    properties: bool,
    text: bool,
}

impl<'a> Table<'a> {
    pub fn read(bytes: &'a [u8]) -> Result<Self> {
        ensure!(bytes.len() <= MAX_BYTES, "SST inspection budget exceeded");
        let mut reader = Reader::<16>::new(bytes)?;
        let mut parents: Vec<&[u8]> = Vec::new();
        let mut entries = Vec::new();
        let mut plain = Vec::new();
        let mut counts = None;
        let mut entry_start = None;
        let mut entry_mode = 0;
        let mut run: Option<Run> = None;
        let mut properties = BTreeSet::new();
        let mut previous_end = 0;
        while let Some(tag) = reader.next()? {
            let gap = &bytes[previous_end..tag.start];
            if counts.is_none() {
                require_preamble(gap)?;
            } else if parents.last().copied() == Some(b"t".as_slice()) {
                require_text(gap)?;
            } else {
                ensure!(
                    gap.iter().all(u8::is_ascii_whitespace),
                    "Unexpected SST content"
                );
            }
            previous_end = tag.end;
            if tag.kind == Kind::End {
                ensure!(parents.pop() == Some(tag.name), "Mismatched SST element");
                if tag.name == b"r" {
                    ensure!(
                        run.take().is_some_and(|run| run.text),
                        "Rich run has no text"
                    );
                }
                if tag.name == b"si" {
                    ensure!(entry_mode != 0 && run.is_none(), "Incomplete shared string");
                    let start = entry_start.take().context("Shared string has no start")?;
                    ensure!(entries.len() < MAX_ENTRIES, "SST entry budget exceeded");
                    entries.push(&bytes[start..tag.end]);
                    plain.push(entry_mode == 1);
                }
                continue;
            }
            ensure!(tag.depth == parents.len(), "Unexpected SST nesting");
            let parent = parents.last().copied();
            match (parent, tag.name) {
                (None, b"sst") => {
                    ensure!(
                        counts.is_none() && tag.kind == Kind::Start,
                        "Duplicate or empty SST root"
                    );
                    require_attributes(tag, &[b"xmlns", b"count", b"uniqueCount"])?;
                    ensure!(
                        tag.attr(b"xmlns")? == Some(MAIN),
                        "Unsupported SST namespace"
                    );
                    counts = Some((
                        decimal(tag.attr(b"count")?)?,
                        decimal(tag.attr(b"uniqueCount")?)?,
                    ));
                }
                (Some(b"sst"), b"si") => {
                    require_attributes(tag, &[])?;
                    ensure!(
                        entry_start.is_none() && tag.kind == Kind::Start,
                        "Unsupported empty shared string"
                    );
                    entry_start = Some(tag.start);
                    entry_mode = 0;
                }
                (Some(b"si"), b"t") => {
                    ensure!(entry_mode == 0, "Mixed or repeated shared-string text");
                    require_text_attributes(tag)?;
                    entry_mode = 1;
                }
                (Some(b"si"), b"r") => {
                    ensure!(
                        entry_mode != 1 && run.is_none() && tag.kind == Kind::Start,
                        "Unsupported rich run"
                    );
                    require_attributes(tag, &[])?;
                    entry_mode = 2;
                    run = Some(Run::default());
                }
                (Some(b"r"), b"rPr") => {
                    let run = run.as_mut().context("Properties outside a rich run")?;
                    ensure!(
                        !run.properties && !run.text,
                        "Misplaced rich-run properties"
                    );
                    require_attributes(tag, &[])?;
                    run.properties = true;
                    properties.clear();
                }
                (Some(b"r"), b"t") => {
                    let run = run.as_mut().context("Text outside a rich run")?;
                    ensure!(!run.text, "Repeated rich-run text");
                    require_text_attributes(tag)?;
                    run.text = true;
                }
                (Some(b"rPr"), name) => {
                    ensure!(
                        known_font_property(name) && properties.insert(name),
                        "Unknown or duplicate rich-run property"
                    );
                    if name == b"color" {
                        require_attributes(tag, &[b"rgb", b"indexed", b"auto", b"theme", b"tint"])?;
                    } else {
                        require_attributes(tag, &[b"val"])?;
                    }
                }
                _ => anyhow::bail!("Unsupported SST element/owner"),
            }
            if tag.kind == Kind::Start {
                parents.push(tag.name);
            }
        }
        ensure!(
            parents.is_empty() && entry_start.is_none(),
            "Incomplete SST document"
        );
        ensure!(
            bytes[previous_end..].iter().all(u8::is_ascii_whitespace),
            "Trailing SST content"
        );
        let (references, unique) = counts.context("Missing SST root")?;
        ensure!(
            unique == entries.len() as u64,
            "Inconsistent SST unique count"
        );
        Ok(Self {
            entries,
            plain,
            references,
        })
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Existing rich strings stay exact; new entries must be closed plain text.
    pub fn appended_plain_entries(&self, after: &Self) -> Result<usize> {
        ensure!(after.len() > self.len(), "SST was not extended");
        ensure!(
            after.entries[..self.len()] == self.entries,
            "Existing shared strings changed or moved"
        );
        ensure!(
            after.plain[self.len()..].iter().all(|plain| *plain),
            "New shared string is not plain text"
        );
        Ok(after.len() - self.len())
    }
}

fn require_attributes(tag: Tag<'_>, allowed: &[&[u8]]) -> Result<()> {
    let mut seen = BTreeSet::new();
    for attribute in Attributes::new(tag.attrs) {
        let (name, _) = attribute?;
        ensure!(
            allowed.contains(&name) && seen.insert(name),
            "Unknown or duplicate SST attribute"
        );
    }
    Ok(())
}

fn require_text_attributes(tag: Tag<'_>) -> Result<()> {
    require_attributes(tag, &[b"xml:space"])?;
    ensure!(
        tag.attr(b"xml:space")?
            .is_none_or(|value| matches!(value, b"preserve" | b"default")),
        "Unsupported XML space policy"
    );
    Ok(())
}

fn decimal(value: Option<&[u8]>) -> Result<u64> {
    let bytes = value.context("Missing SST count")?;
    ensure!(!bytes.is_empty(), "Empty SST count");
    let mut number = 0_u64;
    for byte in bytes {
        ensure!(byte.is_ascii_digit(), "Noninteger SST count");
        number = number
            .checked_mul(10)
            .and_then(|n| n.checked_add(u64::from(byte - b'0')))
            .context("SST count overflow")?;
    }
    Ok(number)
}

fn known_font_property(name: &[u8]) -> bool {
    matches!(
        name,
        b"rFont"
            | b"charset"
            | b"family"
            | b"b"
            | b"i"
            | b"strike"
            | b"outline"
            | b"shadow"
            | b"condense"
            | b"extend"
            | b"sz"
            | b"u"
            | b"vertAlign"
            | b"scheme"
            | b"color"
    )
}

pub(super) fn require_preamble(bytes: &[u8]) -> Result<()> {
    let bytes = bytes
        .strip_prefix(b"\xef\xbb\xbf")
        .unwrap_or(bytes)
        .trim_ascii();
    if bytes.is_empty() {
        return Ok(());
    }
    ensure!(
        bytes.starts_with(b"<?xml ") && bytes.ends_with(b"?>"),
        "Unsupported SST preamble"
    );
    let declaration = &bytes[6..bytes.len() - 2];
    let mut seen = BTreeSet::new();
    for item in Attributes::new(declaration) {
        let (name, value) = item?;
        ensure!(seen.insert(name), "Duplicate XML declaration attribute");
        ensure!(
            matches!(
                (name, value),
                (b"version", b"1.0")
                    | (b"encoding", b"UTF-8" | b"utf-8")
                    | (b"standalone", b"yes" | b"no")
            ),
            "Unsupported XML declaration"
        );
    }
    ensure!(
        seen.contains(b"version".as_slice()),
        "XML declaration has no version"
    );
    Ok(())
}

fn require_text(bytes: &[u8]) -> Result<()> {
    ensure!(
        !bytes.contains(&b'<'),
        "Unsupported markup inside shared-string text"
    );
    let mut remaining = bytes;
    while let Some(index) = remaining.iter().position(|byte| *byte == b'&') {
        remaining = &remaining[index + 1..];
        let end = remaining
            .iter()
            .position(|byte| *byte == b';')
            .context("Unclosed text entity")?;
        let entity = &remaining[..end];
        let supported = matches!(entity, b"amp" | b"lt" | b"gt" | b"quot" | b"apos")
            || entity
                .strip_prefix(b"#x")
                .is_some_and(|value| !value.is_empty() && value.iter().all(u8::is_ascii_hexdigit))
            || entity
                .strip_prefix(b"#")
                .is_some_and(|value| !value.is_empty() && value.iter().all(u8::is_ascii_digit));
        ensure!(supported, "Unsupported text entity");
        remaining = &remaining[end + 1..];
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const BEFORE: &str = r#"<sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" count="2" uniqueCount="2"><si><t>Hello</t></si><si><r><rPr><b/></rPr><t>Rich</t></r><r><t> text</t></r></si></sst>"#;

    fn after() -> String {
        BEFORE
            .replace("uniqueCount=\"2\"", "uniqueCount=\"3\"")
            .replace("</sst>", "<si><t>CONTROL</t></si></sst>")
    }

    #[test]
    fn borrows_unchanged_rich_prefix_and_accepts_a_plain_append() -> Result<()> {
        let after = after();
        let before = Table::read(BEFORE.as_bytes())?;
        let after = Table::read(after.as_bytes())?;
        assert_eq!(before.appended_plain_entries(&after)?, 1);
        assert_eq!(before.references, 2);
        assert_eq!(after.len(), 3);
        Ok(())
    }

    #[test]
    fn rejects_changed_prefix_formatting_and_rich_appends() -> Result<()> {
        let before = Table::read(BEFORE.as_bytes())?;
        for candidate in [
            after().replace("Hello", "DIFFERENT"),
            after().replace("<b/>", "<i/>"),
            after().replace("<si><t>CONTROL</t></si>", "<si><r><t>CONTROL</t></r></si>"),
            BEFORE.to_owned(),
        ] {
            let changed = Table::read(candidate.as_bytes())?;
            assert!(before.appended_plain_entries(&changed).is_err());
        }
        Ok(())
    }

    #[test]
    fn rejects_unknown_metadata_counts_namespaces_and_malformed_text() {
        for candidate in [
            BEFORE.replace("uniqueCount=\"2\"", "uniqueCount=\"3\""),
            BEFORE.replace("count=\"2\"", "count=\"-1\""),
            BEFORE.replace("count=\"2\"", "count=\"18446744073709551616\""),
            BEFORE.replace("<si>", "<si unknown=\"1\">"),
            BEFORE.replace("<b/>", "<unknown/>"),
            BEFORE.replace("<b/>", "<b unknown=\"1\"/>"),
            BEFORE.replace("<b/>", "<b/><b/>"),
            BEFORE.replace("<t>Hello", "<t xmlns=\"urn:unknown\">Hello"),
            BEFORE.replace("<t>Hello", "<t xml:space=\"unknown\">Hello"),
            BEFORE.replace("Hello", "&external;"),
            BEFORE.replace("Hello", "<![CDATA[Hello]]>"),
            format!("<!DOCTYPE sst>{BEFORE}"),
            format!("{BEFORE}trailing"),
            format!("{BEFORE}{BEFORE}"),
        ] {
            assert!(Table::read(candidate.as_bytes()).is_err(), "{candidate}");
        }
    }

    #[test]
    #[ignore = "requires hash-bound saved native inputs supplied by the experiment runner"]
    fn recorded_native_tables_keep_the_existing_prefix_exact() -> Result<()> {
        use std::{fs::File, io::Read, path::PathBuf};
        let mut buffers = Vec::new();
        for key in [
            "DELTASIEVE_SST_APPEND_REAL_BEFORE",
            "DELTASIEVE_SST_APPEND_REAL_AFTER",
        ] {
            let path = PathBuf::from(std::env::var(key).context("Missing recorded-input binding")?);
            let mut archive = zip::ZipArchive::new(File::open(path)?)?;
            let mut entry = archive.by_name("xl/sharedStrings.xml")?;
            ensure!(
                entry.size() <= MAX_BYTES as u64,
                "Recorded SST exceeds budget"
            );
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes)?;
            buffers.push(bytes);
        }
        let before = Table::read(&buffers[0])?;
        let after = Table::read(&buffers[1])?;
        assert_eq!((before.len(), after.len()), (1513, 1514));
        assert_eq!((before.references, after.references), (3873, 3873));
        assert_eq!(before.appended_plain_entries(&after)?, 1);
        Ok(())
    }
}

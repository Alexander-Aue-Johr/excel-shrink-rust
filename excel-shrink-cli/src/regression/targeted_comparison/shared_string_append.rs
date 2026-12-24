//! Qualify shared-string appends without waiving independent rendering dependencies.
//!
//! The table recognizer is only one proof obligation. No capture-planning call
//! uses it until worksheet references and non-cell consumers are also closed.

mod package;
mod references;
mod static_drawing;
mod table;
mod worksheet;

use super::{telemetry::LaneId, xml_changes::Snapshot};
use anyhow::{ensure, Result};
use serde::Serialize;
use std::{collections::BTreeSet, path::Path};

#[derive(Serialize)]
pub(super) struct PairCheck {
    pub left: LaneId,
    pub right: LaneId,
    shared: SharedOutcome,
    worksheets: Vec<WorksheetDecision>,
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum SharedOutcome {
    UnchangedContext,
    Conservative {
        reason: String,
    },
    Qualified {
        before_entries: usize,
        after_entries: usize,
        appended_plain_entries: usize,
        references: u64,
    },
}

#[derive(Serialize)]
struct WorksheetDecision {
    sheet: String,
    source_part: String,
    #[serde(flatten)]
    outcome: WorksheetOutcome,
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum WorksheetOutcome {
    Qualified { drawing: package::DrawingFacts },
    Conservative { reason: String },
}

impl PairCheck {
    pub fn qualified_sheets(&self) -> BTreeSet<String> {
        self.worksheets
            .iter()
            .filter_map(|decision| {
                matches!(&decision.outcome, WorksheetOutcome::Qualified { .. })
                    .then(|| decision.sheet.clone())
            })
            .collect()
    }
}

/// Waive one global SST layout cause only after shared and local consumers close.
/// The returned decisions never normalize the snapshots used by CF or charts.
pub(super) fn inspect_pair(
    before: &Snapshot,
    after: &Snapshot,
    paths: (&Path, &Path),
    lanes: (LaneId, LaneId),
) -> PairCheck {
    let mut check = PairCheck {
        left: lanes.0,
        right: lanes.1,
        shared: SharedOutcome::UnchangedContext,
        worksheets: Vec::new(),
    };
    if before.layout_context == after.layout_context {
        return check;
    }
    let shared = match package::inspect(paths.0, paths.1) {
        Ok(shared) => shared,
        Err(error) => {
            check.shared = SharedOutcome::Conservative {
                reason: format!("{error:#}"),
            };
            return check;
        }
    };
    if shared.before_layout_context != before.layout_context
        || shared.after_layout_context != after.layout_context
    {
        check.shared = SharedOutcome::Conservative {
            reason: "Snapshot shared context does not match the inspected archives".into(),
        };
        return check;
    }
    check.shared = SharedOutcome::Qualified {
        before_entries: shared.before_entries,
        after_entries: shared.after_entries,
        appended_plain_entries: shared.appended_entries,
        references: shared.references,
    };
    for (name, sheet) in &before.sheets {
        let qualification = qualify_sheet(
            paths,
            &sheet.source_part,
            after
                .sheets
                .get(name)
                .map(|sheet| sheet.source_part.as_str()),
            &shared.worksheets,
        );
        let outcome = match qualification {
            Ok(drawing) => WorksheetOutcome::Qualified { drawing },
            Err(error) => WorksheetOutcome::Conservative {
                reason: format!("{error:#}"),
            },
        };
        check.worksheets.push(WorksheetDecision {
            sheet: name.clone(),
            source_part: sheet.source_part.clone(),
            outcome,
        });
    }
    check
}

fn qualify_sheet(
    paths: (&Path, &Path),
    part: &str,
    partner: Option<&str>,
    members: &BTreeSet<String>,
) -> Result<package::DrawingFacts> {
    ensure!(
        partner == Some(part) && members.contains(part),
        "Worksheet partner/part binding differs"
    );
    let before = package::inspect_worksheet_consumers(paths.0, part)?;
    let after = package::inspect_worksheet_consumers(paths.1, part)?;
    ensure!(before == after, "Static worksheet drawing facts differ");
    Ok(before)
}

/// The streaming tokenizer skips processing instructions. An omission proof
/// accepts only the existing closed XML declaration, never an unknown instruction.
pub(super) fn require_known_processing_instructions(bytes: &[u8]) -> anyhow::Result<()> {
    let Some(start) = memchr::memmem::find(bytes, b"<?") else {
        return Ok(());
    };
    let end = memchr::memmem::find(&bytes[start..], b"?>")
        .ok_or_else(|| anyhow::anyhow!("Unterminated XML declaration"))?
        + start
        + 2;
    table::require_preamble(&bytes[..end])?;
    anyhow::ensure!(
        memchr::memmem::find(&bytes[end..], b"<?").is_none(),
        "Unknown XML processing instruction"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::style_identity::StyleIdentity;
    use super::*;
    use anyhow::{ensure, Context, Result};
    use std::io::Read;

    #[test]
    #[ignore = "requires hash-bound saved native inputs supplied by the experiment runner"]
    fn recorded_pair_decisions_bind_snapshot_context_and_worksheet_parts() -> Result<()> {
        use super::super::xml_changes::Sheet;
        let before_path = std::env::var("DELTASIEVE_SST_APPEND_REAL_BEFORE")?;
        let after_path = std::env::var("DELTASIEVE_SST_APPEND_REAL_AFTER")?;
        let paths = (Path::new(&before_path), Path::new(&after_path));
        let shared = package::inspect(paths.0, paths.1)?;
        let mut archive = zip::ZipArchive::new(std::fs::File::open(paths.0)?)?;
        let mapping = crate::regression::office_plan::formula_worksheet_parts(&mut archive)?;
        // Only the orchestration bindings are synthesized here. Native captures
        // and full snapshot/content planning require separate end-to-end controls.
        let before = Snapshot {
            sheets: mapping
                .into_iter()
                .map(|(name, part)| {
                    (
                        name,
                        Sheet {
                            source_part: part,
                            ..Default::default()
                        },
                    )
                })
                .collect(),
            context: String::new(),
            layout_context: shared.before_layout_context,
            stylesheet_editor_metadata: Vec::new(),
            cf_context: String::new(),
            sheet_names: None,
            defined_names: None,
        };
        let mut after = before.clone();
        after.layout_context = shared.after_layout_context;
        let lanes = (LaneId::OR, LaneId::SDR);
        let check = inspect_pair(&before, &after, paths, lanes);
        assert_eq!(check.qualified_sheets().len(), 32);
        let report = serde_json::to_value(&check)?;
        assert_eq!(report["shared"]["status"], "qualified");
        assert_eq!(report["worksheets"].as_array().unwrap().len(), 34);
        let mut wrong_context = after.clone();
        wrong_context.layout_context.push_str("not-source");
        assert!(inspect_pair(&before, &wrong_context, paths, lanes)
            .qualified_sheets()
            .is_empty());
        let first = before.sheets.keys().next().unwrap();
        after.sheets.get_mut(first).unwrap().source_part = "xl/worksheets/not-the-part.xml".into();
        assert_eq!(
            inspect_pair(&before, &after, paths, lanes)
                .qualified_sheets()
                .len(),
            31
        );
        Ok(())
    }

    #[test]
    fn unknown_processing_instructions_do_not_hide_in_streamed_metadata() -> Result<()> {
        super::require_known_processing_instructions(b"<root/>")?;
        super::require_known_processing_instructions(
            b"<?xml version=\"1.0\" encoding=\"UTF-8\"?><root/>",
        )?;
        for bytes in [
            b"<?custom value?><root/>".as_slice(),
            b"<?xml version=\"1.0\"?><root><?custom value?></root>".as_slice(),
            b"<!--comment--><?xml version=\"1.0\"?><root/>".as_slice(),
            b"<?xml version=\"1.0\" unknown=\"1\"?><root/>".as_slice(),
        ] {
            assert!(super::require_known_processing_instructions(bytes).is_err());
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires hash-bound saved native inputs supplied by the experiment runner"]
    fn recorded_styles_have_identical_normalized_global_context() -> Result<()> {
        let mut contexts = Vec::new();
        for key in [
            "DELTASIEVE_SST_APPEND_REAL_BEFORE",
            "DELTASIEVE_SST_APPEND_REAL_AFTER",
        ] {
            let path = std::env::var(key).context("Missing recorded-input binding")?;
            let mut archive = zip::ZipArchive::new(std::fs::File::open(path)?)?;
            let part = archive.by_name("xl/styles.xml")?;
            ensure!(
                part.size() <= 8 * 1024 * 1024,
                "Styles exceed component budget"
            );
            let mut bytes = Vec::new();
            part.take(8 * 1024 * 1024 + 1).read_to_end(&mut bytes)?;
            contexts.push(StyleIdentity::read(&bytes)?.conditional_context);
        }
        assert_eq!(
            contexts[0], contexts[1],
            "Independent global style difference remains"
        );
        Ok(())
    }
}

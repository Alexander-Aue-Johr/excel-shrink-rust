//! Compose closed external-label buttons with notes without changing the general
//! package gate. Native object inventories and capture coverage remain separate.
use super::super::{
    empty_external_cache_graph::{self, Graph},
    legacy_notes, mixed_button_note_vml,
    mixed_static_package::relationships,
    package_parts,
};
use super::{package, read_external_arial_drawing, read_external_arial_vml, worksheet};
use crate::regression::office_plan::formula_worksheet_parts;
use anyhow::{ensure, Context, Result};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    path::Path,
};
use zip::ZipArchive;

#[derive(Debug, Serialize)]
pub(in crate::regression::targeted_comparison) struct Package {
    pub buttons: Vec<package::Frame>,
    pub notes: Vec<legacy_notes::Frame>,
    pub external_cache: Graph,
    pub metadata_parts: BTreeSet<String>,
}

/// The exact empty-cache graph is the only exception to the standard active-part
/// rejection. It does not permit any custom XML, VBA, OLE, query or ActiveX part.
pub(in crate::regression::targeted_comparison) fn read(
    path: &Path,
    sheet: &str,
) -> Result<Package> {
    let mut archive = ZipArchive::new(File::open(path)?)?;
    let mut names = package_parts::canonical_names(&mut archive)?;
    let graph = empty_external_cache_graph::read(&mut archive)?;
    ensure!(
        !graph.books.is_empty(),
        "Mixed external button family has no cache graph"
    );
    names.retain(|name| !graph.parts.contains(name));
    package_parts::require_passive(&names, &BTreeSet::new())?;

    let parts: Vec<_> = formula_worksheet_parts(&mut archive)?
        .into_iter()
        .filter_map(|(name, part)| (name == sheet).then_some(part))
        .collect();
    ensure!(
        parts.len() == 1,
        "Missing or ambiguous mixed button worksheet"
    );
    let part = &parts[0];
    let controls = worksheet::read_external_macro_buttons(
        &package::read_part(&mut archive, part, 32 * 1024 * 1024)?,
        &graph,
    )?;
    let relations = relationships(&mut archive, part)?;
    ensure!(
        relations
            .values()
            .map(|relation| &relation.target)
            .collect::<BTreeSet<_>>()
            .len()
            == relations.len(),
        "Mixed button relationship targets alias"
    );
    let drawing =
        package::require_relationship(&relations, &controls.drawing_relationship, "drawing")?;
    let legacy =
        package::require_relationship(&relations, &controls.legacy_relationship, "vmlDrawing")?;
    let comments: Vec<_> = relations
        .iter()
        .filter(|(_, relation)| package::internal(relation, "comments"))
        .collect();
    ensure!(
        comments.len() == 1,
        "Mixed button family requires exactly one comments part"
    );
    let (comments_id, comments) = comments[0];
    let mut expected = BTreeSet::from([
        controls.drawing_relationship.clone(),
        controls.legacy_relationship.clone(),
        comments_id.clone(),
    ]);
    ensure!(expected.len() == 3, "Mixed button relationship roles alias");
    for control in &controls.controls {
        ensure!(
            expected.insert(control.relationship_id.clone()),
            "Mixed control roles alias"
        );
        package::require_relationship(&relations, &control.relationship_id, "ctrlProp")?;
    }
    let mut printers = 0;
    for (id, relation) in &relations {
        if expected.contains(id) {
            continue;
        }
        ensure!(
            package::internal(relation, "printerSettings")
                && relation.target.starts_with("xl/printerSettings/")
                && relation.target.ends_with(".bin"),
            "Unclosed mixed button worksheet relationship"
        );
        printers += 1;
        ensure!(
            printers <= 1 && archive.by_name(&relation.target)?.size() <= 2 * 1024 * 1024,
            "Excessive mixed button printer settings"
        );
        ensure!(
            relationships(&mut archive, &relation.target)?.is_empty(),
            "Mixed button printer settings have relationships"
        );
    }
    for relation in [drawing, legacy, comments] {
        ensure!(
            relationships(&mut archive, &relation.target)?.is_empty(),
            "Mixed representation or comments part has outgoing relationships"
        );
    }
    let vml = mixed_button_note_vml::read(&package::read_part(
        &mut archive,
        &legacy.target,
        1024 * 1024,
    )?)?;
    let notes = legacy_notes::vml_frames(&vml.notes)?;
    let comment_cells = legacy_notes::comment_anchors(&package::read_part(
        &mut archive,
        &comments.target,
        1024 * 1024,
    )?)?;
    ensure!(
        notes.len() == comment_cells.len()
            && notes
                .iter()
                .map(|note| (note.row, note.column))
                .collect::<BTreeSet<_>>()
                == comment_cells,
        "Mixed note identities do not match comment cells"
    );
    ensure!(
        notes
            .iter()
            .map(|note| note.shape_id)
            .collect::<BTreeSet<_>>()
            == vml.note_ids,
        "Mixed VML note identities were lost"
    );
    let mut buttons: BTreeMap<_, _> = read_external_arial_vml(&vml.buttons, &graph)?
        .into_iter()
        .map(|frame| (frame.shape_id, frame))
        .collect();
    let mut drawings: BTreeMap<_, _> = read_external_arial_drawing(&package::read_part(
        &mut archive,
        &drawing.target,
        1024 * 1024,
    )?)?
    .into_iter()
    .map(|frame| (frame.shape_id, frame))
    .collect();
    ensure!(
        buttons.len() == controls.controls.len()
            && drawings.len() == controls.controls.len()
            && buttons.keys().copied().collect::<BTreeSet<_>>() == vml.button_ids,
        "Unmatched mixed button representations"
    );
    let mut frames = Vec::new();
    for control in controls.controls {
        let button = buttons
            .remove(&control.shape_id)
            .context("Mixed VML button missing")?;
        let drawing = drawings
            .remove(&control.shape_id)
            .context("Mixed DrawingML button missing")?;
        // VML captions are HTML text: collapse ASCII whitespace only. Keep both
        // raw captions in the result; NBSP and other Unicode spaces stay distinct.
        let html_caption = button
            .caption
            .split_ascii_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        ensure!(
            drawing.name == control.name
                && drawing.caption == html_caption
                && button.macro_reference == control.macro_reference,
            "Mixed button identity, caption or inert action differs"
        );
        package::require_matching_anchors(&control, &drawing, &button)?;
        let property =
            package::require_relationship(&relations, &control.relationship_id, "ctrlProp")?;
        let bytes = package::read_part(&mut archive, &property.target, 64 * 1024)?;
        package::require_button_properties(&bytes)?;
        ensure!(
            relationships(&mut archive, &property.target)?.is_empty(),
            "Mixed button properties have outgoing relationships"
        );
        frames.push(package::Frame {
            control,
            vml: button,
            drawing,
            control_part: property.target.clone(),
            control_part_sha256: format!("{:x}", Sha256::digest(&bytes)),
        });
    }
    ensure!(
        buttons.is_empty() && drawings.is_empty(),
        "Mixed button objects remain unmatched"
    );
    let mut metadata_parts = graph.parts.clone();
    metadata_parts.insert(part.clone());
    metadata_parts.extend(relations.values().map(|relation| relation.target.clone()));
    Ok(Package {
        buttons: frames,
        notes,
        external_cache: graph,
        metadata_parts,
    })
}

#[cfg(test)]
mod tests;

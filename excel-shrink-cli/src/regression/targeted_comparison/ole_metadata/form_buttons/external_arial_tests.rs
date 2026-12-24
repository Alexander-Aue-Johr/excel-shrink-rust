use super::super::{
    empty_external_cache,
    empty_external_cache_graph::{Book, Graph},
    mixed_button_note_vml,
};
use super::*;

fn graph() -> Result<Graph> {
    let mut books = Vec::new();
    for (index, bytes) in [
        (
            1,
            include_bytes!("../fixtures/power-east-empty-external-cache-1.xml").as_slice(),
        ),
        (
            2,
            include_bytes!("../fixtures/power-east-empty-external-cache-2.xml").as_slice(),
        ),
        (
            3,
            include_bytes!("../fixtures/power-east-empty-external-cache-3.xml").as_slice(),
        ),
    ] {
        books.push(Book {
            external_index: index,
            workbook_relationship: format!("rId{index}"),
            cache_part: format!("xl/externalLinks/externalLink{index}.xml"),
            external_target: format!("never-fetched-{index}.xls"),
            cache: empty_external_cache::read(bytes)?,
        });
    }
    Ok(Graph {
        books,
        parts: BTreeSet::new(),
    })
}

#[test]
fn actual_arial_buttons_bind_only_to_their_empty_cache_labels() -> Result<()> {
    let graph = graph()?;
    for bytes in [
        include_bytes!("../fixtures/power-east-buttons-notes-18.vml").as_slice(),
        include_bytes!("../fixtures/power-east-buttons-notes-16.vml").as_slice(),
    ] {
        let views = mixed_button_note_vml::read(bytes)?;
        assert!(
            read_vml(&views.buttons).is_err(),
            "Old local template must stay closed"
        );
        let frames = read_external_arial_vml(&views.buttons, &graph)?;
        assert_eq!(
            frames
                .iter()
                .map(|frame| frame.shape_id)
                .collect::<BTreeSet<_>>(),
            views.button_ids
        );
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].macro_reference, "[3]!PublishPowerEastPL");
        assert_eq!(frames[1].macro_reference, "[2]!Button23_Click");
        assert_eq!(
            frames[0]
                .caption
                .split_ascii_whitespace()
                .collect::<Vec<_>>()
                .join(" "),
            "Publish Power East P&L"
        );
        assert_eq!(
            frames[1]
                .caption
                .split_ascii_whitespace()
                .collect::<Vec<_>>()
                .join(" "),
            "East link Macro"
        );
        assert!(
            frames[0].caption.contains('\n'),
            "Keep raw serialized caption whitespace"
        );
        assert_eq!(frames[0].geometry.width, 143.25);
        assert_eq!(frames[1].geometry.height, 33.0);
    }
    Ok(())
}

#[test]
fn unbound_labels_changed_templates_and_ambiguous_indices_are_rejected() -> Result<()> {
    let graph = graph()?;
    let views = mixed_button_note_vml::read(include_bytes!(
        "../fixtures/power-east-buttons-notes-18.vml"
    ))?;
    let actual = std::str::from_utf8(&views.buttons)?;
    for changed in [
        actual.replace("[2]!Button23_Click", "[0]!Button23_Click"),
        actual.replace("[2]!Button23_Click", "[1]!Button23_Click"),
        actual.replace("[2]!Button23_Click", "[02]!Button23_Click"),
        actual.replace("[2]!Button23_Click", "[2]!UnknownLabel"),
        actual.replace("[2]!Button23_Click", "[2]!Button23_Click()"),
        actual.replace("face=\"Arial\"", "face=\"Calibri\""),
        actual.replace("size=\"200\"", "size=\"220\""),
        actual.replace(
            "<v:textbox o:singleclick=\"f\">",
            "<v:textbox style=\"mso-direction-alt:auto\" o:singleclick=\"f\">",
        ),
        actual.replace("ObjectType=\"Button\"", "ObjectType=\"Checkbox\""),
        actual.replace("<v:fill", "<v:shadow/><v:fill"),
        actual.replace("urn:schemas-microsoft-com:vml", "urn:foreign"),
    ] {
        assert_ne!(changed, actual, "Negative control must mutate actual input");
        assert!(read_external_arial_vml(changed.as_bytes(), &graph).is_err());
    }
    let local = include_bytes!("../fixtures/acropora-form-buttons.vml");
    assert!(read_external_arial_vml(local, &graph).is_err());
    let mut missing = graph;
    missing.books[1].cache.defined_names.clear();
    assert!(read_external_arial_vml(&views.buttons, &missing).is_err());
    missing.books[1]
        .cache
        .defined_names
        .insert("Button23_Click".into());
    missing.books[0].external_index = 2;
    assert!(read_external_arial_vml(&views.buttons, &missing).is_err());
    Ok(())
}

#[test]
#[ignore = "Requires hash-bound POWER_EAST_CONTROL_PLAN and POWER_EAST_CONTROL_OUTPUT"]
fn actual_power_east_worksheet_control_bindings() -> Result<()> {
    use std::{fs::File, io::Read, path::PathBuf};
    use zip::ZipArchive;
    let plan: serde_json::Value =
        serde_json::from_slice(&std::fs::read(std::env::var("POWER_EAST_CONTROL_PLAN")?)?)?;
    let records = plan["records"]
        .as_array()
        .context("Actual inventory records missing")?;
    ensure!(
        records.len() == 4,
        "Expected both saved states of both PowerEast files"
    );
    let mut observations = Vec::new();
    for record in records {
        let source = PathBuf::from(record["source"].as_str().context("Source missing")?);
        let expected = record["sha256"].as_str().context("Source hash missing")?;
        ensure!(
            deltasieve_engine::reuse::file_sha256(&source)? == expected,
            "Actual workbook changed"
        );
        let mut archive = ZipArchive::new(File::open(&source)?)?;
        let graph = super::super::empty_external_cache_graph::read(&mut archive)?;
        let mut load = |name: &str, budget: u64| -> Result<Vec<u8>> {
            let mut entry = archive.by_name(name)?;
            ensure!(entry.size() <= budget, "Actual test part budget exceeded");
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes)?;
            Ok(bytes)
        };
        let sheet = load(
            record["part"].as_str().context("Worksheet part missing")?,
            1024 * 1024,
        )?;
        assert!(
            super::worksheet::read(&sheet).is_err(),
            "Local macro family must reject actual external controls"
        );
        let controls = super::worksheet::read_external_macro_buttons(&sheet, &graph)?;
        let text = std::str::from_utf8(&sheet)?;
        for changed in [
            text.replace(
                "<dataConsolidate/>",
                "<dataConsolidate><dataRefs/></dataConsolidate>",
            ),
            text.replace("type=\"noConversion\"", "type=\"fullwidthKatakana\""),
            text.replace("<oddHeader>", "<oddHeader>&amp;G"),
            text.replace("<printOptions ", "<printOptions unknown=\"1\" "),
        ] {
            assert_ne!(changed, text);
            assert!(
                super::worksheet::read_external_macro_buttons(changed.as_bytes(), &graph).is_err()
            );
        }
        let vml = mixed_button_note_vml::read(&load("xl/drawings/vmlDrawing1.vml", 1024 * 1024)?)?;
        let buttons = read_external_arial_vml(&vml.buttons, &graph)?;
        let drawings =
            super::read_external_arial_drawing(&load("xl/drawings/drawing1.xml", 1024 * 1024)?)?;
        ensure!(
            controls.controls.len() == 2 && buttons.len() == 2 && drawings.len() == 2,
            "Incomplete actual button representations"
        );
        for control in &controls.controls {
            let button = buttons
                .iter()
                .find(|frame| frame.shape_id == control.shape_id)
                .context("VML identity missing")?;
            let drawing = drawings
                .iter()
                .find(|frame| frame.shape_id == control.shape_id)
                .context("DrawingML identity missing")?;
            ensure!(
                control.name == drawing.name && control.macro_reference == button.macro_reference,
                "Actual control identity or action differs across representations"
            );
            // VML HTML collapses ASCII whitespace; raw caption bytes remain in each frame.
            ensure!(
                button
                    .caption
                    .split_ascii_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    == drawing.caption,
                "Actual caption differs after HTML whitespace collapse"
            );
        }
        observations.push(serde_json::json!({"source_sha256": expected, "controls": controls, "buttons": buttons, "drawings": drawings, "note_count": vml.note_ids.len()}));
    }
    std::fs::write(
        std::env::var("POWER_EAST_CONTROL_OUTPUT")?,
        serde_json::to_vec_pretty(&observations)?,
    )?;
    Ok(())
}

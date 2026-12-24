//! Close package relationships before exposing bounded static drawing frames.
//! Native correspondence and padded containment remain separate prerequisites.
use super::{attributes, mixed_static_frames, namespaces::Namespaces, Relationship};
use crate::regression::{
    office_plan::formula_worksheet_parts,
    streaming_xml::{self, Event},
    xml_views::{Kind, Reader, Tag},
};
use anyhow::{ensure, Context, Result};
use std::{collections::BTreeSet, fs::File, io::Read, path::Path};
use zip::ZipArchive;

const PACKAGE_REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const OFFICE_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const SHEET: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const DRAWING: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const THEME_FAMILY: &str = "http://schemas.microsoft.com/office/thememl/2012/main";
const THEME_FAMILY_EXTENSION: &str = "{05A4C25C-085E-4340-85A3-A5531E510DB2}";

pub(in crate::regression::targeted_comparison) fn read(
    path: &Path,
    sheet: &str,
) -> Result<Vec<mixed_static_frames::Frame>> {
    let mut archive = ZipArchive::new(File::open(path)?)?;
    let mut names = BTreeSet::new();
    ensure!(
        archive.len() <= 100_000,
        "Mixed drawing package exceeds entry budget"
    );
    for index in 0..archive.len() {
        let entry = archive.by_index(index)?;
        ensure!(
            names.insert(entry.name().to_owned()),
            "Ambiguous mixed drawing package parts"
        );
    }
    let parts: Vec<_> = formula_worksheet_parts(&mut archive)?
        .into_iter()
        .filter_map(|(name, part)| (name == sheet).then_some(part))
        .collect();
    ensure!(
        parts.len() == 1,
        "Mixed drawing worksheet is missing or ambiguous"
    );
    let part = &parts[0];
    let worksheet = read_xml_part(&mut archive, part, 32 * 1024 * 1024)?;
    let drawing_id = worksheet_drawing(&worksheet)?;
    let worksheet_relationships = relationships(&mut archive, part)?;
    let hyperlinks = super::passive_cell_hyperlinks::read(
        &mut archive,
        part,
        &worksheet_relationships,
    )?;
    for (id, relation) in &worksheet_relationships {
        ensure!(
            (id == &drawing_id && is_internal(relation, "drawing"))
                || is_internal(relation, "printerSettings")
                || hyperlinks.contains(id),
            "Mixed worksheet has an unqualified relationship"
        );
    }
    let drawing = worksheet_relationships
        .get(&drawing_id)
        .context("Mixed drawing relationship missing")?;
    ensure!(
        is_internal(drawing, "drawing"),
        "Unsupported mixed drawing relationship"
    );
    let bytes = read_xml_part(&mut archive, &drawing.target, 1024 * 1024)?;
    let theme = read_closed_theme(&mut archive)?;
    let frames = match mixed_static_frames::read(&bytes) {
        Ok(frames) => frames,
        Err(explicit_error) => {
            let styles = super::drawing_style_bounds::read(&theme)?;
            mixed_static_frames::read_with_theme(&bytes, &styles)
                .with_context(|| format!("Explicit frame family rejected: {explicit_error:#}; themed family rejected"))?
        }
    };
    let images = relationships(&mut archive, &drawing.target)?;
    let used: BTreeSet<_> = frames
        .iter()
        .filter_map(|frame| frame.image_relationship.as_deref())
        .collect();
    ensure!(
        used.len() == images.len() && images.keys().all(|id| used.contains(id.as_str())),
        "Mixed drawing contains unmatched image relationships"
    );
    for relation in images.values() {
        ensure!(
            is_internal(relation, "image"),
            "Non-raster or external mixed image relationship"
        );
        let bytes = read_part(&mut archive, &relation.target, 8 * 1024 * 1024)?;
        // This first family deliberately supports JPEG only. Vector, animated,
        // linked, and other image containers retain their existing fallback.
        ensure!(
            bytes.starts_with(&[0xff, 0xd8]) && bytes.ends_with(&[0xff, 0xd9]),
            "Mixed image is not a closed JPEG stream"
        );
        let reader = image::ImageReader::new(std::io::Cursor::new(&bytes)).with_guessed_format()?;
        ensure!(
            reader.format() == Some(image::ImageFormat::Jpeg),
            "Mixed image is not JPEG"
        );
        let (width, height) = reader.into_dimensions()?;
        ensure!(
            width > 0 && height > 0 && u64::from(width) * u64::from(height) <= 32_000_000,
            "Mixed image exceeds raster dimensions budget"
        );
        ensure!(
            relationships(&mut archive, &relation.target)?.is_empty(),
            "Mixed raster image has relationships"
        );
    }
    Ok(frames)
}

fn read_closed_theme(archive: &mut ZipArchive<File>) -> Result<Vec<u8>> {
    let workbook_relationships = relationships(archive, "xl/workbook.xml")?;
    let themes: Vec<_> = workbook_relationships
        .values()
        .filter(|relation| relation.kind.ends_with("/theme"))
        .collect();
    ensure!(
        themes.len() == 1 && is_internal(themes[0], "theme"),
        "Missing, external, or ambiguous mixed drawing theme"
    );
    let theme = read_xml_part(archive, &themes[0].target, 1024 * 1024)?;
    empty_theme_defaults(&theme)?;
    ensure!(
        relationships(archive, &themes[0].target)?.is_empty(),
        "Mixed drawing theme has unqualified relationships"
    );
    Ok(theme)
}

#[cfg(test)]
#[path = "mixed_static_package_link_tests.rs"]
mod link_tests;

fn is_internal(relation: &Relationship, kind: &str) -> bool {
    !relation.external
        && relation.kind == format!("{OFFICE_REL}/{kind}")
        && relation.element_namespace.as_deref() == Some(PACKAGE_REL)
}

fn read_part(archive: &mut ZipArchive<File>, part: &str, budget: u64) -> Result<Vec<u8>> {
    let mut entry = archive.by_name(part)?;
    ensure!(
        entry.size() <= budget,
        "Mixed drawing part exceeds byte budget"
    );
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn read_xml_part(archive: &mut ZipArchive<File>, part: &str, budget: u64) -> Result<Vec<u8>> {
    let bytes = read_part(archive, part, budget)?;
    super::super::shared_string_append::require_known_processing_instructions(&bytes)?;
    Ok(bytes)
}

pub(super) fn relationships(
    archive: &mut ZipArchive<File>,
    part: &str,
) -> Result<std::collections::BTreeMap<String, Relationship>> {
    let (directory, file) = part
        .rsplit_once('/')
        .context("Mixed part directory missing")?;
    let name = format!("{directory}/_rels/{file}.rels");
    match archive.by_name(&name) {
        Ok(_) => {}
        Err(zip::result::ZipError::FileNotFound) => return Ok(Default::default()),
        Err(error) => return Err(error.into()),
    }
    let bytes = read_xml_part(archive, &name, 1024 * 1024)?;
    streaming_xml::scan(bytes.as_slice(), |event| match event {
        Event::Text(bytes) => {
            ensure!(bytes.iter().all(u8::is_ascii_whitespace), "Unexpected relationship text");
            Ok(())
        }
        Event::Cdata(_) => anyhow::bail!("Unsupported relationship CDATA"),
        _ => Ok(()),
    })?;
    let mut reader = Reader::<64>::new(&bytes)?;
    let mut namespace = Namespaces::default();
    let mut root = false;
    while let Some(tag) = reader.next()? {
        namespace.observe(tag)?;
        if tag.kind == Kind::End {
            continue;
        }
        ensure!(
            namespace.element(tag.name)?.as_deref() == Some(PACKAGE_REL),
            "Foreign mixed relationship namespace"
        );
        ensure!(
            (tag.depth == 0 && tag.local() == b"Relationships" && !root)
                || (tag.depth == 1 && tag.local() == b"Relationship" && root),
            "Unknown mixed relationship element"
        );
        root = true;
        for key in attributes(tag.attrs)?
            .keys()
            .filter(|key| key.as_str() != "xmlns" && !key.starts_with("xmlns:"))
        {
            ensure!(
                tag.depth == 1 && matches!(key.as_str(), "Id" | "Type" | "Target" | "TargetMode"),
                "Unknown mixed relationship attribute"
            );
        }
    }
    ensure!(root, "Empty mixed relationship document");
    super::read_relationships(archive, part)
}

fn worksheet_drawing(bytes: &[u8]) -> Result<String> {
    let mut reader = Reader::<64>::new(bytes)?;
    let mut namespace = Namespaces::default();
    let mut drawing = None;
    let mut root = false;
    while let Some(tag) = reader.next()? {
        namespace.observe(tag)?;
        if tag.kind == Kind::End {
            continue;
        }
        ensure!(
            namespace.element(tag.name)?.as_deref() == Some(SHEET),
            "Foreign mixed worksheet namespace"
        );
        if tag.depth == 0 {
            ensure!(
                tag.local() == b"worksheet" && !root,
                "Unknown mixed worksheet root"
            );
            root = true;
        }
        // Unknown extensions, alternate representations, controls, VML and OLE
        // must never disappear behind a successful DrawingML parser.
        ensure!(
            !matches!(
                tag.local(),
                b"extLst"
                    | b"legacyDrawing"
                    | b"legacyDrawingHF"
                    | b"oleObjects"
                    | b"oleObject"
                    | b"controls"
                    | b"control"
                    | b"picture"
                    | b"webPublishItems"
            ),
            "Additional mixed worksheet object source"
        );
        if tag.depth == 1 {
            ensure!(
                matches!(
                    tag.local(),
                    b"sheetPr"
                        | b"dimension"
                        | b"sheetViews"
                        | b"sheetFormatPr"
                        | b"cols"
                        | b"sheetData"
                        | b"mergeCells"
                        | b"hyperlinks"
                        | b"printOptions"
                        | b"pageMargins"
                        | b"pageSetup"
                        | b"headerFooter"
                        | b"ignoredErrors"
                        | b"drawing"
                ),
                "Unknown mixed worksheet section"
            );
        }
        if tag.local() == b"drawing" {
            ensure!(
                tag.depth == 1 && drawing.is_none(),
                "Ambiguous mixed worksheet drawing"
            );
            ensure!(
                namespace.element(b"r:id")?.as_deref() == Some(OFFICE_REL),
                "Unknown mixed drawing ID namespace"
            );
            let attrs = attributes(tag.attrs)?;
            ensure!(
                attrs
                    .keys()
                    .filter(|key| !key.starts_with("xmlns"))
                    .all(|key| key == "r:id"),
                "Unknown mixed drawing attribute"
            );
            drawing = Some(
                attrs
                    .get("r:id")
                    .context("Mixed drawing ID missing")?
                    .clone(),
            );
        }
    }
    ensure!(root, "Mixed worksheet root missing");
    drawing.context("Mixed worksheet drawing missing")
}

fn empty_theme_defaults(bytes: &[u8]) -> Result<()> {
    let mut reader = Reader::<64>::new(bytes)?;
    let mut namespace = Namespaces::default();
    let mut sections = BTreeSet::new();
    let mut default_section = false;
    while let Some(tag) = reader.next()? {
        namespace.observe(tag)?;
        if tag.kind == Kind::End {
            continue;
        }
        ensure!(
            namespace.element(tag.name)?.as_deref() == Some(DRAWING),
            "Foreign mixed theme namespace"
        );
        if tag.depth == 1 && tag.local() == b"extLst" {
            ensure!(
                sections.insert("extLst".into()),
                "Duplicate theme extension list"
            );
            read_theme_family_extension(&mut reader, &mut namespace, bytes, tag)?;
            continue;
        }
        ensure!(
            !matches!(tag.local(), b"extLst" | b"themeOverride"),
            "Unknown mixed theme extension"
        );
        if tag.depth == 0 {
            ensure!(tag.local() == b"theme", "Unknown mixed theme root");
        } else if tag.depth == 1 {
            ensure!(
                !sections.contains("extLst"),
                "Theme section follows extension list"
            );
            let local = std::str::from_utf8(tag.local())?.to_owned();
            ensure!(
                matches!(
                    local.as_str(),
                    "themeElements" | "objectDefaults" | "extraClrSchemeLst"
                ) && sections.insert(local.clone()),
                "Unknown or duplicate mixed theme section"
            );
            default_section = local != "themeElements";
            if default_section {
                ensure!(
                    attributes(tag.attrs)?
                        .keys()
                        .all(|key| key.starts_with("xmlns")),
                    "Unknown mixed theme default attribute"
                );
            }
        } else {
            ensure!(
                !default_section,
                "Mixed theme has object defaults or extra color schemes"
            );
        }
    }
    ensure!(
        sections.contains("themeElements") && sections.contains("objectDefaults"),
        "Explicit empty mixed theme defaults missing"
    );
    Ok(())
}

fn next_theme_extension_tag<'a>(
    reader: &mut Reader<'a, 64>,
    namespace: &mut Namespaces,
    bytes: &'a [u8],
    cursor: &mut usize,
) -> Result<Tag<'a>> {
    let tag = reader
        .next()?
        .context("Incomplete theme-family extension")?;
    ensure!(
        bytes[*cursor..tag.start]
            .iter()
            .all(u8::is_ascii_whitespace),
        "Text or markup outside the closed theme-family structure"
    );
    *cursor = tag.end;
    namespace.observe(tag)?;
    Ok(tag)
}

fn is_theme_guid(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 38
        && bytes[0] == b'{'
        && bytes[37] == b'}'
        && bytes[1..37].iter().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                *byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        })
}

fn is_namespace_declaration(name: &str) -> bool {
    name == "xmlns" || name.starts_with("xmlns:")
}

fn read_theme_family_extension<'a>(
    reader: &mut Reader<'a, 64>,
    namespace: &mut Namespaces,
    bytes: &'a [u8],
    list: Tag<'a>,
) -> Result<()> {
    // This closes a metadata leaf, not arbitrary future theme extensions.
    // Actual theme content, package dependencies and native frame checks remain significant.
    ensure!(list.kind == Kind::Start, "Empty theme extension list");
    ensure!(
        attributes(list.attrs)?
            .keys()
            .all(|key| is_namespace_declaration(key)),
        "Unknown theme extension-list attribute"
    );
    let mut cursor = list.end;
    let extension = next_theme_extension_tag(reader, namespace, bytes, &mut cursor)?;
    ensure!(
        extension.depth == 2
            && extension.kind == Kind::Start
            && extension.local() == b"ext"
            && namespace.element(extension.name)?.as_deref() == Some(DRAWING),
        "Expected one theme-family extension"
    );
    let attrs = attributes(extension.attrs)?;
    let actual: Vec<_> = attrs
        .keys()
        .filter(|key| !is_namespace_declaration(key))
        .collect();
    ensure!(
        actual.len() == 1 && attrs.get("uri").map(String::as_str) == Some(THEME_FAMILY_EXTENSION),
        "Unknown theme-family extension URI or attributes"
    );
    let family = next_theme_extension_tag(reader, namespace, bytes, &mut cursor)?;
    ensure!(
        family.depth == 3
            && family.kind == Kind::Empty
            && family.local() == b"themeFamily"
            && namespace.element(family.name)?.as_deref() == Some(THEME_FAMILY),
        "Expected an empty, namespaced theme-family leaf"
    );
    let attrs = attributes(family.attrs)?;
    let actual: BTreeSet<_> = attrs
        .keys()
        .filter(|key| !is_namespace_declaration(key))
        .map(String::as_str)
        .collect();
    ensure!(
        actual == BTreeSet::from(["name", "id", "vid"]),
        "Unknown theme-family attributes"
    );
    ensure!(
        attrs.get("name").is_some_and(|name| !name.is_empty()
            && name.len() <= 256
            && !name.chars().any(char::is_control))
            && attrs.get("id").is_some_and(|id| is_theme_guid(id))
            && attrs.get("vid").is_some_and(|id| is_theme_guid(id)),
        "Invalid theme-family identifiers"
    );
    // Reader already matches exact opening/closing QNames. End-tag namespace
    // scopes have been popped; resolving them again rejects local declarations.
    let closing_extension = next_theme_extension_tag(reader, namespace, bytes, &mut cursor)?;
    ensure!(
        closing_extension.depth == 2
            && closing_extension.kind == Kind::End
            && closing_extension.local() == b"ext",
        "Additional theme-family extension content"
    );
    let closing_list = next_theme_extension_tag(reader, namespace, bytes, &mut cursor)?;
    ensure!(
        closing_list.depth == 1
            && closing_list.kind == Kind::End
            && closing_list.local() == b"extLst",
        "Additional theme extension content"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theme_with_family() -> String {
        format!(
            "<a:theme xmlns:a=\"{DRAWING}\" xmlns:t=\"{THEME_FAMILY}\"><a:themeElements/><a:objectDefaults/><a:extraClrSchemeLst/><a:extLst><a:ext uri=\"{THEME_FAMILY_EXTENSION}\"><t:themeFamily name=\"Office 2013 - 2022 Theme\" id=\"{{62F939B6-93AF-4DB8-9C6B-D6C7DFDC589F}}\" vid=\"{{4A3C46E8-61CC-4603-A589-7422A47A8E4A}}\"/></a:ext></a:extLst></a:theme>"
        )
    }

    #[test]
    fn accepts_only_the_closed_theme_family_leaf() -> Result<()> {
        let theme = theme_with_family();
        empty_theme_defaults(theme.as_bytes())?;
        let renamed_prefix = theme
            .replace("xmlns:t=", "xmlns:family=")
            .replace("<t:", "<family:");
        empty_theme_defaults(renamed_prefix.as_bytes())?;
        Ok(())
    }

    #[test]
    fn accepts_locally_declared_and_rebound_extension_prefixes() -> Result<()> {
        let theme = theme_with_family();
        let local_list = theme
            .replace("<a:extLst>", &format!("<p:extLst xmlns:p=\"{DRAWING}\">"))
            .replace("</a:extLst>", "</p:extLst>");
        empty_theme_defaults(local_list.as_bytes())?;
        let local_extension = theme
            .replace("<a:ext uri=", &format!("<p:ext xmlns:p=\"{DRAWING}\" uri="))
            .replace("</a:ext>", "</p:ext>");
        empty_theme_defaults(local_extension.as_bytes())?;
        let rebound_parent = local_list.replace("<a:theme ", "<a:theme xmlns:p=\"urn:parent\" ");
        empty_theme_defaults(rebound_parent.as_bytes())?;
        let malformed = local_extension.replace("</p:ext>", "</p:other>");
        assert!(empty_theme_defaults(malformed.as_bytes()).is_err());
        let wrong_namespace =
            local_extension.replace(&format!("xmlns:p=\"{DRAWING}\""), "xmlns:p=\"urn:foreign\"");
        assert!(empty_theme_defaults(wrong_namespace.as_bytes()).is_err());
        Ok(())
    }

    #[test]
    fn rejects_theme_family_extensions_and_ambiguous_metadata() {
        let theme = theme_with_family();
        let family = theme
            .split("<t:themeFamily")
            .nth(1)
            .unwrap()
            .split("/>")
            .next()
            .unwrap();
        let empty_family = format!("<t:themeFamily{family}/>");
        for (old, new) in [
            (
                THEME_FAMILY_EXTENSION,
                "{00000000-0000-0000-0000-000000000000}",
            ),
            (THEME_FAMILY, "urn:unknown-theme-family"),
            ("name=\"Office 2013 - 2022 Theme\"", "name=\"\""),
            ("name=\"Office 2013 - 2022 Theme\"", "unknown=\"1\""),
            (
                "id=\"{62F939B6-93AF-4DB8-9C6B-D6C7DFDC589F}\"",
                "id=\"not-a-guid\"",
            ),
            ("vid=\"{4A3C46E8-61CC-4603-A589-7422A47A8E4A}\"", ""),
            ("<a:extLst>", "<a:extLst unknown=\"1\">"),
            ("<a:ext uri=", "<a:ext unknown=\"1\" uri="),
            (
                "<t:themeFamily name=",
                "<t:themeFamily xmlnsEvil=\"1\" name=",
            ),
            ("</a:ext>", "text</a:ext>"),
            ("</a:ext>", "<![CDATA[text]]></a:ext>"),
            ("</a:extLst>", "<a:ext uri=\"unknown\"/></a:extLst>"),
            ("</a:theme>", "<a:extraClrSchemeLst/></a:theme>"),
            (
                "<a:objectDefaults/>",
                "<a:objectDefaults><a:spDef/></a:objectDefaults>",
            ),
        ] {
            assert!(
                empty_theme_defaults(theme.replace(old, new).as_bytes()).is_err(),
                "Accepted {new}"
            );
        }
        for replacement in [
            empty_family.repeat(2),
            empty_family.replace("/>", "><a:extLst/></t:themeFamily>"),
            empty_family.replace("/>", "></t:themeFamily>"),
        ] {
            assert!(
                empty_theme_defaults(theme.replace(&empty_family, &replacement).as_bytes())
                    .is_err()
            );
        }
    }

    #[test]
    fn rejects_nonempty_or_extended_theme_defaults() {
        let theme = format!("<a:theme xmlns:a=\"{DRAWING}\"><a:themeElements/><a:objectDefaults/><a:extraClrSchemeLst/></a:theme>");
        assert!(empty_theme_defaults(theme.as_bytes()).is_ok());
        for replacement in [
            "<a:objectDefaults><a:spDef/></a:objectDefaults>",
            "<a:objectDefaults unknown=\"1\"/>",
            "<a:extLst/>",
        ] {
            assert!(empty_theme_defaults(
                theme.replace("<a:objectDefaults/>", replacement).as_bytes()
            )
            .is_err());
        }
    }

    #[test]
    fn rejects_additional_worksheet_object_sources() {
        let sheet = format!("<worksheet xmlns=\"{SHEET}\" xmlns:r=\"{OFFICE_REL}\"><sheetData/><drawing r:id=\"rId1\"/></worksheet>");
        assert_eq!(worksheet_drawing(sheet.as_bytes()).unwrap(), "rId1");
        for added in [
            "<legacyDrawing r:id=\"rId2\"/>",
            "<oleObjects/>",
            "<controls/>",
            "<extLst/>",
            "<drawing r:id=\"rId3\"/>",
            "<unknown/>",
        ] {
            let changed = sheet.replace("</worksheet>", &format!("{added}</worksheet>"));
            assert!(
                worksheet_drawing(changed.as_bytes()).is_err(),
                "Accepted {added}"
            );
        }
    }

    #[test]
    #[ignore = "Requires the hash-bound recorded workbook supplied by the experiment runner"]
    fn reads_recorded_mixed_static_package() -> Result<()> {
        let path = std::env::var("DELTASIEVE_MIXED_STATIC_WORKBOOK")?;
        assert_eq!(read(Path::new(&path), "GENESIS-Online")?.len(), 4);
        Ok(())
    }

    #[test]
    #[ignore = "Requires the hash-bound five-object theme-family workbook"]
    fn reads_recorded_theme_family_package() -> Result<()> {
        let path = std::env::var("DELTASIEVE_THEME_FAMILY_WORKBOOK")?;
        assert_eq!(read(Path::new(&path), "GENESIS-Online")?.len(), 5);
        Ok(())
    }

    #[test]
    #[ignore = "Requires independently hash-bound package mutations supplied by the experiment runner"]
    fn rejects_recorded_package_counterexamples() -> Result<()> {
        let manifest = std::env::var("DELTASIEVE_MIXED_STATIC_PACKAGE_CONTROLS")?;
        let controls: serde_json::Value = serde_json::from_slice(&std::fs::read(manifest)?)?;
        let records = controls
            .as_array()
            .context("Package control records missing")?;
        ensure!(records.len() >= 12, "Insufficient package controls");
        for record in records {
            let path = record["path"]
                .as_str()
                .context("Package control path missing")?;
            assert!(
                read(Path::new(path), "GENESIS-Online").is_err(),
                "Accepted package counterexample: {}",
                record["label"]
            );
        }
        Ok(())
    }
}

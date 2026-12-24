//! Qualify stored alternate views separately from the active sheetView.
use crate::regression::{
    streaming_xml::Event,
    xml_views::{Attributes, Kind, Tag},
};
use anyhow::Result;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const ICON_NAMESPACE: &[u8] =
    b"http://schemas.microsoft.com/office/spreadsheetml/2023/showDataTypeIcons";
const ICON_EXTENSION: &[u8] = b"{a3c15fd4-4149-4032-8f15-062bd4999b60}";

pub(super) struct StoredViews {
    namespaces: BTreeMap<Vec<u8>, Vec<u8>>,
    scoped_icon_prefix: Option<Vec<u8>>,
    inside_header_footer: bool,
    inside_footer_text: bool,
    inside_column_breaks: bool,
    metadata: Sha256,
    inside: bool,
    present: bool,
    supported: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::regression::xml_views::Reader;

    #[test]
    fn stored_view_options_require_known_scoped_markup_and_namespaces() -> Result<()> {
        for (attribute, child, namespace, expected) in [
            ("", "", ICON_NAMESPACE, true),
            ("showFormulas=\"1\" scale=\"400\"", "", ICON_NAMESPACE, true),
            ("future=\"1\"", "", ICON_NAMESPACE, false),
            ("", "<future/>", ICON_NAMESPACE, false),
            ("", "", b"urn:unknown".as_slice(), false),
        ] {
            let xml = format!(
                r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:icons="{}"><sheetViews><sheetView showFormulas="1"/></sheetViews><customSheetViews><customSheetView guid="fixture" {attribute}><selection activeCell="A1"/>{child}<extLst><ext uri="{{a3c15fd4-4149-4032-8f15-062bd4999b60}}"><icons:showDataTypeIconsCustomSheetView visible="0"/></ext></extLst></customSheetView></customSheetViews></worksheet>"#,
                std::str::from_utf8(namespace)?,
            );
            let mut views = StoredViews::default();
            let mut reader = Reader::<32>::new(xml.as_bytes())?;
            while let Some(tag) = reader.next()? {
                let inside = views.observe(&Event::Tag(tag))?;
                if tag.name == b"sheetView" {
                    assert!(!inside, "An active view must remain in layout selection");
                }
            }
            assert_eq!(views.qualified(), expected);
            assert_eq!(views.supported(), expected);
        }
        Ok(())
    }

    #[test]
    fn a_nested_namespace_rebinding_retains_the_fallback() -> Result<()> {
        let xml = br#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:icons="http://schemas.microsoft.com/office/spreadsheetml/2023/showDataTypeIcons"><customSheetViews><customSheetView guid="fixture"><extLst><ext uri="{a3c15fd4-4149-4032-8f15-062bd4999b60}"><icons:showDataTypeIconsCustomSheetView xmlns:icons="urn:unknown" visible="0"/></ext></extLst></customSheetView></customSheetViews></worksheet>"#;
        let mut reader = Reader::<32>::new(xml)?;
        let mut views = StoredViews::default();
        while let Some(tag) = reader.next()? {
            views.observe(&Event::Tag(tag))?;
        }
        assert!(!views.supported());
        assert!(!views.qualified());
        Ok(())
    }

    #[test]
    fn an_extension_local_icon_binding_does_not_escape_its_scope() -> Result<()> {
        for (second_extension, expected) in [
            ("", true),
            (
                r#"<ext uri="{a3c15fd4-4149-4032-8f15-062bd4999b60}"><icons:showDataTypeIconsCustomSheetView visible="0"/></ext>"#,
                false,
            ),
        ] {
            let xml = format!(
                r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
                    <customSheetViews><customSheetView guid="fixture"><extLst>
                        <ext uri="{{a3c15fd4-4149-4032-8f15-062bd4999b60}}"
                             xmlns:icons="http://schemas.microsoft.com/office/spreadsheetml/2023/showDataTypeIcons">
                            <icons:showDataTypeIconsCustomSheetView visible="0"/>
                        </ext>
                        {second_extension}
                    </extLst></customSheetView></customSheetViews>
                </worksheet>"#,
            );
            let mut reader = Reader::<32>::new(xml.as_bytes())?;
            let mut views = StoredViews::default();
            while let Some(tag) = reader.next()? {
                views.observe(&Event::Tag(tag))?;
            }
            assert_eq!(views.qualified(), expected);
        }
        Ok(())
    }

    fn scan_print_view(attributes: &str, body: &str) -> Result<StoredViews> {
        let xml = format!(
            r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"
                xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
                <sheetViews><sheetView showFormulas="1"/></sheetViews>
                <customSheetViews><customSheetView guid="fixture" {attributes}>
                    {body}
                </customSheetView></customSheetViews>
            </worksheet>"#,
        );
        let mut scanner = crate::regression::streaming_xml::Scanner::new();
        let mut views = StoredViews::default();
        for chunk in xml.as_bytes().chunks(7) {
            scanner.feed(chunk, |event| {
                let inside = views.observe(&event)?;
                if matches!(event, Event::Tag(tag) if tag.name == b"sheetView") {
                    assert!(!inside, "Active view must remain outside stored metadata");
                }
                Ok(())
            })?;
        }
        scanner.finish()?;
        Ok(views)
    }

    #[test]
    fn stored_print_text_is_scoped_and_retained_in_metadata() -> Result<()> {
        let mut digests = Vec::new();
        for footer in ["Printed: &amp;D &amp;T", "Different footer"] {
            let body = format!(
                r#"<pageSetup scale="62" r:id="rId1"/>
                    <headerFooter alignWithMargins="0"><oddFooter>{footer}</oddFooter></headerFooter>"#,
            );
            let views = scan_print_view(r#"fitToPage="1""#, &body)?;
            assert!(views.qualified());
            digests.push(views.metadata_digest());
        }
        assert_ne!(digests[0], digests[1]);
        for (attributes, body) in [
            (r#"fitToPage="future""#, ""),
            (r#"fitToPage="1""#, "unexpected text"),
            ("", "<oddFooter>unscoped</oddFooter>"),
            ("", "<extLst><oddFooter>wrong parent</oddFooter></extLst>"),
            ("", "<headerFooter><future>text</future></headerFooter>"),
            (
                "",
                "<headerFooter><oddFooter><future/></oddFooter></headerFooter>",
            ),
        ] {
            assert!(!scan_print_view(attributes, body)?.qualified());
        }
        Ok(())
    }

    #[test]
    fn stored_page_break_and_print_options_require_boolean_values() -> Result<()> {
        for value in ["0", "1", "false", "true"] {
            let attributes = format!(r#"showPageBreaks="{value}" printArea="{value}""#);
            let body =
                format!(r#"<printOptions horizontalCentered="{value}" gridLines="{value}"/>"#);
            assert!(scan_print_view(&attributes, &body)?.qualified());
        }
        for (attributes, body) in [
            (r#"showPageBreaks="future""#, ""),
            (r#"printArea="2""#, ""),
            ("", r#"<printOptions horizontalCentered="future"/>"#),
            ("", r#"<printOptions gridLines="2"/>"#),
            ("", r#"<printOptions gridLines="future"/>"#),
            ("", r#"<printOptions future="1"/>"#),
            (
                "",
                r#"<printOptions horizontalCentered="1"><future/></printOptions>"#,
            ),
            (
                "",
                r#"<extLst><printOptions horizontalCentered="1"/></extLst>"#,
            ),
            ("", r#"<extLst><printOptions gridLines="1"/></extLst>"#),
            ("", r#"<printOptions r:gridLines="1"/>"#),
        ] {
            assert!(!scan_print_view(attributes, body)?.qualified());
        }
        let before = scan_print_view(r#"showPageBreaks="0" printArea="0""#, "")?;
        let after = scan_print_view(r#"showPageBreaks="1" printArea="1""#, "")?;
        assert_ne!(before.metadata_digest(), after.metadata_digest());
        let before = scan_print_view("", r#"<printOptions gridLines="0"/>"#)?;
        let after = scan_print_view("", r#"<printOptions gridLines="1"/>"#)?;
        assert_ne!(before.metadata_digest(), after.metadata_digest());
        Ok(())
    }

    #[test]
    fn stored_hidden_flags_are_boolean_scoped_metadata() -> Result<()> {
        for attribute in ["hiddenColumns", "hiddenRows"] {
            let mut digests = Vec::new();
            for value in ["0", "1", "false", "true"] {
                let attributes = format!(r#"{attribute}="{value}""#);
                let views = scan_print_view(&attributes, "")?;
                assert!(views.qualified());
                digests.push(views.metadata_digest());
            }
            assert_ne!(digests[0], digests[1]);
            for value in ["2", "future", ""] {
                let attributes = format!(r#"{attribute}="{value}""#);
                assert!(!scan_print_view(&attributes, "")?.qualified());
            }
            let body = format!(r#"<selection {attribute}="1"/>"#);
            assert!(!scan_print_view("", &body)?.qualified());
            let attributes = format!(r#"r:{attribute}="1""#);
            assert!(!scan_print_view(&attributes, "")?.qualified());
        }
        Ok(())
    }

    #[test]
    fn stored_column_breaks_are_closed_print_metadata() -> Result<()> {
        let body = r#"<colBreaks count="1" manualBreakCount="1"><brk id="9" max="1048575" man="1"/></colBreaks>"#;
        let before = scan_print_view("", body)?;
        let after = scan_print_view("", &body.replace("id=\"9\"", "id=\"10\""))?;
        assert!(before.qualified() && after.qualified());
        assert_ne!(before.metadata_digest(), after.metadata_digest());
        for invalid in [
            body.replace("count=\"1\"", "count=\"future\""),
            body.replace("id=\"9\"", "id=\"-1\""),
            body.replace("max=\"1048575\"", "max=\"1048576\""),
            body.replace("man=\"1\"", "man=\"2\""),
            body.replace("<brk ", "<brk future=\"1\" "),
            body.replace("<brk ", "<brk xmlns=\"urn:unknown\" "),
            body.replace("<brk ", "<r:brk "),
            body.replace("</colBreaks>", "unexpected text</colBreaks>"),
            body.replace("</colBreaks>", "<future/></colBreaks>"),
            r#"<headerFooter><brk id="9"/></headerFooter>"#.into(),
            r#"<extLst><brk id="9"/></extLst>"#.into(),
            r#"<brk id="9"/>"#.into(),
        ] {
            assert!(
                !scan_print_view("", &invalid)?.qualified(),
                "Accepted {invalid}"
            );
        }
        // A real active-view break must remain outside stored metadata.
        let xml = br#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><colBreaks count="1"><brk id="9"/></colBreaks></worksheet>"#;
        let mut reader = Reader::<32>::new(xml)?;
        let mut views = StoredViews::default();
        while let Some(tag) = reader.next()? {
            assert!(!views.observe(&Event::Tag(tag))?);
        }
        assert!(!views.qualified());
        Ok(())
    }

    #[test]
    fn metadata_digest_retains_stored_attributes_and_namespace_context() -> Result<()> {
        let mut digests = Vec::new();
        for (namespace, formulas) in [("urn:a", "0"), ("urn:b", "0"), ("urn:a", "1")] {
            let xml = format!(
                r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"
                              xmlns:unused="{namespace}">
                    <customSheetViews>
                        <customSheetView guid="fixture" showFormulas="{formulas}"/>
                    </customSheetViews>
                </worksheet>"#,
            );
            let mut views = StoredViews::default();
            let mut reader = Reader::<32>::new(xml.as_bytes())?;
            while let Some(tag) = reader.next()? {
                views.observe(&Event::Tag(tag))?;
            }
            assert!(views.qualified());
            digests.push(views.metadata_digest());
        }
        assert_ne!(digests[0], digests[1]);
        assert_ne!(digests[0], digests[2]);
        Ok(())
    }
}

impl Default for StoredViews {
    fn default() -> Self {
        Self {
            namespaces: BTreeMap::new(),
            scoped_icon_prefix: None,
            inside_header_footer: false,
            inside_footer_text: false,
            inside_column_breaks: false,
            metadata: Sha256::new(),
            inside: false,
            present: false,
            supported: true,
        }
    }
}

impl StoredViews {
    pub fn metadata_digest(&self) -> Vec<u8> {
        if self.present {
            let mut metadata = self.metadata.clone();
            for (prefix, namespace) in &self.namespaces {
                metadata.update((prefix.len() as u64).to_le_bytes());
                metadata.update(prefix);
                metadata.update((namespace.len() as u64).to_le_bytes());
                metadata.update(namespace);
            }
            metadata.finalize().to_vec()
        } else {
            Vec::new()
        }
    }

    pub fn observe(&mut self, event: &Event<'_>) -> Result<bool> {
        let inside = self.observe_scope(event)?;
        if inside {
            super::xml_changes::hash_metadata_event(&mut self.metadata, event);
        }
        Ok(inside)
    }

    /// Return membership even for the closing tag. Unknown contents are retained
    /// through the caller's raw layout digest and conservative background bounds.
    fn observe_scope(&mut self, event: &Event<'_>) -> Result<bool> {
        let Event::Tag(tag) = event else {
            if self.inside {
                let bytes = match event {
                    Event::Text(bytes) | Event::Cdata(bytes) => bytes,
                    Event::Tag(_) => unreachable!(),
                };
                self.supported &=
                    self.inside_footer_text || bytes.iter().all(u8::is_ascii_whitespace);
            }
            return Ok(self.inside);
        };
        if tag.depth == 0 && tag.name == b"worksheet" && tag.kind != Kind::End {
            for attribute in Attributes::new(tag.attrs) {
                let (name, value) = attribute?;
                if name == b"xmlns" {
                    self.namespaces.insert(Vec::new(), value.to_vec());
                } else if let Some(prefix) = name.strip_prefix(b"xmlns:") {
                    self.namespaces.insert(prefix.to_vec(), value.to_vec());
                }
            }
        }
        if !self.inside {
            if tag.depth != 1 || tag.name != b"customSheetViews" || tag.kind == Kind::End {
                return Ok(false);
            }
            self.present = true;
            self.inside = tag.kind == Kind::Start;
            self.supported &= self
                .namespaces
                .get(b"".as_slice())
                .is_some_and(|namespace| {
                    namespace == b"http://schemas.openxmlformats.org/spreadsheetml/2006/main"
                });
            self.supported &= self.supported_tag(*tag)?;
            return Ok(true);
        }
        if tag.depth == 4
            && tag.name == b"ext"
            && tag.kind == Kind::Start
            && tag.attr(b"uri")? == Some(ICON_EXTENSION)
        {
            for attribute in Attributes::new(tag.attrs) {
                let (name, namespace) = attribute?;
                if let Some(prefix) = name.strip_prefix(b"xmlns:") {
                    if namespace == ICON_NAMESPACE && !self.namespaces.contains_key(prefix) {
                        if self.scoped_icon_prefix.is_some() {
                            self.supported = false;
                        } else {
                            self.namespaces.insert(prefix.to_vec(), namespace.to_vec());
                            self.scoped_icon_prefix = Some(prefix.to_vec());
                        }
                    }
                }
            }
        }
        self.supported &= self.supported_tag(*tag)?;
        if tag.depth == 3 && tag.name == b"colBreaks" {
            self.inside_column_breaks = tag.kind == Kind::Start;
        }
        if tag.depth == 3 && tag.name == b"headerFooter" {
            self.inside_header_footer = tag.kind == Kind::Start;
        }
        if tag.depth == 4 && self.inside_header_footer && is_footer_text(tag.name) {
            self.inside_footer_text = tag.kind == Kind::Start;
        }
        if tag.depth == 4 && tag.name == b"ext" && tag.kind == Kind::End {
            if let Some(prefix) = self.scoped_icon_prefix.take() {
                self.namespaces.remove(&prefix);
            }
        }
        if tag.depth == 1 && tag.kind == Kind::End {
            self.inside = false;
        }
        Ok(true)
    }

    pub fn supported(&self) -> bool {
        self.supported
            && !self.inside
            && self.scoped_icon_prefix.is_none()
            && !self.inside_header_footer
            && !self.inside_footer_text
            && !self.inside_column_breaks
    }

    pub fn qualified(&self) -> bool {
        self.present && self.supported()
    }

    fn supported_tag(&self, tag: Tag<'_>) -> Result<bool> {
        let attributes: &[&[u8]] = match (tag.depth, tag.name) {
            (1, b"customSheetViews") => &[],
            (2, b"customSheetView") => &[
                b"guid",
                b"showRuler",
                b"showPageBreaks",
                b"printArea",
                b"fitToPage",
                b"showAutoFilter",
                b"hiddenColumns",
                b"hiddenRows",
                b"scale",
                b"showFormulas",
                b"showGridLines",
                b"showRowCol",
                b"topLeftCell",
                b"view",
                b"state",
            ],
            (3, b"pane") if tag.kind == Kind::Empty => &[
                b"xSplit",
                b"ySplit",
                b"topLeftCell",
                b"activePane",
                b"state",
            ],
            (3, b"selection") if tag.kind == Kind::Empty => {
                &[b"pane", b"activeCell", b"activeCellId", b"sqref"]
            }
            (3, b"pageMargins") if tag.kind == Kind::Empty => {
                &[b"left", b"right", b"top", b"bottom", b"header", b"footer"]
            }
            (3, b"printOptions") if tag.kind == Kind::Empty => {
                // Stored print settings do not apply to the active sheet view.
                // Keep their bytes in the metadata digest even when qualified.
                &[b"horizontalCentered", b"gridLines"]
            }
            // These are unapplied stored print-view breaks. Preserve their
            // metadata digest; they do not give the active grid a painted edge.
            (3, b"colBreaks") => &[b"count", b"manualBreakCount"],
            (4, b"brk") if self.inside_column_breaks && tag.kind == Kind::Empty => {
                &[b"id", b"min", b"max", b"man", b"pt"]
            }
            (3, b"pageSetup") if tag.kind == Kind::Empty => &[
                b"paperSize",
                b"scale",
                b"orientation",
                b"verticalDpi",
                b"horizontalDpi",
                b"blackAndWhite",
                b"draft",
                b"firstPageNumber",
                b"useFirstPageNumber",
                b"fitToWidth",
                b"fitToHeight",
                b"copies",
            ],
            (3, b"headerFooter") => &[
                b"alignWithMargins",
                b"differentFirst",
                b"differentOddEven",
                b"scaleWithDoc",
            ],
            (4, name) if self.inside_header_footer && is_footer_text(name) => &[],
            (3, b"autoFilter") if tag.kind == Kind::Empty => &[b"ref"],
            (3, b"extLst") => &[],
            (4, b"ext") => {
                if tag.kind != Kind::End && tag.attr(b"uri")? != Some(ICON_EXTENSION) {
                    return Ok(false);
                }
                &[b"uri"]
            }
            (5, name) if tag.kind == Kind::Empty => {
                let Some(prefix) = name.strip_suffix(b":showDataTypeIconsCustomSheetView") else {
                    return Ok(false);
                };
                if !self.namespace_is(prefix, ICON_NAMESPACE)
                    || !matches!(
                        tag.attr(b"visible")?,
                        Some(b"0" | b"1" | b"true" | b"false")
                    )
                {
                    return Ok(false);
                }
                &[b"visible"]
            }
            _ => return Ok(false),
        };
        for attribute in Attributes::new(tag.attrs) {
            let (name, value) = attribute?;
            let declaration = if name == b"xmlns" {
                Some(b"".as_slice())
            } else {
                name.strip_prefix(b"xmlns:")
            };
            if let Some(prefix) = declaration {
                if !self.namespace_is(prefix, value) {
                    return Ok(false);
                }
            } else if matches!(tag.name, b"colBreaks" | b"brk") {
                if !attributes.contains(&name) {
                    return Ok(false);
                }
                if matches!(name, b"man" | b"pt") {
                    if !matches!(value, b"0" | b"1" | b"false" | b"true") {
                        return Ok(false);
                    }
                } else {
                    let limit = if matches!(name, b"min" | b"max") {
                        1_048_575
                    } else {
                        16_384
                    };
                    let number = std::str::from_utf8(value)
                        .ok()
                        .filter(|value| {
                            !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit())
                        })
                        .and_then(|value| value.parse::<u32>().ok());
                    if number.is_none_or(|number| number > limit) {
                        return Ok(false);
                    }
                }
            } else if attributes.contains(&name)
                && (matches!(
                    name,
                    b"fitToPage"
                        | b"showPageBreaks"
                        | b"printArea"
                        | b"hiddenColumns"
                        | b"hiddenRows"
                ) || tag.name == b"printOptions")
            {
                if !matches!(value, b"0" | b"1" | b"false" | b"true") {
                    return Ok(false);
                }
            } else if !attributes.contains(&name) {
                let relationship = tag.name == b"pageSetup"
                    && name.strip_suffix(b":id").is_some_and(|prefix| {
                        self.namespace_is(
                            prefix,
                            b"http://schemas.openxmlformats.org/officeDocument/2006/relationships",
                        )
                    });
                let revision = tag.name == b"autoFilter"
                    && name.strip_suffix(b":uid").is_some_and(|prefix| {
                        self.namespace_is(
                            prefix,
                            b"http://schemas.microsoft.com/office/spreadsheetml/2014/revision",
                        )
                    });
                if !relationship && !revision {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    fn namespace_is(&self, prefix: &[u8], namespace: &[u8]) -> bool {
        self.namespaces
            .get(prefix)
            .is_some_and(|value| value == namespace)
    }
}

/// Text here belongs to an unapplied stored print view, never the active sheet.
fn is_footer_text(name: &[u8]) -> bool {
    matches!(
        name,
        b"oddHeader"
            | b"oddFooter"
            | b"evenHeader"
            | b"evenFooter"
            | b"firstHeader"
            | b"firstFooter"
    )
}

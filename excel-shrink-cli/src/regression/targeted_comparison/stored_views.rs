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
            match event {
                Event::Tag(tag) => {
                    self.metadata.update([0, tag.kind as u8]);
                    self.metadata.update((tag.name.len() as u64).to_le_bytes());
                    self.metadata.update(tag.name);
                    self.metadata.update((tag.attrs.len() as u64).to_le_bytes());
                    self.metadata.update(tag.attrs);
                }
                Event::Text(bytes) => {
                    self.metadata.update([1]);
                    self.metadata.update((bytes.len() as u64).to_le_bytes());
                    self.metadata.update(bytes);
                }
                Event::Cdata(bytes) => {
                    self.metadata.update([2]);
                    self.metadata.update((bytes.len() as u64).to_le_bytes());
                    self.metadata.update(bytes);
                }
            }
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
                self.supported &= bytes.iter().all(u8::is_ascii_whitespace);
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
        self.supported && !self.inside && self.scoped_icon_prefix.is_none()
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
                b"showAutoFilter",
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
            (3, b"headerFooter") if tag.kind == Kind::Empty => &[
                b"alignWithMargins",
                b"differentFirst",
                b"differentOddEven",
                b"scaleWithDoc",
            ],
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

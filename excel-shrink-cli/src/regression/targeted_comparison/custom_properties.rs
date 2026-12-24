//! Worksheet custom properties store opaque metadata, not repeating cell paint.
//! Qualify their closed schema only for background bounds. Layout fingerprints,
//! package dependencies and rebuild blockers continue to retain this metadata.
use crate::regression::{
    streaming_xml::Event,
    xml_views::{Attributes, Kind},
};
use anyhow::Result;
use std::collections::BTreeSet;

pub(super) struct CustomProperties {
    worksheet_namespace: bool,
    relationship_namespace: bool,
    present: bool,
    inside: bool,
    supported: bool,
    names: BTreeSet<Vec<u8>>,
}

impl Default for CustomProperties {
    fn default() -> Self {
        Self {
            worksheet_namespace: false,
            relationship_namespace: false,
            present: false,
            inside: false,
            supported: true,
            names: BTreeSet::new(),
        }
    }
}

impl CustomProperties {
    /// Return subtree membership, independently of whether it has qualified.
    /// The caller must consult supported() after the complete stream was read.
    pub fn observe(&mut self, event: &Event<'_>) -> Result<bool> {
        let Event::Tag(tag) = event else {
            if self.inside {
                self.supported &= match event {
                    Event::Text(bytes) => bytes.iter().all(u8::is_ascii_whitespace),
                    _ => false,
                };
            }
            return Ok(self.inside);
        };
        if tag.depth == 0 && tag.kind == Kind::Start {
            self.worksheet_namespace = tag.name == b"worksheet"
                && tag.attr(b"xmlns")?
                    == Some(b"http://schemas.openxmlformats.org/spreadsheetml/2006/main");
            self.relationship_namespace = tag.attr(b"xmlns:r")?
                == Some(b"http://schemas.openxmlformats.org/officeDocument/2006/relationships");
        }
        if tag.depth == 1 && tag.local() == b"customProperties" {
            if tag.kind == Kind::End {
                self.supported &= self.inside && tag.name == b"customProperties";
                self.inside = false;
            } else {
                self.supported &= !self.present
                    && self.worksheet_namespace
                    && tag.name == b"customProperties"
                    && tag.attrs.iter().all(u8::is_ascii_whitespace);
                self.present = true;
                self.inside = tag.kind == Kind::Start;
            }
            return Ok(true);
        }
        if !self.inside {
            return Ok(false);
        }
        if tag.depth != 2 || tag.name != b"customPr" || tag.kind != Kind::Empty {
            self.supported = false;
            return Ok(true);
        }
        let mut attributes = BTreeSet::new();
        for attribute in Attributes::new(tag.attrs) {
            let (key, value) = attribute?;
            self.supported &= matches!(key, b"name" | b"r:id")
                && !value.is_empty()
                && attributes.insert(key);
        }
        self.supported &= self.relationship_namespace && attributes.len() == 2;
        if let Some(name) = tag.attr(b"name")? {
            self.supported &= self.names.insert(name.to_vec());
        }
        Ok(true)
    }

    pub fn supported(&self) -> bool {
        self.supported && !self.inside
    }

    pub fn qualified(&self) -> bool {
        self.present && self.supported()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_closed_metadata_shapes_qualify() -> Result<()> {
        for (metadata, expected) in [
            ("<customProperties/>", true),
            ("<customProperties><customPr name=\"GUID\" r:id=\"rId2\"/></customProperties>", true),
            ("<customProperties><customPr name=\"GUID\" r:id=\"rId2\"/><customPr name=\"Other\" r:id=\"rId3\"/></customProperties>", true),
            ("<customProperties future=\"1\"/>", false),
            ("<customProperties xmlns=\"urn:foreign\"/>", false),
            ("<customProperties><customPr name=\"GUID\"/></customProperties>", false),
            ("<customProperties><customPr name=\"GUID\" r:id=\"\"/></customProperties>", false),
            ("<customProperties><customPr name=\"GUID\" r:id=\"rId2\" ref=\"XFD1\"/></customProperties>", false),
            ("<customProperties><customPr xmlns:r=\"urn:foreign\" name=\"GUID\" r:id=\"rId2\"/></customProperties>", false),
            ("<customProperties><customPr name=\"GUID\" r:id=\"rId2\"><f>A1</f></customPr></customProperties>", false),
            ("<customProperties>unexpected</customProperties>", false),
            ("<customProperties><![CDATA[unexpected]]></customProperties>", false),
            ("<customProperties/><customProperties/>", false),
            ("<customProperties><customPr name=\"GUID\" r:id=\"rId2\"/><customPr name=\"GUID\" r:id=\"rId3\"/></customProperties>", false),
        ] {
            let xml = format!(r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">{metadata}<sheetData/></worksheet>"#);
            let mut observer = CustomProperties::default();
            crate::regression::streaming_xml::scan(xml.as_bytes(), |event| {
                observer.observe(&event)?;
                Ok(())
            })?;
            assert_eq!(observer.qualified(), expected, "{metadata}");
            assert_eq!(observer.supported(), expected, "{metadata}");
        }
        Ok(())
    }
}

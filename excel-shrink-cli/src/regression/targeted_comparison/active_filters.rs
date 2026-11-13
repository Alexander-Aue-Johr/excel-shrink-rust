//! Bound literal-list AutoFilters without treating their criteria as unchanged.
use super::content_bounds::Rectangle;
use crate::regression::{
    streaming_xml::Event,
    xml_views::{Attributes, Kind, Tag},
};
use anyhow::Result;
use sha2::{Digest, Sha256};

pub(super) struct ActiveFilter {
    inside: bool,
    present: bool,
    supported: bool,
    standard_namespace: bool,
    revision_namespace: bool,
    bounds: Option<Rectangle>,
    metadata: Sha256,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::regression::streaming_xml;

    #[test]
    fn literal_filter_bounds_reject_unknown_criteria_and_unbounded_ranges() -> Result<()> {
        for (reference, column, body, expected) in [
            (
                "A1:P202",
                "0",
                r#"<filters><filter val="08/28/00"/></filters>"#,
                true,
            ),
            (
                "A1:P202",
                "15",
                r#"<filters blank="1"><filter val="x"/></filters>"#,
                true,
            ),
            (
                "A1:P202",
                "16",
                r#"<filters><filter val="x"/></filters>"#,
                false,
            ),
            (
                "A1:P1048576",
                "0",
                r#"<filters><filter val="x"/></filters>"#,
                false,
            ),
            (
                "A1:P202",
                "0",
                r#"<dynamicFilter type="aboveAverage"/>"#,
                false,
            ),
            ("A1:P202", "0", r#"<filters blank="unknown"/>"#, false),
            (
                "A1:P202",
                "0",
                r#"<filters><filter val="x" future="1"/></filters>"#,
                false,
            ),
            (
                "A1:P202",
                "0",
                r#"<filters><filter val="x"/></filters><extLst/>"#,
                false,
            ),
        ] {
            let xml = format!(
                r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
                    <autoFilter ref="{reference}">
                        <filterColumn colId="{column}">{body}</filterColumn>
                    </autoFilter>
                </worksheet>"#,
            );
            let mut filter = ActiveFilter::default();
            streaming_xml::scan(xml.as_bytes(), |event| {
                filter.observe(&event)?;
                Ok(())
            })?;
            assert_eq!(filter.bounds().is_some(), expected);
            assert!(!filter.metadata_digest().is_empty());
        }
        Ok(())
    }

    #[test]
    fn stored_view_filters_are_outside_the_active_filter_scope() -> Result<()> {
        let xml = br#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
            <customSheetViews><customSheetView guid="fixture"><autoFilter ref="A1:P202"/></customSheetView></customSheetViews>
        </worksheet>"#;
        let mut filter = ActiveFilter::default();
        streaming_xml::scan(xml.as_slice(), |event| {
            assert!(!filter.observe(&event)?);
            Ok(())
        })?;
        assert!(filter.supported());
        assert!(filter.bounds().is_none());
        assert!(filter.metadata_digest().is_empty());
        Ok(())
    }

    #[test]
    fn empty_filter_audit_does_not_bypass_its_existing_qualification() -> Result<()> {
        let xml = br#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
            <autoFilter ref="A1:P202" future="1"/>
        </worksheet>"#;
        let mut filter = ActiveFilter::default();
        streaming_xml::scan(xml.as_slice(), |event| {
            assert!(!filter.observe(&event)?);
            Ok(())
        })?;
        assert!(filter.bounds().is_none());
        assert!(!filter.metadata_digest().is_empty());
        Ok(())
    }

    #[test]
    fn revision_identity_requires_the_expected_namespace() -> Result<()> {
        for (namespace, expected) in [
            (
                "http://schemas.microsoft.com/office/spreadsheetml/2014/revision",
                true,
            ),
            ("urn:unknown", false),
        ] {
            let xml = format!(
                r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"
                              xmlns:xr="{namespace}">
                    <autoFilter ref="A1:B8" xr:uid="fixture"><filterColumn colId="0">
                        <filters><filter val="x"/></filters>
                    </filterColumn></autoFilter>
                </worksheet>"#,
            );
            let mut filter = ActiveFilter::default();
            streaming_xml::scan(xml.as_bytes(), |event| {
                filter.observe(&event)?;
                Ok(())
            })?;
            assert_eq!(filter.bounds().is_some(), expected);
        }
        Ok(())
    }
}

impl Default for ActiveFilter {
    fn default() -> Self {
        Self {
            inside: false,
            present: false,
            supported: true,
            standard_namespace: false,
            revision_namespace: false,
            bounds: None,
            metadata: Sha256::new(),
        }
    }
}

impl ActiveFilter {
    pub fn metadata_digest(&self) -> Vec<u8> {
        if self.present {
            self.metadata.clone().finalize().to_vec()
        } else {
            Vec::new()
        }
    }

    pub fn observe(&mut self, event: &Event<'_>) -> Result<bool> {
        if let Event::Tag(tag) = event {
            if tag.depth == 1 && tag.name == b"autoFilter" && tag.kind == Kind::Empty {
                self.present = true;
                super::xml_changes::hash_metadata_event(&mut self.metadata, event);
                // Audit empty filters without bypassing their existing bounds check.
                return Ok(false);
            }
        }
        let inside = self.observe_scope(event)?;
        if inside {
            super::xml_changes::hash_metadata_event(&mut self.metadata, event);
        }
        Ok(inside)
    }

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
            self.standard_namespace = tag.attr(b"xmlns")?
                == Some(b"http://schemas.openxmlformats.org/spreadsheetml/2006/main");
            self.revision_namespace = tag.attr(b"xmlns:xr")?
                == Some(b"http://schemas.microsoft.com/office/spreadsheetml/2014/revision");
            for name in [b"xmlns".as_slice(), b"xmlns:xr".as_slice()] {
                let value = tag.attr(name)?.unwrap_or_default();
                self.metadata.update(name);
                self.metadata.update((value.len() as u64).to_le_bytes());
                self.metadata.update(value);
            }
        }
        if !self.inside {
            // Empty filters retain the existing independent qualification.
            if tag.depth != 1 || tag.name != b"autoFilter" || tag.kind != Kind::Start {
                return Ok(false);
            }
            self.supported &= !self.present && self.standard_namespace;
            self.present = true;
            self.inside = true;
            self.bounds = tag
                .attr(b"ref")?
                .and_then(|value| std::str::from_utf8(value).ok())
                .and_then(|value| Rectangle::parse(value).ok())
                .filter(|area| {
                    area.top > 0 && area.left > 0 && area.bottom < 1_048_576 && area.right <= 16_384
                });
            self.supported &= self.bounds.is_some();
        }
        self.supported &= self.supported_tag(*tag)?;
        if tag.depth == 1 && tag.name == b"autoFilter" && tag.kind == Kind::End {
            self.inside = false;
        }
        Ok(true)
    }

    pub fn supported(&self) -> bool {
        self.supported && !self.inside
    }

    pub fn bounds(&self) -> Option<Rectangle> {
        self.bounds.filter(|_| self.supported())
    }

    fn supported_tag(&self, tag: Tag<'_>) -> Result<bool> {
        let allowed: &[&[u8]] = match (tag.depth, tag.name) {
            (1, b"autoFilter") => &[b"ref"],
            (2, b"filterColumn") => {
                if tag.kind != Kind::End {
                    let column = tag
                        .attr(b"colId")?
                        .and_then(|value| std::str::from_utf8(value).ok())
                        .and_then(|value| value.parse::<u32>().ok());
                    if !column
                        .zip(self.bounds)
                        .is_some_and(|(column, area)| column < area.right - area.left + 1)
                    {
                        return Ok(false);
                    }
                }
                &[b"colId", b"hiddenButton", b"showButton"]
            }
            (3, b"filters") => &[b"blank"],
            (4, b"filter") if tag.kind == Kind::Empty && tag.attr(b"val")?.is_some() => &[b"val"],
            _ => return Ok(false),
        };
        for attribute in Attributes::new(tag.attrs) {
            let (name, value) = attribute?;
            if tag.name == b"autoFilter" && name == b"xr:uid" && self.revision_namespace {
                continue;
            }
            if !allowed.contains(&name) {
                return Ok(false);
            }
            if matches!(name, b"blank" | b"hiddenButton" | b"showButton")
                && !matches!(value, b"0" | b"1" | b"true" | b"false")
            {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

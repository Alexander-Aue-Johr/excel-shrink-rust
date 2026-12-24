//! Keep bounded merges separate from unknown output footprints.
use crate::regression::xml_views::{Attributes, Kind, Tag};
use anyhow::Result;
use crate::regression::targeted_comparison::content_bounds::Rectangle;

#[derive(Clone, Copy, Default)]
pub(super) struct DisplayExtent {
    unknown: bool,
    merges: Option<Rectangle>,
}

impl DisplayExtent {
    pub(super) fn observe(&mut self, tag: Tag<'_>) -> Result<()> {
        if !matches!(tag.kind, Kind::Start | Kind::Empty) {
            return Ok(());
        }
        if tag.local() != b"mergeCell" {
            self.unknown |= unmodeled_output(tag)?;
            return Ok(());
        }
        // Only a fully parsed standard rectangle can supply a finite footprint.
        for attribute in Attributes::new(tag.attrs) {
            let (name, _) = attribute?;
            if name != b"ref" {
                self.unknown = true;
                return Ok(());
            }
        }
        let rectangle = tag.attr(b"ref")?
            .and_then(|value| std::str::from_utf8(value).ok())
            .and_then(|value| Rectangle::parse(value).ok());
        let Some(rectangle) = rectangle else {
            self.unknown = true;
            return Ok(());
        };
        if rectangle.top == 0 || rectangle.left == 0
            || rectangle.bottom > 1_048_576 || rectangle.right > 16_384
        {
            self.unknown = true;
            return Ok(());
        }
        self.merges = Some(match self.merges {
            None => rectangle,
            Some(previous) => Rectangle {
                top: previous.top.min(rectangle.top),
                left: previous.left.min(rectangle.left),
                bottom: previous.bottom.max(rectangle.bottom),
                right: previous.right.max(rectangle.right),
            },
        });
        Ok(())
    }

    pub(super) fn unmodeled(&self) -> bool {
        self.unknown || self.merges.is_some()
    }

    pub(super) fn require_full(&mut self) {
        self.unknown = true;
    }

    /// Admit only merges already fully enclosed by serialized content bounds.
    /// Existing cell-stream interning still refuses every merged worksheet.
    pub(super) fn bounded_by(&self, content: Option<Rectangle>) -> bool {
        if self.unknown {
            return false;
        }
        match (self.merges, content) {
            (None, _) => true,
            (Some(merges), Some(content)) => {
                merges.top >= content.top && merges.left >= content.left
                    && merges.bottom <= content.bottom && merges.right <= content.right
            }
            (Some(_), None) => false,
        }
    }
}

fn unmodeled_output(tag: Tag<'_>) -> Result<bool> {
    if !matches!(tag.kind, Kind::Start | Kind::Empty) {
        return Ok(false);
    }
    if tag.local() == b"mergeCell" {
        return Ok(true);
    }
    if tag.local() == b"c" {
        // Rich/dynamic cell metadata needs its own output-footprint proof.
        return Ok(tag.attr(b"cm")?.is_some() || tag.attr(b"vm")?.is_some());
    }
    if tag.local() != b"f" {
        return Ok(false);
    }
    let allowed: &[&[u8]] = match tag.attr(b"t")? {
        None | Some(b"normal") => &[b"t"],
        Some(b"shared") => &[b"t", b"si", b"ref"],
        _ => return Ok(true),
    };
    for attribute in Attributes::new(tag.attrs) {
        let (name, _) = attribute?;
        if !allowed.contains(&name) {
            return Ok(true);
        }
    }
    Ok(false)
}

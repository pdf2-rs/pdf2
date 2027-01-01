//! Document-wide link annotation presence check.
//!
//! Answers whether [`Document::links`] would be non-empty without decoding and
//! retaining every link and its action. The walk stops at the first link
//! annotation and shares the annotation entry and aggregate ceilings of the
//! collection readers.

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::Object;

impl Document {
    /// Whether any page carries a link annotation.
    ///
    /// Equivalent to checking whether [`Document::links`] is empty, but stops
    /// at the first link annotation instead of decoding all of them. The
    /// per-page annotation entry ceiling and the aggregate annotation ceiling
    /// apply, and a malformed annotation encountered before the first link
    /// reports the same error as [`Document::links`].
    pub fn has_links(&self) -> Result<bool> {
        self.with_pages(|pages| {
            let mut scanned = 0usize;
            for page in pages {
                let entries = self.annotation_entries(page)?;
                scanned = scanned
                    .checked_add(entries.len())
                    .filter(|total| *total <= crate::annotation_cap::MAX_AGGREGATE_ANNOTATIONS)
                    .ok_or(Error::TooMany {
                        what: "annotations and links across pages",
                        limit: crate::annotation_cap::MAX_AGGREGATE_ANNOTATIONS,
                    })?;
                for entry in &entries {
                    if self.annotation_is_link(entry)? {
                        return Ok(true);
                    }
                }
            }
            Ok(false)
        })?
    }

    /// Whether one `/Annots` entry would produce a link in [`Document::links`].
    fn annotation_is_link(&self, entry: &Object) -> Result<bool> {
        let resolved = self.resolve_shallow(Some(entry))?;
        let Some(Object::Dictionary(dict)) = resolved else {
            return Ok(false);
        };
        let subtype = match dict.get(b"Subtype") {
            Some(value) => self.resolve_shallow(Some(value))?.unwrap_or(Object::Null),
            None => return Ok(false),
        };
        if subtype.as_name() != Some(b"Link".as_slice()) {
            return Ok(false);
        }
        // A `/Link` without `/Rect` is skipped by the link readers; a present
        // but malformed `/Rect`, `/A`, `/Dest` or `/Contents` is an error.
        let Some(rect) = dict.get(b"Rect") else {
            return Ok(false);
        };
        crate::navigate::rect_from_array(self, rect)?;
        if let Some(object) = dict.get(b"A") {
            let resolved = if matches!(object, Object::Reference(_)) {
                Some(self.resolve_shallow(Some(object))?.unwrap_or(Object::Null))
            } else {
                None
            };
            self.action_detail(Some(resolved.as_ref().unwrap_or(object)))?;
        } else if let Some(dest) = dict.get(b"Dest") {
            let resolved = if matches!(dest, Object::Reference(_)) {
                Some(self.resolve_shallow(Some(dest))?.unwrap_or(Object::Null))
            } else {
                None
            };
            self.resolve_destination(resolved.as_ref().unwrap_or(dest))?;
        }
        if let Some(value) = dict.get(b"Contents")
            && let Some(Object::String(string)) = self.resolve_shallow(Some(value))?
        {
            crate::caps::text(&string)?;
        }
        Ok(true)
    }
}

//! Stamp annotation details (§12.5.6.12, Table 184).
//!
//! [`Document::stamp_annotations`] reads each `/Subtype /Stamp` annotation's
//! `/Name` stamp name, `/IT` intent, `/Rect` and `/Contents` in `/Annots`
//! order. Authoring lives in
//! [`MutableDocument::add_stamp_annotation`](crate::MutableDocument::add_stamp_annotation)
//! and the `/Name` and `/IT` setters in
//! [`MutableDocument::set_page_annotation_stamp_name`](crate::MutableDocument::set_page_annotation_stamp_name)
//! and
//! [`MutableDocument::set_page_annotation_stamp_intent`](crate::MutableDocument::set_page_annotation_stamp_intent).

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};
use crate::page::Rect;

/// `/IT` intent names defined for a `/Stamp` annotation in PDF 2.0
/// (Table 184).
pub const STAMP_INTENTS: [&str; 3] = ["Stamp", "StampSnapshot", "StampImage"];

/// One `/Stamp` annotation's details.
#[derive(Debug, Clone, PartialEq)]
pub struct StampAnnotation {
    /// The annotation object id, when it is indirect.
    pub id: Option<ObjectId>,
    /// The annotation rectangle in page user space.
    pub rect: Rect,
    /// The `/Name` stamp name, when present.
    pub name: Option<String>,
    /// The `/IT` intent name, when present.
    pub intent: Option<String>,
    /// The `/Contents` text, when present.
    pub contents: Option<String>,
}

impl Document {
    /// Read every `/Stamp` annotation on page `index`, in `/Annots` order.
    ///
    /// Non-`Stamp` annotations are skipped. `/Name` accepts a PDF name or a
    /// string and `/IT` accepts a PDF name; both are bounded by the crate's
    /// text cap. A present `/Name`, `/IT` or `/Contents` of any other type is
    /// refused as malformed.
    pub fn stamp_annotations(&self, index: usize) -> Result<Vec<StampAnnotation>> {
        let mut out = Vec::new();
        for (id, dict) in self.annotation_dicts(index)? {
            if dict.subtype() != "Stamp" {
                continue;
            }
            let rect = match dict.get(b"Rect") {
                Some(value) => crate::navigate::rect_from_array(self, value)?,
                None => continue,
            };
            let name = match dict.get(b"Name") {
                None => None,
                Some(value) => match self.resolve_shallow(Some(value))? {
                    None | Some(Object::Null) => None,
                    Some(Object::Name(name)) => Some(crate::caps::bytes(&name)?),
                    Some(Object::String(text)) => Some(crate::caps::text(&text)?),
                    _ => {
                        return Err(Error::malformed(
                            "a Stamp annotation /Name must be a name or string",
                        ));
                    }
                },
            };
            let intent = match dict.get(b"IT") {
                None => None,
                Some(value) => match self.resolve_shallow(Some(value))? {
                    None | Some(Object::Null) => None,
                    Some(Object::Name(name)) => {
                        let intent = crate::caps::bytes(&name)?;
                        if !STAMP_INTENTS.contains(&intent.as_str()) {
                            return Err(Error::malformed(
                                "a Stamp annotation /IT must be Stamp, StampSnapshot or StampImage",
                            ));
                        }
                        Some(intent)
                    }
                    _ => {
                        return Err(Error::malformed("a Stamp annotation /IT must be a name"));
                    }
                },
            };
            let contents = match dict.get(b"Contents") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::String(text)) => Some(crate::caps::text(&text)?),
                    Some(Object::Null) | None => None,
                    _ => {
                        return Err(Error::malformed(
                            "a Stamp annotation /Contents must be a string",
                        ));
                    }
                },
                None => None,
            };
            out.push(StampAnnotation {
                id,
                rect,
                name,
                intent,
                contents,
            });
        }
        Ok(out)
    }
}

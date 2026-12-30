//! Screen annotation details (§12.5.6.17, Table 190).

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};
use crate::page::Rect;

/// One `/Screen` annotation's details from Table 190.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenAnnotation {
    /// The annotation object id, when it is indirect.
    pub id: Option<ObjectId>,
    /// The annotation rectangle in page user space.
    pub rect: Rect,
    /// The `/T` title text, when present.
    pub title: Option<String>,
    /// The `/Contents` text, when present.
    pub contents: Option<String>,
    /// The `/F` annotation flags, defaulting to 0.
    pub flags: i64,
}

impl Document {
    /// Read every `/Screen` annotation on page `index`, in `/Annots` order.
    ///
    /// Only `/Screen` annotations contribute an entry. An absent or null `/T`
    /// or `/Contents` reads as `None`; a present non-string value is refused as
    /// malformed, and text over the crate's text cap is refused with
    /// [`Error::TooMany`]. `/F` defaults to 0 and must be an integer when
    /// present.
    pub fn screen_annotations(&self, index: usize) -> Result<Vec<ScreenAnnotation>> {
        let mut out = Vec::new();
        for (id, dict) in self.annotation_dicts(index)? {
            if dict.subtype() != "Screen" {
                continue;
            }
            let rect = match dict.get(b"Rect") {
                Some(value) => crate::navigate::rect_from_array(self, value)?,
                None => continue,
            };
            let title = match dict.get(b"T") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::String(text)) => Some(crate::caps::text(&text)?),
                    Some(Object::Null) | None => None,
                    _ => {
                        return Err(Error::malformed("a Screen annotation /T must be a string"));
                    }
                },
                None => None,
            };
            let contents = match dict.get(b"Contents") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::String(text)) => Some(crate::caps::text(&text)?),
                    Some(Object::Null) | None => None,
                    _ => {
                        return Err(Error::malformed(
                            "a Screen annotation /Contents must be a string",
                        ));
                    }
                },
                None => None,
            };
            let flags = match dict.get(b"F") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::Integer(flags)) => flags,
                    Some(Object::Null) | None => 0,
                    _ => {
                        return Err(Error::malformed(
                            "a Screen annotation /F must be an integer",
                        ));
                    }
                },
                None => 0,
            };
            out.push(ScreenAnnotation {
                id,
                rect,
                title,
                contents,
                flags,
            });
        }
        Ok(out)
    }
}

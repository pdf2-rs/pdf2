//! Sound annotation details (§12.5.6.16, Table 189).

use alloc::string::String;
use alloc::vec::Vec;

use crate::action_sound::validate_sound_stream;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};
use crate::page::Rect;

/// Icon names accepted by a `/Sound` annotation's `/Name` entry (Table 189).
pub const SOUND_ANNOTATION_ICONS: [&str; 2] = ["Speaker", "Mic"];

/// One `/Sound` annotation's details from Table 189.
#[derive(Debug, Clone, PartialEq)]
pub struct SoundAnnotation {
    /// The annotation object id, when it is indirect.
    pub id: Option<ObjectId>,
    /// The annotation rectangle in page user space.
    pub rect: Rect,
    /// The indirect reference to the `/Sound` stream (Table 294).
    pub sound: ObjectId,
    /// The `/Name` icon name, when present.
    pub name: Option<String>,
    /// The `/T` title text, when present.
    pub title: Option<String>,
    /// The `/Contents` text, when present.
    pub contents: Option<String>,
    /// The `/F` annotation flags, defaulting to 0.
    pub flags: i64,
}

impl Document {
    /// Read every `/Sound` annotation on page `index`, in `/Annots` order.
    ///
    /// Only `/Sound` annotations contribute an entry. `/Rect` is required;
    /// `/Sound` is required and must reference a valid sound stream
    /// (Table 294) through an indirect reference. An absent or null `/Name`
    /// reads as `None`; a non-name `/Name` or one outside
    /// [`SOUND_ANNOTATION_ICONS`] is refused as malformed. An absent or null
    /// `/T` or `/Contents` reads as `None`; a present non-string value is
    /// refused as malformed, and text over the crate's text cap is refused
    /// with [`Error::TooMany`]. `/F` defaults to 0 and must be an integer when
    /// present.
    pub fn sound_annotations(&self, index: usize) -> Result<Vec<SoundAnnotation>> {
        let mut out = Vec::new();
        for (id, dict) in self.annotation_dicts(index)? {
            if dict.subtype() != "Sound" {
                continue;
            }
            let rect = match dict.get(b"Rect") {
                Some(value) => crate::navigate::rect_from_array(self, value)?,
                None => continue,
            };
            let sound = match dict.get(b"Sound") {
                Some(Object::Reference(sound)) => *sound,
                _ => {
                    return Err(Error::malformed(
                        "a Sound annotation /Sound must be an indirect reference to a sound stream",
                    ));
                }
            };
            validate_sound_stream(self, sound)?;
            let name = match dict.get(b"Name") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::Name(name)) => {
                        let name = crate::caps::bytes(&name)?;
                        if !SOUND_ANNOTATION_ICONS.contains(&name.as_str()) {
                            return Err(Error::malformed(
                                "a Sound annotation /Name must be Speaker or Mic",
                            ));
                        }
                        Some(name)
                    }
                    Some(Object::Null) | None => None,
                    _ => {
                        return Err(Error::malformed("a Sound annotation /Name must be a name"));
                    }
                },
                None => None,
            };
            let title = match dict.get(b"T") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::String(text)) => Some(crate::caps::text(&text)?),
                    Some(Object::Null) | None => None,
                    _ => {
                        return Err(Error::malformed("a Sound annotation /T must be a string"));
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
                            "a Sound annotation /Contents must be a string",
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
                        return Err(Error::malformed("a Sound annotation /F must be an integer"));
                    }
                },
                None => 0,
            };
            out.push(SoundAnnotation {
                id,
                rect,
                sound,
                name,
                title,
                contents,
                flags,
            });
        }
        Ok(out)
    }
}

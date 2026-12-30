//! FreeText annotation details (§12.5.6.6, Table 174).

use alloc::string::String;
use alloc::vec::Vec;

use crate::annotation_line_ends::{LineEndings, annotation_line_endings};
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};
use crate::page::Rect;

/// One `/FreeText` annotation's editable details.
#[derive(Debug, Clone, PartialEq)]
pub struct FreeTextAnnotation {
    /// The annotation object id, when it is indirect.
    pub id: Option<ObjectId>,
    /// The annotation rectangle in page user space.
    pub rect: Rect,
    /// The `/Contents` text, when present.
    pub contents: Option<String>,
    /// The `/DA` default appearance string, when present.
    pub default_appearance: Option<String>,
    /// The `/Q` quadding (0 left, 1 centre, 2 right), defaulting to 0.
    pub quadding: i64,
    /// The `/IT` intent name, when present.
    pub intent: Option<String>,
    /// The `/CL` callout line points, empty when absent.
    pub callout: Vec<(f64, f64)>,
}

/// The editable `/DA`, `/Q`, `/IT` and `/CL` entries of a FreeText annotation.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FreeTextProperties {
    /// `/DA` default appearance string; `None` removes it.
    pub default_appearance: Option<String>,
    /// `/Q` quadding in `0..=2`; `None` removes it.
    pub quadding: Option<i64>,
    /// `/IT` intent name; `None` removes it.
    pub intent: Option<String>,
    /// `/CL` callout line points; empty removes it.
    pub callout: Vec<(f64, f64)>,
}

impl Document {
    /// Read every `/FreeText` annotation's `/DS` default style string on page
    /// `index`, in `/Annots` order.
    ///
    /// The result is aligned with [`Document::free_text_annotations`]: only
    /// `/FreeText` annotations contribute an entry, and an annotation without
    /// `/DS` (or with a null `/DS`) contributes `None`. A present non-string
    /// `/DS` is refused, and strings over the crate's text cap are refused.
    pub fn free_text_default_styles(&self, index: usize) -> Result<Vec<Option<String>>> {
        let mut out = Vec::new();
        for (_, dict) in self.annotation_dicts(index)? {
            if dict.subtype() != "FreeText" {
                continue;
            }
            let style = match dict.get(b"DS") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::String(text)) => Some(crate::caps::text(&text)?),
                    Some(Object::Null) | None => None,
                    _ => return Err(Error::malformed("a FreeText /DS must be a string")),
                },
                None => None,
            };
            out.push(style);
        }
        Ok(out)
    }

    /// Read every `/FreeText` annotation on page `index`, in `/Annots` order.
    pub fn free_text_annotations(&self, index: usize) -> Result<Vec<FreeTextAnnotation>> {
        let mut out = Vec::new();
        for (id, dict) in self.annotation_dicts(index)? {
            if dict.subtype() != "FreeText" {
                continue;
            }
            let rect = match dict.get(b"Rect") {
                Some(value) => crate::navigate::rect_from_array(self, value)?,
                None => continue,
            };
            let contents = match dict.get(b"Contents") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::String(text)) => Some(crate::caps::text(&text)?),
                    _ => None,
                },
                None => None,
            };
            let default_appearance = match dict.get(b"DA") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::String(text)) => Some(crate::caps::text(&text)?),
                    _ => None,
                },
                None => None,
            };
            let quadding = match dict.get(b"Q") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::Integer(value)) if (0..=2).contains(&value) => value,
                    Some(Object::Null) | None => 0,
                    _ => return Err(Error::malformed("a FreeText /Q must be 0, 1 or 2")),
                },
                None => 0,
            };
            let intent = match dict.get(b"IT") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::Name(name)) => Some(crate::caps::bytes(&name)?),
                    Some(Object::Null) | None => None,
                    _ => return Err(Error::malformed("a FreeText /IT must be a name")),
                },
                None => None,
            };
            let callout = match dict.get(b"CL") {
                Some(_) => self.annotation_numbers(&dict, b"CL")?,
                None => Vec::new(),
            };
            if callout.len() % 2 != 0 {
                return Err(Error::malformed(
                    "a FreeText /CL callout needs an even number of coordinates",
                ));
            }
            out.push(FreeTextAnnotation {
                id,
                rect,
                contents,
                default_appearance,
                quadding,
                intent,
                callout: callout
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|pair| (pair[0], pair[1]))
                    .collect(),
            });
        }
        Ok(out)
    }

    /// The `/LE` callout line endings of every `/FreeText` annotation on page
    /// `index`, in `/Annots` order and skipping non-FreeText entries (the same
    /// order as [`Self::free_text_annotations`]).
    ///
    /// An absent or null `/LE` yields the default `[/None /None]` endings.
    /// A `/LE` that is not an array of exactly two names, an entry that does
    /// not resolve to a name, or a name outside
    /// [`LINE_ENDINGS`](crate::LINE_ENDINGS) is refused as malformed.
    pub fn free_text_callout_endings(&self, index: usize) -> Result<Vec<LineEndings>> {
        let mut out = Vec::new();
        for (_, dict) in self.annotation_dicts(index)? {
            if dict.subtype() != "FreeText" {
                continue;
            }
            let endings = annotation_line_endings(self, &dict)?.unwrap_or_else(|| LineEndings {
                start: String::from("None"),
                end: String::from("None"),
            });
            out.push(endings);
        }
        Ok(out)
    }
}

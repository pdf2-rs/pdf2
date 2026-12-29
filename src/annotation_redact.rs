//! Redact annotation details (§12.5.6.23, Table 195).

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page::Rect;

/// One `/Redact` annotation's editable details.
#[derive(Debug, Clone, PartialEq)]
pub struct RedactAnnotation {
    /// The annotation object id, when it is indirect.
    pub id: Option<ObjectId>,
    /// The annotation rectangle in page user space.
    pub rect: Rect,
    /// The `/OverlayText` text drawn over the redaction, when present.
    pub overlay_text: Option<String>,
    /// The `/DA` default appearance string, when present.
    pub default_appearance: Option<String>,
    /// The `/Q` quadding (0 left, 1 centre, 2 right), defaulting to 0.
    pub quadding: i64,
    /// The `/IC` interior fill colour components, empty when absent.
    pub fill_color: Vec<f64>,
    /// The `/Repeat` overlay repeat flag, when present.
    pub repeat: Option<bool>,
}

/// The editable `/OverlayText`, `/DA`, `/Q`, `/IC` and `/Repeat` entries of a
/// Redact annotation.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RedactProperties {
    /// `/OverlayText` text; `None` removes it.
    pub overlay_text: Option<String>,
    /// `/DA` default appearance string; `None` removes it.
    pub default_appearance: Option<String>,
    /// `/Q` quadding in `0..=2`; `None` removes it.
    pub quadding: Option<i64>,
    /// `/IC` fill colour with three `0..=1` components; empty removes it.
    pub fill_color: Vec<f64>,
    /// `/Repeat` repeat flag; `None` removes it.
    pub repeat: Option<bool>,
}

impl Document {
    /// Read every `/Redact` annotation on page `index`, in `/Annots` order.
    pub fn redact_annotations(&self, index: usize) -> Result<Vec<RedactAnnotation>> {
        let mut out = Vec::new();
        for (id, dict) in self.annotation_dicts(index)? {
            let subtype = dict
                .get(b"Subtype")
                .and_then(|value| self.resolve_shallow(Some(value)).ok().flatten())
                .and_then(|value| value.as_name().map(|name| name.to_vec()))
                .unwrap_or_default();
            if subtype.as_slice() != b"Redact" {
                continue;
            }
            let rect = match dict.get(b"Rect") {
                Some(value) => crate::navigate::rect_from_array(self, value)?,
                None => continue,
            };
            let overlay_text = self.redact_text(&dict, b"OverlayText")?;
            let default_appearance = self.redact_text(&dict, b"DA")?;
            let quadding = match dict.get(b"Q") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::Integer(value)) if (0..=2).contains(&value) => value,
                    Some(Object::Null) | None => 0,
                    _ => return Err(Error::malformed("a Redact /Q must be 0, 1 or 2")),
                },
                None => 0,
            };
            let fill_color = match dict.get(b"IC") {
                Some(_) => self.annotation_numbers(&dict, b"IC")?,
                None => Vec::new(),
            };
            let repeat = match dict.get(b"Repeat") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::Boolean(flag)) => Some(flag),
                    Some(Object::Null) | None => None,
                    _ => return Err(Error::malformed("a Redact /Repeat must be a boolean")),
                },
                None => None,
            };
            out.push(RedactAnnotation {
                id,
                rect,
                overlay_text,
                default_appearance,
                quadding,
                fill_color,
                repeat,
            });
        }
        Ok(out)
    }

    fn redact_text(&self, dict: &Dictionary, key: &[u8]) -> Result<Option<String>> {
        match dict.get(key) {
            Some(value) => match self.resolve_shallow(Some(value))? {
                Some(Object::String(text)) => Ok(Some(crate::caps::text(&text)?)),
                _ => Ok(None),
            },
            None => Ok(None),
        }
    }
}

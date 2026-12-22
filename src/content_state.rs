//! Saved graphics state (`q`/`Q`) and marked-content property lookup.

use super::{Font, Matrix, TextInterpreter};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};
use alloc::string::String;
use alloc::sync::Arc;

/// Ceiling on an array where a marked-content property dictionary or text
/// string is expected: resolving a direct array follows every reference, so an
/// oversized crafted array must be refused before expansion.
const MAX_PROPERTY_ARRAY_ENTRIES: usize = 4096;

fn property_array_limit() -> Error {
    Error::TooMany {
        what: "a marked-content property array",
        limit: MAX_PROPERTY_ARRAY_ENTRIES,
    }
}

/// The graphics state `q` saves and `Q` restores for text extraction.
pub(super) struct Saved {
    ctm: Matrix,
    char_spacing: f64,
    word_spacing: f64,
    horizontal_scale: f64,
    rise: f64,
    leading: f64,
    size: f64,
    font: Option<Arc<Font>>,
    vertical: bool,
    pen_tracked: bool,
}

impl TextInterpreter<'_> {
    pub(super) fn save_state(&mut self) {
        self.ctm_stack.push(Saved {
            ctm: self.ctm,
            char_spacing: self.char_spacing,
            word_spacing: self.word_spacing,
            horizontal_scale: self.horizontal_scale,
            rise: self.rise,
            leading: self.leading,
            size: self.size,
            font: self.font.clone(),
            vertical: self.vertical,
            pen_tracked: self.pen_tracked,
        });
    }

    pub(super) fn restore_state(&mut self) {
        let Some(saved) = self.ctm_stack.pop() else {
            return;
        };
        self.ctm = saved.ctm;
        self.char_spacing = saved.char_spacing;
        self.word_spacing = saved.word_spacing;
        self.horizontal_scale = saved.horizontal_scale;
        self.rise = saved.rise;
        self.leading = saved.leading;
        self.size = saved.size;
        self.font = saved.font;
        self.vertical = saved.vertical;
        self.pen_tracked = saved.pen_tracked;
    }

    fn resolve_property_dict(&self, value: &Object) -> Result<Option<Dictionary>> {
        match value {
            Object::Dictionary(dict) => Ok(Some(dict.clone())),
            Object::Reference(id) => match self.document.get_object(*id)? {
                Object::Dictionary(dict) => Ok(Some(dict)),
                Object::Array(items) if items.len() > MAX_PROPERTY_ARRAY_ENTRIES => {
                    Err(property_array_limit())
                }
                _ => Ok(None),
            },
            Object::Array(items) if items.len() > MAX_PROPERTY_ARRAY_ENTRIES => {
                Err(property_array_limit())
            }
            _ => Ok(None),
        }
    }

    /// Resolve a `/BDC` `/ActualText` value to its text, without resolving a
    /// direct array (which must be treated as malformed rather than expanded).
    pub(super) fn resolve_actual_text(&self, value: &Object) -> Result<Option<String>> {
        let string = match value {
            Object::String(string) => Some(string.clone()),
            Object::Reference(id) => match self.document.get_object(*id)? {
                Object::String(string) => Some(string),
                _ => None,
            },
            Object::Array(items) if items.len() > MAX_PROPERTY_ARRAY_ENTRIES => {
                return Err(property_array_limit());
            }
            _ => None,
        };
        Ok(string.map(|text| text.text_value()))
    }

    /// Resolve a `BDC` property operand: a dictionary/reference directly, or a
    /// name in the resource dictionary's `/Properties` subdictionary (§14.6.1).
    pub(super) fn marked_properties(&self, properties: &Object) -> Result<Option<Dictionary>> {
        let value = if let Object::Name(name) = properties {
            let Some(resources) = self.resources else {
                return Ok(None);
            };
            let Some(properties) = resources.get(b"Properties") else {
                return Ok(None);
            };
            let Some(list) = self.resolve_property_dict(properties)? else {
                return Ok(None);
            };
            let Some(entry) = list.get(name) else {
                return Ok(None);
            };
            entry.clone()
        } else {
            properties.clone()
        };
        self.resolve_property_dict(&value)
    }
}

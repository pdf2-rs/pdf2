//! Saved graphics state (`q`/`Q`) and marked-content property lookup.

use super::{Font, Matrix, TextInterpreter};
use crate::error::Result;
use crate::object::{Dictionary, Object};

/// The graphics state `q` saves and `Q` restores for text extraction.
pub(super) struct Saved {
    ctm: Matrix,
    char_spacing: f64,
    word_spacing: f64,
    horizontal_scale: f64,
    rise: f64,
    leading: f64,
    size: f64,
    font: Option<Font>,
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
            let resolved = self
                .document
                .resolve(Some(properties))?
                .unwrap_or(Object::Null);
            let Object::Dictionary(list) = resolved else {
                return Ok(None);
            };
            let Some(entry) = list.get(name) else {
                return Ok(None);
            };
            entry.clone()
        } else {
            properties.clone()
        };
        let resolved = self.document.resolve(Some(&value))?.unwrap_or(Object::Null);
        Ok(match resolved {
            Object::Dictionary(dict) => Some(dict),
            _ => None,
        })
    }
}

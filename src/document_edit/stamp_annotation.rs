//! Authoring `/Stamp` annotations with a generated label appearance (§12.5.6.12).

use super::annotation_appearance::stamp_appearance;
use super::annotation_author::{base_annotation, validate_color, validate_rect};
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};
use crate::page::Rect;

const MAX_STAMP_NAME: usize = 64;

pub(super) fn validate_stamp_name(name: &str) -> Result<()> {
    if name.is_empty() {
        return Err(Error::malformed("a stamp name must not be empty"));
    }
    if name.len() > MAX_STAMP_NAME {
        return Err(Error::malformed("a stamp name is longer than 64 bytes"));
    }
    if name.chars().any(char::is_control) {
        return Err(Error::malformed(
            "a stamp name must not contain control characters",
        ));
    }
    Ok(())
}

impl MutableDocument {
    /// Add a `/Stamp` annotation showing `name` (a standard stamp name such as
    /// `Approved` or a custom name) in `color`.
    ///
    /// `/Name` carries the stamp name and `/Contents` carries `contents`, or
    /// the stamp name when absent. The generated `/AP /N` draws a double frame
    /// with the name centred in standard Helvetica. Refuses an empty or
    /// over-long stamp name, control characters, a non-finite rectangle and a
    /// colour outside `0..=1`.
    pub fn add_stamp_annotation(
        &mut self,
        index: usize,
        rect: Rect,
        name: &str,
        contents: Option<&str>,
        color: [f64; 3],
    ) -> Result<ObjectId> {
        let rect = validate_rect(rect)?;
        validate_color(color)?;
        validate_stamp_name(name)?;
        if let Some(text) = contents {
            crate::caps::check_text(text)?;
        }
        let label = contents.unwrap_or(name);
        let mut annot = base_annotation("Stamp", rect, color, Some(label))?;
        annot.insert("Name", Object::name(name));
        let (content, resources) =
            stamp_appearance(self, rect.width(), rect.height(), name, color)?;
        self.form_annotation(
            index,
            annot,
            rect.width(),
            rect.height(),
            content,
            resources,
        )
    }
}

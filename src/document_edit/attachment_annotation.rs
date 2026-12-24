//! Authoring `/FileAttachment` annotations with embedded file data (§12.5.6.15).

use super::annotation_appearance::file_attachment_appearance;
use super::annotation_author::{base_annotation, validate_color, validate_rect};
use super::attachment_edit::attach_entry;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page::Rect;

impl MutableDocument {
    /// Add a `/FileAttachment` annotation referencing a new embedded file.
    ///
    /// The file is added to the catalog's `/Names /EmbeddedFiles` tree (like
    /// [`attach_file`](Self::attach_file)), so `embedded_files` and
    /// `attachments --extract` see it too, and the annotation's `/FS` names
    /// its `/Filespec`. `contents` defaults to the file name when absent.
    /// Refuses a directory-like or duplicate name, an over-long description,
    /// a non-finite or non-positive rectangle, a colour outside `0..=1`, and
    /// a full page `/Annots` array, rolling the whole addition back.
    pub fn add_file_attachment_annotation(
        &mut self,
        index: usize,
        rect: Rect,
        name: &str,
        data: &[u8],
        description: Option<&str>,
        color: [f64; 3],
    ) -> Result<ObjectId> {
        let rect = validate_rect(rect)?;
        validate_color(color)?;
        if let Some(text) = description {
            crate::caps::check_text(text)?;
        }
        if name.is_empty() {
            return Err(Error::malformed("an attachment name must not be empty"));
        }
        self.atomic(|edit| {
            let spec_id = attach_entry(edit, name, data, description, None)?;
            let contents = description.unwrap_or(name);
            let mut annot = base_annotation("FileAttachment", rect, color, Some(contents))?;
            annot.insert("Name", Object::name("Paperclip"));
            annot.insert("FS", Object::Reference(spec_id));
            let content = file_attachment_appearance(rect.width(), rect.height(), color);
            edit.form_annotation(
                index,
                annot,
                rect.width(),
                rect.height(),
                content,
                Dictionary::new(),
            )
        })
    }
}

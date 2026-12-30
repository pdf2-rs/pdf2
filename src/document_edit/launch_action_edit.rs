//! `/Launch` action authoring on `/Link` annotations (§12.4, §12.6.4.6).

use alloc::vec::Vec;

use crate::action_launch::LaunchActionDetail;
use crate::document::ObjectSource;
use crate::document_edit::link_action_edit::link_annotation_index;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, PdfString};

fn launch_file_object(file: &str) -> Result<Object> {
    if file.is_empty() {
        return Err(Error::malformed(
            "a /Launch action needs a file specification name",
        ));
    }
    crate::caps::check_text(file)?;
    let mut string = PdfString::literal(Vec::new());
    string.set_text_value(file);
    Ok(Object::String(string))
}

fn launch_action_dictionary(edit: &MutableDocument, dict: &Dictionary) -> Result<Dictionary> {
    match dict.get(b"A") {
        Some(value) => match edit.resolve(Some(value))? {
            Some(Object::Dictionary(existing)) => Ok(existing),
            _ => Ok(Dictionary::new()),
        },
        None => Ok(Dictionary::new()),
    }
}

impl MutableDocument {
    /// Set or clear one `/Link` annotation's `/A` action as a `/Launch`
    /// action (§12.6.4.6, Table 207).
    ///
    /// `Some` writes `/S /Launch` and `/F` as a string into the existing
    /// `/A` dictionary, preserving unrelated action keys (including the
    /// deprecated `/Win`, `/Mac` and `/Unix` entries) and annotation keys.
    /// `/NewWindow` is written as `true` only when set and removed when false.
    /// `None` removes the `/A` entry while preserving unrelated annotation
    /// keys. The annotation must be a `/Link`; validation happens before any
    /// annotation changes.
    pub fn set_page_annotation_launch_action(
        &mut self,
        index: usize,
        annotation_index: usize,
        action: Option<&LaunchActionDetail>,
    ) -> Result<()> {
        if let Some(action) = action {
            launch_file_object(&action.file)?;
        }
        let (page_id, mut page_dict, mut items) =
            link_annotation_index(self, index, annotation_index)?;
        let (id, mut dict) = match items[annotation_index].clone() {
            Object::Reference(id) => {
                let dict = self
                    .get_object(id)?
                    .as_dict()
                    .cloned()
                    .ok_or_else(|| Error::malformed("annotation is not a dictionary"))?;
                (Some(id), dict)
            }
            Object::Dictionary(dict) => (None, dict),
            _ => return Err(Error::malformed("annotation is not a dictionary")),
        };
        match action {
            Some(action) => {
                let mut action_dict = launch_action_dictionary(self, &dict)?;
                action_dict.insert("S", Object::name("Launch"));
                action_dict.insert("F", launch_file_object(&action.file)?);
                if action.new_window {
                    action_dict.insert("NewWindow", Object::Boolean(true));
                } else {
                    action_dict.remove(b"NewWindow");
                }
                dict.insert("A", Object::Dictionary(action_dict));
            }
            None => {
                dict.remove(b"A");
            }
        }
        match id {
            Some(id) => self.set_object(id, Object::Dictionary(dict)),
            None => {
                items[annotation_index] = Object::Dictionary(dict);
                page_dict.insert("Annots", Object::Array(items));
                self.set_object(page_id, Object::Dictionary(page_dict));
            }
        }
        Ok(())
    }

    /// Alias of [`MutableDocument::set_page_annotation_launch_action`].
    pub fn set_page_annotation_launch_action_detail(
        &mut self,
        index: usize,
        annotation_index: usize,
        action: Option<&LaunchActionDetail>,
    ) -> Result<()> {
        self.set_page_annotation_launch_action(index, annotation_index, action)
    }
}

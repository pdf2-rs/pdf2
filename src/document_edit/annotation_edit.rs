//! Page annotation write helpers for the editing overlay.

use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use alloc::vec::Vec;

impl MutableDocument {
    fn editable_page(&self, index: usize) -> Result<(ObjectId, Dictionary)> {
        let page = self.page(index)?;
        let id = page
            .id
            .ok_or_else(|| Error::malformed("a direct page has no object to edit"))?;
        let dict = self
            .get_object(id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
        Ok((id, dict))
    }

    fn page_annotations(&self, dict: &Dictionary) -> Result<Vec<Object>> {
        let Some(value) = dict.get(b"Annots") else {
            return Ok(Vec::new());
        };
        let items = match value {
            Object::Array(items) => items.clone(),
            Object::Reference(_) => match self.resolve(Some(value))? {
                Some(Object::Array(items)) => items,
                Some(Object::Null) | None => Vec::new(),
                _ => return Err(Error::malformed("/Annots must be an array")),
            },
            _ => return Err(Error::malformed("/Annots must be an array")),
        };
        if items.len() > 4096 {
            return Err(Error::TooMany {
                what: "page annotation entries",
                limit: 4096,
            });
        }
        Ok(items)
    }

    /// Remove one annotation entry from a page while preserving the others.
    pub fn remove_page_annotation(&mut self, index: usize, annotation_index: usize) -> Result<()> {
        let (page_id, mut dict) = self.editable_page(index)?;
        let mut items = self.page_annotations(&dict)?;
        if annotation_index >= items.len() {
            return Err(Error::malformed(
                "annotation index is past the last annotation",
            ));
        }
        items.remove(annotation_index);
        if items.is_empty() {
            dict.remove(b"Annots");
        } else {
            dict.insert("Annots", Object::Array(items));
        }
        self.set_object(page_id, Object::Dictionary(dict));
        Ok(())
    }

    /// Remove every annotation entry from a page while keeping its other keys.
    pub fn clear_page_annotations(&mut self, index: usize) -> Result<()> {
        let (page_id, mut dict) = self.editable_page(index)?;
        dict.remove(b"Annots");
        self.set_object(page_id, Object::Dictionary(dict));
        Ok(())
    }
}

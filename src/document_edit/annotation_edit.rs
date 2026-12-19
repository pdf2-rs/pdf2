//! Page annotation write helpers for the editing overlay.

use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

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

    /// Remove every annotation entry from a page while keeping its other keys.
    pub fn clear_page_annotations(&mut self, index: usize) -> Result<()> {
        let (page_id, mut dict) = self.editable_page(index)?;
        dict.remove(b"Annots");
        self.set_object(page_id, Object::Dictionary(dict));
        Ok(())
    }
}

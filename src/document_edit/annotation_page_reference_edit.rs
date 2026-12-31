//! Annotation `/P` associated page reference authoring (§12.5.2 Table 166,
//! §12.5.6.18 Table 190).

use crate::annotation_page_reference::is_page_dictionary;
use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};

impl MutableDocument {
    /// Set or clear one annotation's `/P` associated page reference
    /// (§12.5.2 Table 166, §12.5.6.18 Table 190).
    ///
    /// `Some(page)` writes an indirect reference to `page`; it must name an
    /// object in the page tree or a page-like dictionary. `None` removes `/P`.
    /// Every other annotation key is preserved, and validation happens before
    /// the annotation changes.
    pub fn set_page_annotation_page_reference(
        &mut self,
        index: usize,
        annotation_index: usize,
        page: Option<ObjectId>,
    ) -> Result<()> {
        let page = match page {
            Some(id) => Some(self.validated_page_reference(id)?),
            None => None,
        };
        self.update_annotation(index, annotation_index, |dict| match page {
            Some(id) => {
                dict.insert("P", Object::Reference(id));
            }
            None => {
                dict.remove(b"P");
            }
        })
    }

    /// Remove one annotation's `/P` associated page reference, preserving
    /// every other annotation key.
    pub fn clear_page_annotation_page_reference(
        &mut self,
        index: usize,
        annotation_index: usize,
    ) -> Result<()> {
        self.set_page_annotation_page_reference(index, annotation_index, None)
    }

    fn validated_page_reference(&self, id: ObjectId) -> Result<ObjectId> {
        let target = self.canonical_id(id);
        if self.pages()?.iter().any(|page| page.id == Some(target)) {
            return Ok(target);
        }
        match self.get_object(target)? {
            Object::Dictionary(dict) if is_page_dictionary(self, &dict)? => Ok(target),
            _ => Err(Error::malformed(
                "an annotation /P must reference a page dictionary",
            )),
        }
    }
}

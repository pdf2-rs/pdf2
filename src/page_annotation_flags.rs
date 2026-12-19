//! Annotation flag values in declaration order.

use alloc::vec::Vec;

use crate::document::Document;
use crate::error::Result;
use crate::object::ObjectId;

impl Document {
    /// The `/F` flags of the page's annotations, defaulting to 0.
    pub fn page_annotation_flags(&self, index: usize) -> Result<Vec<i64>> {
        let page = self.page(index)?;
        Ok(self
            .annotations_on(&page)?
            .into_iter()
            .map(|annotation| annotation.flags)
            .collect())
    }

    /// Object ids of the page's annotations, `None` for inline dictionaries.
    pub fn page_annotation_ids(&self, index: usize) -> Result<Vec<Option<ObjectId>>> {
        let page = self.page(index)?;
        Ok(self
            .annotations_on(&page)?
            .into_iter()
            .map(|annotation| annotation.id)
            .collect())
    }
}

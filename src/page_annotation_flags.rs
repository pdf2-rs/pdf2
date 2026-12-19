//! Annotation flag values in declaration order.

use alloc::vec::Vec;

use crate::document::Document;
use crate::error::Result;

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
}

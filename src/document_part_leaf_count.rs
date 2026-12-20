//! Count of leaf PDF 2.0 document part nodes.

use alloc::vec::Vec;

use crate::document::Document;
use crate::error::Result;

impl Document {
    /// Number of document parts that declare no children.
    pub fn document_part_leaf_count(&self) -> Result<usize> {
        Ok(self
            .document_parts()?
            .iter()
            .filter(|part| part.children.is_empty())
            .count())
    }

    /// Whether each document part has no children, root first.
    pub fn document_part_leaf_flags(&self) -> Result<Vec<bool>> {
        Ok(self
            .document_parts()?
            .into_iter()
            .map(|part| part.children.is_empty())
            .collect())
    }
}

//! Count of PDF 2.0 `/DPartRoot` nodes.

use alloc::vec::Vec;

use crate::document::Document;
use crate::error::Result;
use crate::object::ObjectId;

impl Document {
    /// Number of document part nodes; zero when the catalog has no `/DPartRoot`.
    pub fn document_part_count(&self) -> Result<usize> {
        Ok(self.document_parts()?.len())
    }

    /// Child counts for every PDF 2.0 document part, root first.
    pub fn document_part_child_counts(&self) -> Result<Vec<usize>> {
        Ok(self
            .document_parts()?
            .into_iter()
            .map(|part| part.children.len())
            .collect())
    }

    /// Object ids of every PDF 2.0 document part, root first.
    pub fn document_part_ids(&self) -> Result<Vec<Option<ObjectId>>> {
        Ok(self
            .document_parts()?
            .into_iter()
            .map(|part| part.id)
            .collect())
    }
}

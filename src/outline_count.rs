//! Count outline items without flattening the tree.

use crate::document::Document;
use crate::error::Result;
use crate::navigate::OutlineItem;

impl Document {
    /// Count all outline items, including nested children.
    pub fn document_outline_count(&self) -> Result<usize> {
        fn count(items: &[OutlineItem]) -> usize {
            items
                .iter()
                .map(|item| 1_usize.saturating_add(count(&item.children)))
                .sum()
        }
        Ok(count(&self.outlines()?))
    }
}

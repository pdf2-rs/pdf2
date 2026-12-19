//! Deepest outline nesting level without flattening the tree.

use crate::document::Document;
use crate::error::Result;
use crate::navigate::OutlineItem;

impl Document {
    /// Maximum outline nesting depth: 0 without an outline, 1 with only
    /// top-level bookmarks, 2 with one level of children, and so on.
    pub fn document_outline_depth(&self) -> Result<usize> {
        fn depth(items: &[OutlineItem]) -> usize {
            items
                .iter()
                .map(|item| 1 + depth(&item.children))
                .max()
                .unwrap_or(0)
        }
        Ok(depth(&self.outlines()?))
    }
}

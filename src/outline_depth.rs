//! Deepest outline nesting level without flattening the tree.

use alloc::vec::Vec;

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

    /// Whether each outline item is open, in depth-first order.
    pub fn outline_open_flags(&self) -> Result<Vec<bool>> {
        fn collect(items: &[OutlineItem], out: &mut Vec<bool>) {
            for item in items {
                out.push(item.open);
                collect(&item.children, out);
            }
        }
        let mut out = Vec::new();
        collect(&self.outlines()?, &mut out);
        Ok(out)
    }

    /// Whether each outline item is bold, in depth-first order.
    pub fn outline_bold_flags(&self) -> Result<Vec<bool>> {
        fn collect(items: &[OutlineItem], out: &mut Vec<bool>) {
            for item in items {
                out.push(item.bold);
                collect(&item.children, out);
            }
        }
        let mut out = Vec::new();
        collect(&self.outlines()?, &mut out);
        Ok(out)
    }
}

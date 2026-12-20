//! Depth-first outline titles without returning the tree structure.

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::Result;
use crate::navigate::OutlineItem;

impl Document {
    /// Every outline title in depth-first document order; empty when absent.
    pub fn outline_titles(&self) -> Result<Vec<String>> {
        fn collect(items: &[OutlineItem], out: &mut Vec<String>) {
            for item in items {
                out.push(item.title.clone());
                collect(&item.children, out);
            }
        }
        let mut out = Vec::new();
        collect(&self.outlines()?, &mut out);
        Ok(out)
    }

    /// Page indexes of every outline item in depth-first order.
    pub fn outline_pages(&self) -> Result<Vec<Option<usize>>> {
        fn collect(items: &[OutlineItem], out: &mut Vec<Option<usize>>) {
            for item in items {
                out.push(
                    item.destination
                        .as_ref()
                        .and_then(|destination| destination.page),
                );
                collect(&item.children, out);
            }
        }
        let mut out = Vec::new();
        collect(&self.outlines()?, &mut out);
        Ok(out)
    }

    /// Whether each outline item is italic, in depth-first order.
    pub fn outline_italic_flags(&self) -> Result<Vec<bool>> {
        fn collect(items: &[OutlineItem], out: &mut Vec<bool>) {
            for item in items {
                out.push(item.italic);
                collect(&item.children, out);
            }
        }
        let mut out = Vec::new();
        collect(&self.outlines()?, &mut out);
        Ok(out)
    }
}

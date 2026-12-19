//! Count of PDF 2.0 `/DPartRoot` nodes.

use crate::document::Document;
use crate::error::Result;

impl Document {
    /// Number of document part nodes; zero when the catalog has no `/DPartRoot`.
    pub fn document_part_count(&self) -> Result<usize> {
        Ok(self.document_parts()?.len())
    }
}

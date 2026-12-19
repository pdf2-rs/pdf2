//! Whether a page carries /PieceInfo application entries.

use crate::document::Document;
use crate::error::Result;

impl Document {
    /// Whether the page has at least one `/PieceInfo` application entry.
    pub fn page_has_piece_info(&self, index: usize) -> Result<bool> {
        Ok(!self.page_piece_info(index)?.is_empty())
    }
}

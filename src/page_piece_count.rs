//! Count of application entries in a page's `/PieceInfo`.

use crate::document::Document;
use crate::error::Result;

impl Document {
    /// Number of `/PieceInfo` application entries on the page; zero absent.
    pub fn page_piece_count(&self, index: usize) -> Result<usize> {
        Ok(self.page_piece_info(index)?.len())
    }
}

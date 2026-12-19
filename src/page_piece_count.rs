//! Count of application entries in a page's `/PieceInfo`.

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::Result;

impl Document {
    /// Number of `/PieceInfo` application entries on the page; zero absent.
    pub fn page_piece_count(&self, index: usize) -> Result<usize> {
        Ok(self.page_piece_info(index)?.len())
    }

    /// Application names in the page's `/PieceInfo` dictionary.
    pub fn page_piece_applications(&self, index: usize) -> Result<Vec<String>> {
        Ok(self
            .page_piece_info(index)?
            .into_iter()
            .map(|piece| piece.application)
            .collect())
    }
}

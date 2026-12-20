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

    /// `/Private` value kinds for the page's `/PieceInfo` entries.
    pub fn page_piece_private_types(&self, index: usize) -> Result<Vec<Option<String>>> {
        Ok(self
            .page_piece_info(index)?
            .into_iter()
            .map(|piece| piece.private_type)
            .collect())
    }

    /// `/LastModified` dates for the page's `/PieceInfo` entries as PDF date strings.
    pub fn page_piece_dates(&self, index: usize) -> Result<Vec<Option<String>>> {
        Ok(self
            .page_piece_info(index)?
            .into_iter()
            .map(|piece| piece.last_modified.map(|date| date.format()))
            .collect())
    }
}

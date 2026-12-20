//! Counts of embedded and associated files.

use crate::document::Document;
use crate::error::Result;

impl Document {
    /// Number of embedded files in the document.
    pub fn embedded_file_count(&self) -> Result<usize> {
        Ok(self.embedded_files()?.len())
    }
}

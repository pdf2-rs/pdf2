//! Decoded page content byte count.

use crate::document::Document;
use crate::error::Result;

impl Document {
    /// Decoded byte length of the page's joined content streams.
    pub fn page_content_byte_count(&self, index: usize) -> Result<usize> {
        let page = self.page(index)?;
        self.with_page_content(&page, |content| Ok(content.len()))
    }

    /// Number of content streams listed in the page's `/Contents`.
    pub fn page_content_stream_count(&self, index: usize) -> Result<usize> {
        Ok(self.page(index)?.contents.len())
    }
}

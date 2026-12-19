//! Whether the document declares any page labels.

use crate::document::Document;
use crate::error::Result;

impl Document {
    /// Whether `/PageLabels` produces at least one non-empty label.
    pub fn has_page_labels(&self) -> Result<bool> {
        Ok(!self.page_labels()?.is_empty())
    }
}

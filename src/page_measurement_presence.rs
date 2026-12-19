//! Whether a page carries /Measure dictionaries.

use crate::document::Document;
use crate::error::Result;

impl Document {
    /// Whether the page or its annotations carry at least one measurement.
    pub fn page_has_measurements(&self, index: usize) -> Result<bool> {
        Ok(!self.measurements(index)?.is_empty())
    }
}

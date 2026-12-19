//! Whether a page carries a geospatial /Measure dictionary.

use crate::document::Document;
use crate::error::Result;

impl Document {
    /// Whether the page has a `/GEO` geospatial measure dictionary.
    pub fn page_has_geospatial(&self, index: usize) -> Result<bool> {
        Ok(self.geospatial(index)?.is_some())
    }
}

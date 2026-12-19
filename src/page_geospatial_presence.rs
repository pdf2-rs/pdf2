//! Whether a page carries a geospatial /Measure dictionary.

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::Result;

impl Document {
    /// Whether the page has a `/GEO` geospatial measure dictionary.
    pub fn page_has_geospatial(&self, index: usize) -> Result<bool> {
        Ok(self.geospatial(index)?.is_some())
    }

    /// Preferred display units (``/PDU``) of the page's geospatial measure.
    pub fn page_geospatial_pdu(&self, index: usize) -> Result<Vec<String>> {
        Ok(self
            .geospatial(index)?
            .map_or_else(Vec::new, |geospatial| geospatial.pdu))
    }
}

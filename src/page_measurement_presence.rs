//! Whether a page carries /Measure dictionaries.

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::Result;

impl Document {
    /// Whether the page or its annotations carry at least one measurement.
    pub fn page_has_measurements(&self, index: usize) -> Result<bool> {
        Ok(!self.measurements(index)?.is_empty())
    }

    /// Number of `/Measure` dictionaries attached to the page and its annotations.
    pub fn page_measurement_count(&self, index: usize) -> Result<usize> {
        Ok(self.measurements(index)?.len())
    }

    /// `/Measure` subtype names attached to the page and its annotations.
    pub fn page_measurement_subtypes(&self, index: usize) -> Result<Vec<String>> {
        Ok(self
            .measurements(index)?
            .into_iter()
            .map(|measurement| measurement.subtype)
            .collect())
    }

    /// /Measure scale-ratio strings attached to the page and annotations.
    pub fn page_measurement_scale_ratios(&self, index: usize) -> Result<Vec<Option<String>>> {
        Ok(self
            .measurements(index)?
            .into_iter()
            .map(|measurement| measurement.scale_ratio)
            .collect())
    }
}

//! Sorted names of the document's named destinations.

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::Result;

impl Document {
    /// Every named destination name in sorted order; empty when absent.
    pub fn named_destination_names(&self) -> Result<Vec<String>> {
        Ok(self
            .named_destinations()?
            .into_iter()
            .map(|destination| destination.name)
            .collect())
    }

    /// Resolved page indexes for every named destination, in name order.
    pub fn named_destination_pages(&self) -> Result<Vec<Option<usize>>> {
        Ok(self
            .named_destinations()?
            .into_iter()
            .map(|destination| destination.destination.page)
            .collect())
    }

    /// Number of named destinations in the document.
    pub fn named_destination_count(&self) -> Result<usize> {
        Ok(self.named_destinations()?.len())
    }
}

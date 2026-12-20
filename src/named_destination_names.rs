//! Sorted names of the document's named destinations.

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::Result;
use crate::navigate::DestinationKind;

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

    /// Destination kind names for every named destination, in name order.
    pub fn named_destination_kinds(&self) -> Result<Vec<String>> {
        Ok(self
            .named_destinations()?
            .into_iter()
            .map(|destination| {
                match destination.destination.kind {
                    DestinationKind::Fit => "Fit",
                    DestinationKind::FitHorizontally => "FitH",
                    DestinationKind::FitVertically => "FitV",
                    DestinationKind::FitRectangle => "FitR",
                    DestinationKind::Xyz => "XYZ",
                    DestinationKind::Unknown => "Unknown",
                }
                .into()
            })
            .collect())
    }
}

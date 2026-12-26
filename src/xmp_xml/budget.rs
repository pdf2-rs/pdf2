//! Aggregate allocation and node budgets shared by strict and legacy reads.

use super::{Error, MAX_DECODED_BYTES, MAX_NODES, MAX_TOTAL_ATTRIBUTES, Result};

#[derive(Default)]
pub(super) struct Budget {
    nodes: usize,
    attributes: usize,
    bytes: usize,
}

impl Budget {
    pub(super) fn node(&mut self) -> Result<()> {
        self.nodes = self.nodes.saturating_add(1);
        if self.nodes > MAX_NODES {
            return Err(Error::TooMany {
                what: "XMP XML nodes",
                limit: MAX_NODES,
            });
        }
        Ok(())
    }

    pub(super) fn attribute(&mut self) -> Result<()> {
        self.attributes = self.attributes.saturating_add(1);
        if self.attributes > MAX_TOTAL_ATTRIBUTES {
            return Err(Error::TooMany {
                what: "XMP XML total attributes",
                limit: MAX_TOTAL_ATTRIBUTES,
            });
        }
        Ok(())
    }

    /// Charge before allocating. Entity decoding and normalization never grow
    /// their input, so raw lengths are a conservative bound for text values.
    pub(super) fn bytes(&mut self, bytes: usize) -> Result<()> {
        self.bytes = self.bytes.saturating_add(bytes);
        if self.bytes > MAX_DECODED_BYTES {
            return Err(Error::TooMany {
                what: "XMP XML decoded tree bytes",
                limit: MAX_DECODED_BYTES,
            });
        }
        Ok(())
    }
}

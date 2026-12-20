//! Page transition field readers.

use alloc::string::String;

use crate::document::Document;
use crate::error::Result;

impl Document {
    /// The page's `/Trans /M` transition motion, when present.
    pub fn page_transition_motion(&self, index: usize) -> Result<Option<String>> {
        Ok(self.page_transition(index)?.and_then(|t| t.motion))
    }

    /// The page's `/Trans /Di` transition direction, when present.
    pub fn page_transition_direction(&self, index: usize) -> Result<Option<String>> {
        Ok(self.page_transition(index)?.and_then(|t| t.direction))
    }
}

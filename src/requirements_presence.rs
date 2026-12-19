//! Whether the catalog declares any document requirements.

use crate::document::Document;
use crate::error::Result;

impl Document {
    /// Whether the catalog's `/Requirements` array has at least one entry.
    pub fn has_requirements(&self) -> Result<bool> {
        Ok(!self.requirements()?.is_empty())
    }
}

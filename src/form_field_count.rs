//! Count of the document's AcroForm fields.

use crate::document::Document;
use crate::error::Result;

impl Document {
    /// Number of fully-resolved AcroForm fields; zero without a form.
    pub fn form_field_count(&self) -> Result<usize> {
        Ok(crate::forms::fields(self)?.len())
    }
}

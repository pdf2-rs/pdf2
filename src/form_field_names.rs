//! Fully-qualified names of the document's AcroForm fields.

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::Result;

impl Document {
    /// Fully-qualified AcroForm field names in document order.
    pub fn form_field_names(&self) -> Result<Vec<String>> {
        Ok(crate::forms::fields(self)?
            .into_iter()
            .map(|field| field.name)
            .collect())
    }
}

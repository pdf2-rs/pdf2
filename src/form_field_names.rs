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

    /// AcroForm field `/Ff` flag values in document order.
    pub fn form_field_flags(&self) -> Result<Vec<i64>> {
        Ok(crate::forms::fields(self)?
            .into_iter()
            .map(|field| field.flags)
            .collect())
    }

    /// AcroForm field `/FT` type names in document order.
    pub fn form_field_kinds(&self) -> Result<Vec<String>> {
        Ok(crate::forms::fields(self)?
            .into_iter()
            .map(|field| String::from(field.kind.as_name()))
            .collect())
    }

    /// AcroForm field `/Q` quadding values in document order.
    pub fn form_field_quaddings(&self) -> Result<Vec<i64>> {
        Ok(crate::forms::fields(self)?
            .into_iter()
            .map(|field| field.quadding)
            .collect())
    }

    /// AcroForm field `/DA` default appearance strings in document order.
    pub fn form_field_default_appearances(&self) -> Result<Vec<Option<String>>> {
        Ok(crate::forms::fields(self)?
            .into_iter()
            .map(|field| field.default_appearance)
            .collect())
    }

    /// AcroForm field values as text, empty when absent.
    pub fn form_field_values(&self) -> Result<Vec<String>> {
        Ok(crate::forms::fields(self)?
            .into_iter()
            .map(|field| {
                field
                    .value
                    .map(|value| String::from(value.as_text()))
                    .unwrap_or_default()
            })
            .collect())
    }

    /// AcroForm field default values as text, empty when absent.
    pub fn form_field_default_values(&self) -> Result<Vec<String>> {
        Ok(crate::forms::fields(self)?
            .into_iter()
            .map(|field| {
                field
                    .default
                    .map(|value| String::from(value.as_text()))
                    .unwrap_or_default()
            })
            .collect())
    }
}

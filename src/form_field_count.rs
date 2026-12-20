//! Count of the document's AcroForm fields.

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::Result;

impl Document {
    /// Number of fully-resolved AcroForm fields; zero without a form.
    pub fn form_field_count(&self) -> Result<usize> {
        Ok(crate::forms::fields(self)?.len())
    }

    /// Names of AcroForm fields whose `/Ff` ReadOnly bit (1) is set.
    pub fn form_field_read_only_names(&self) -> Result<Vec<String>> {
        Ok(crate::forms::fields(self)?
            .into_iter()
            .filter(|field| field.flags & 1 != 0)
            .map(|field| field.name)
            .collect())
    }

    /// Names of AcroForm fields whose `/Ff` Required bit (2) is set.
    pub fn form_field_required_names(&self) -> Result<Vec<String>> {
        Ok(crate::forms::fields(self)?
            .into_iter()
            .filter(|field| field.flags & 2 != 0)
            .map(|field| field.name)
            .collect())
    }

    /// Names of AcroForm fields whose `/Ff` Multiline bit (12) is set.
    pub fn form_field_multiline_names(&self) -> Result<Vec<String>> {
        Ok(crate::forms::fields(self)?
            .into_iter()
            .filter(|field| field.flags & (1 << 12) != 0)
            .map(|field| field.name)
            .collect())
    }

    /// Names of AcroForm fields whose `/Ff` Password bit (13) is set.
    pub fn form_field_password_names(&self) -> Result<Vec<String>> {
        Ok(crate::forms::fields(self)?
            .into_iter()
            .filter(|field| field.flags & (1 << 13) != 0)
            .map(|field| field.name)
            .collect())
    }

    /// Names of choice AcroForm fields in document order.
    pub fn form_field_choice_names(&self) -> Result<Vec<String>> {
        Ok(crate::forms::fields(self)?
            .into_iter()
            .filter(|field| field.kind == crate::forms::FieldKind::Choice)
            .map(|field| field.name)
            .collect())
    }

    /// Names of signature AcroForm fields in document order.
    pub fn form_field_signature_names(&self) -> Result<Vec<String>> {
        Ok(crate::forms::fields(self)?
            .into_iter()
            .filter(|field| field.kind == crate::forms::FieldKind::Signature)
            .map(|field| field.name)
            .collect())
    }
}

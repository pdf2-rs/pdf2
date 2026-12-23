//! Complete AcroForm field metadata (12.7.3).

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::Result;
use crate::forms::{Field, FieldKind};
use crate::object::{Dictionary, Object};

/// The human-facing and layout metadata carried by an AcroForm field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormFieldMetadata {
    /// Fully-qualified field name.
    pub name: String,
    /// Field kind (`/FT`).
    pub kind: FieldKind,
    /// `/TU`: the tooltip shown to users.
    pub tooltip: Option<String>,
    /// `/TM`: the field's mapping name.
    pub mapping_name: Option<String>,
    /// `/RV`: the rich-text value, when present.
    pub rich_text_value: Option<String>,
    /// `/DS`: the default style string, when present.
    pub default_style: Option<String>,
    /// `/MaxLen`: the maximum text length, when present.
    pub max_length: Option<i64>,
}

fn field_string(document: &Document, dict: &Dictionary, key: &[u8]) -> Result<Option<String>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match document.resolve_shallow(Some(value))? {
        Some(Object::String(text)) => Ok(Some(crate::caps::text(&text)?)),
        Some(Object::Null) | None => Ok(None),
        Some(_) => Err(crate::Error::malformed(
            "a form field metadata entry is not a string",
        )),
    }
}

fn field_entry(document: &Document, field: &Field, key: &[u8]) -> Result<Option<String>> {
    for id in &field.ids {
        if let Some(dict) = document.get_object(*id)?.as_dict()
            && let Some(value) = field_string(document, dict, key)?
        {
            return Ok(Some(value));
        }
    }
    for widget in &field.widgets {
        if let Some(value) = field_string(document, &widget.dict, key)? {
            return Ok(Some(value));
        }
    }
    Ok(None)
}

impl Document {
    /// Complete metadata for every AcroForm field, in document order.
    pub fn form_field_metadata(&self) -> Result<Vec<FormFieldMetadata>> {
        let fields = crate::forms::fields(self)?;
        let mut out = Vec::with_capacity(fields.len());
        for field in &fields {
            out.push(FormFieldMetadata {
                name: field.name.clone(),
                kind: field.kind,
                tooltip: field_entry(self, field, b"TU")?,
                mapping_name: field_entry(self, field, b"TM")?,
                rich_text_value: field_entry(self, field, b"RV")?,
                default_style: field_entry(self, field, b"DS")?,
                max_length: field.max_length(self)?,
            });
        }
        Ok(out)
    }
}

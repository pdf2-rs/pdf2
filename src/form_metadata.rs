//! Complete AcroForm field metadata (12.7.3).

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::forms::{Field, FieldKind};
use crate::object::{Dictionary, Object, PdfString};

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

fn field_string(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
    allow_stream: bool,
) -> Result<Option<String>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match document.resolve_shallow(Some(value))? {
        Some(Object::String(text)) => Ok(Some(crate::caps::text(&text)?)),
        // Table 229: /RV may be a text string or a text stream.
        Some(Object::Stream(stream)) if allow_stream => {
            let bytes = document.decode_stream(&stream)?;
            let text = PdfString::literal(bytes);
            Ok(Some(crate::caps::text(&text)?))
        }
        Some(Object::Null) | None => Ok(None),
        Some(_) => Err(crate::Error::malformed(
            "a form field metadata entry is not a string",
        )),
    }
}

fn field_entry(
    document: &Document,
    field: &Field,
    key: &[u8],
    allow_stream: bool,
) -> Result<Option<String>> {
    for id in &field.ids {
        if let Some(dict) = document.get_object(*id)?.as_dict()
            && let Some(value) = field_string(document, dict, key, allow_stream)?
        {
            return Ok(Some(value));
        }
    }
    for widget in &field.widgets {
        if let Some(value) = field_string(document, &widget.dict, key, allow_stream)? {
            return Ok(Some(value));
        }
    }
    Ok(None)
}

fn tab_index_of(document: &Document, dict: &Dictionary) -> Result<Option<i64>> {
    let Some(value) = dict.get(b"TI") else {
        return Ok(None);
    };
    match document.resolve_shallow(Some(value))? {
        Some(Object::Integer(index)) if index >= 0 => Ok(Some(index)),
        Some(Object::Integer(_)) => Err(Error::malformed("a form field /TI is negative")),
        Some(Object::Null) | None => Ok(None),
        Some(_) => Err(Error::malformed("a form field /TI is not an integer")),
    }
}

fn field_tab_index(document: &Document, field: &Field) -> Result<Option<i64>> {
    for id in &field.ids {
        if let Some(dict) = document.get_object(*id)?.as_dict()
            && let Some(index) = tab_index_of(document, dict)?
        {
            return Ok(Some(index));
        }
    }
    for widget in &field.widgets {
        if let Some(index) = tab_index_of(document, &widget.dict)? {
            return Ok(Some(index));
        }
    }
    Ok(None)
}

impl Document {
    /// Each AcroForm field's `/TI` tab order index in document order.
    ///
    /// `/TI` is inheritable (Table 220); an absent or null entry yields
    /// `None` rather than the default `0`, and an inherited or indirect
    /// integer is resolved. A non-integer or negative `/TI` is refused.
    pub fn form_field_tab_indexes(&self) -> Result<Vec<Option<i64>>> {
        let fields = crate::forms::fields(self)?;
        let mut out = Vec::with_capacity(fields.len());
        for field in &fields {
            out.push(field_tab_index(self, field)?);
        }
        Ok(out)
    }

    /// Complete metadata for every AcroForm field, in document order.
    pub fn form_field_metadata(&self) -> Result<Vec<FormFieldMetadata>> {
        let fields = crate::forms::fields(self)?;
        let mut out = Vec::with_capacity(fields.len());
        for field in &fields {
            out.push(FormFieldMetadata {
                name: field.name.clone(),
                kind: field.kind,
                tooltip: field_entry(self, field, b"TU", false)?,
                mapping_name: field_entry(self, field, b"TM", false)?,
                rich_text_value: field_entry(self, field, b"RV", true)?,
                default_style: field_entry(self, field, b"DS", false)?,
                max_length: field.max_length(self)?,
            });
        }
        Ok(out)
    }
}

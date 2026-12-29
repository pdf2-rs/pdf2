//! Bounded FDF serialization for [`FormData`].
//!
//! The supported subset is one FDF 1.2 document: a `%FDF-1.2` header, one
//! indirect object holding `<< /FDF << /Fields [ ... ] >> >>`, a trailer with
//! `/Root` pointing at that object, and `%%EOF`. Every field dictionary carries
//! `/T` (the fully-qualified name) and `/FT` (the field kind), with optional
//! `/V` (value), `/DV` (default), `/Opt` (choice options) and `/I` (choice
//! selected indices). Objects must be direct: references and streams inside the
//! field tree are refused.
//!
//! Field names and values are PDF text strings (PDFDocEncoding or UTF-16BE
//! behind a BOM, with literal-string escaping); button states are PDF names.
//! Choice `/Opt` entries are either one string or a two-string
//! `[export display]` array. `/I` entries are zero-based `/Opt` indices and,
//! when `/V` is present, must name the same selection.
//!
//! Limits mirror the JSON form-data shape: at most 65,536 fields, at most
//! 4,096 choices or selected values per field, and 4,096-byte text strings.
//! Inputs larger than 16 MiB are refused before parsing.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::caps;
use crate::encoding::pdfdoc_encode;
use crate::error::{Error, Result};
use crate::form_data::{FormData, FormDataField};
use crate::forms::FieldKind;
use crate::object::{Dictionary, Object, PdfString};

mod parse;

/// Largest field list one FDF document may carry.
const MAX_FIELDS: usize = 65_536;
/// Largest `/Opt` choice list or selected-value list on one field.
const MAX_OPTIONS: usize = 4096;
/// Largest FDF input `from_fdf` accepts.
const MAX_FDF_BYTES: usize = 16 << 20;

impl FormData {
    /// Serialize this form data as a bounded FDF 1.2 document.
    ///
    /// The output carries every [`FormDataField`] in order: `/T`, `/FT`,
    /// optional `/V` and `/DV`, and for choice fields `/Opt` plus `/I` when
    /// every selected value matches an option. Strings use PDF text encoding
    /// with parentheses, backslashes and non-ASCII characters escaped.
    ///
    /// Refuses more than 65,536 fields, more than 4,096 choices or selected
    /// values on one field, text longer than 4,096 bytes, and fields whose
    /// values do not match their kind (for example a text field with a
    /// `values` list or a signature with a value).
    pub fn to_fdf(&self) -> Result<Vec<u8>> {
        if self.fields.len() > MAX_FIELDS {
            return Err(Error::TooMany {
                what: "FDF form fields",
                limit: MAX_FIELDS,
            });
        }
        let mut fields = Vec::with_capacity(self.fields.len());
        for field in &self.fields {
            fields.push(write_field(field)?);
        }
        let mut fdf = Dictionary::new();
        fdf.insert(b"Fields", Object::Array(fields));
        let mut root = Dictionary::new();
        root.insert(b"FDF", Object::Dictionary(fdf));
        let mut out = Vec::new();
        out.extend_from_slice(b"%FDF-1.2\n1 0 obj\n");
        Object::Dictionary(root).write_to(&mut out);
        out.extend_from_slice(b"\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n");
        Ok(out)
    }

    /// Parse a bounded FDF 1.2 document into [`FormData`].
    ///
    /// Only the subset written by [`FormData::to_fdf`] is accepted: unknown
    /// dictionary keys, indirect references, streams, wrong value types,
    /// missing `/T` or `/FT`, malformed or truncated input, an inconsistent
    /// `/V` and `/I`, and over-limit counts or strings are refused with an
    /// error. No partial result is returned.
    pub fn from_fdf(bytes: &[u8]) -> Result<FormData> {
        parse::parse(bytes)
    }
}

fn write_field(field: &FormDataField) -> Result<Object> {
    let name = field.name.as_str();
    if field.values.len() > MAX_OPTIONS {
        return Err(Error::TooMany {
            what: "a field's selected values",
            limit: MAX_OPTIONS,
        });
    }
    if field.choices.len() > MAX_OPTIONS {
        return Err(Error::TooMany {
            what: "a field's /Opt choices",
            limit: MAX_OPTIONS,
        });
    }
    let mut dict = Dictionary::new();
    dict.insert(b"T", text_object(name)?);
    dict.insert(
        b"FT",
        Object::name(field.kind.as_name().as_bytes().to_vec()),
    );
    match field.kind {
        FieldKind::Text | FieldKind::Button => {
            if !field.values.is_empty() {
                return Err(Error::form(format!(
                    "field `{name}`: /{} field carries a `values` list",
                    field.kind.as_name()
                )));
            }
            if !field.choices.is_empty() {
                return Err(Error::form(format!(
                    "field `{name}`: /{} field carries `choices`",
                    field.kind.as_name()
                )));
            }
            if let Some(value) = &field.value {
                write_single_value(&mut dict, b"V", field.kind, value)?;
            }
            if let Some(default) = &field.default {
                write_single_value(&mut dict, b"DV", field.kind, default)?;
            }
        }
        FieldKind::Choice => {
            if let Some(value) = &field.value
                && !field.values.is_empty()
                && value != &field.values[0]
            {
                return Err(Error::form(format!(
                    "choice field `{name}` has conflicting `value` and `values`"
                )));
            }
            let selected: Vec<&str> = if !field.values.is_empty() {
                field.values.iter().map(String::as_str).collect()
            } else if let Some(value) = field.value.as_deref()
                && !value.is_empty()
            {
                vec![value]
            } else {
                Vec::new()
            };
            if selected.len() == 1 {
                dict.insert(b"V", text_object(selected[0])?);
            } else if selected.len() > 1 {
                let mut items = Vec::with_capacity(selected.len());
                for value in &selected {
                    items.push(text_object(value)?);
                }
                dict.insert(b"V", Object::Array(items));
            }
            if !selected.is_empty() && !field.choices.is_empty() {
                let mut indices = Vec::with_capacity(selected.len());
                let mut complete = true;
                for value in &selected {
                    if let Some(index) = field
                        .choices
                        .iter()
                        .position(|choice| choice.export == *value)
                    {
                        indices.push(Object::Integer(index as i64));
                    } else {
                        complete = false;
                        break;
                    }
                }
                if complete {
                    dict.insert(b"I", Object::Array(indices));
                }
            }
            if let Some(default) = &field.default {
                dict.insert(b"DV", text_object(default)?);
            }
            if !field.choices.is_empty() {
                let mut options = Vec::with_capacity(field.choices.len());
                for choice in &field.choices {
                    if choice.export == choice.display {
                        options.push(text_object(&choice.export)?);
                    } else {
                        options.push(Object::Array(vec![
                            text_object(&choice.export)?,
                            text_object(&choice.display)?,
                        ]));
                    }
                }
                dict.insert(b"Opt", Object::Array(options));
            }
        }
        FieldKind::Signature => {
            if field.value.is_some()
                || !field.values.is_empty()
                || field.default.is_some()
                || !field.choices.is_empty()
            {
                return Err(Error::form(format!(
                    "signature field `{name}` carries no value, default or choices"
                )));
            }
        }
    }
    Ok(Object::Dictionary(dict))
}

fn write_single_value(
    dict: &mut Dictionary,
    key: &[u8],
    kind: FieldKind,
    value: &str,
) -> Result<()> {
    let object = match kind {
        FieldKind::Button => {
            caps::check_text(value)?;
            Object::Name(value.as_bytes().to_vec())
        }
        _ => text_object(value)?,
    };
    dict.insert(key.to_vec(), object);
    Ok(())
}

fn text_object(text: &str) -> Result<Object> {
    caps::check_text(text)?;
    Ok(Object::String(PdfString::literal(pdfdoc_encode(text))))
}

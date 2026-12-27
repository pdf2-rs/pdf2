//! Portable AcroForm field data: a stable export shape and an atomic import.
//!
//! Export reads every AcroForm field through [`crate::forms::fields`] into
//! [`FormData`]: field names, kinds, current values, defaults and choice
//! options. Import applies values by field name through the existing
//! [`MutableDocument::set_text`], [`MutableDocument::set_button`] and
//! [`MutableDocument::set_choice_with_need_appearances`] writers, refusing
//! unknown, wrong-kind and read-only fields atomically.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::document::Document;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::forms::{ChoiceOption, Field, FieldKind};

/// Exported AcroForm data: every field in document order.
///
/// The JSON shape used by the CLI is `{"fields":[...]}`; each field object has
/// `name`, `kind`, `value` and `default`, with `values` and `choices` added for
/// choice fields:
///
/// ```json
/// {
///   "fields": [
///     {
///       "name": "Name.First",
///       "kind": "Tx",
///       "value": "Ada",
///       "values": [],
///       "default": null,
///       "choices": []
///     },
///     {
///       "name": "Pick",
///       "kind": "Ch",
///       "value": "beta",
///       "values": ["beta"],
///       "default": null,
///       "choices": [
///         {"export": "alpha", "display": "Alpha"},
///         {"export": "beta", "display": "Beta"}
///       ]
///     }
///   ]
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FormData {
    /// One entry per AcroForm field, in document order.
    pub fields: Vec<FormDataField>,
}

/// One field in a [`FormData`] export or import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormDataField {
    /// Fully-qualified field name: ancestor `/T` values joined with `.`.
    pub name: String,
    /// The field kind (`/FT`).
    pub kind: FieldKind,
    /// The primary value: a text value, a button state name, or the first
    /// selected choice value. `None` means no value is present or supplied.
    pub value: Option<String>,
    /// Every selected value of a choice field, in `/V` order. Empty for text,
    /// button and signature fields.
    pub values: Vec<String>,
    /// The default value (`/DV`), in the same representation as [`Self::value`].
    pub default: Option<String>,
    /// The `/Opt` choices of a choice field; empty for every other kind.
    pub choices: Vec<ChoiceOption>,
}

impl Document {
    /// Export every AcroForm field as [`FormData`], in document order.
    ///
    /// Text and button values are their text and state names. Choice fields
    /// carry every selected value in [`FormDataField::values`] and their `/Opt`
    /// options in [`FormDataField::choices`]. Signature fields carry no value
    /// because a signature's `/V` is a signature dictionary rather than form
    /// data. A document without an `/AcroForm` exports an empty list.
    pub fn form_data(&self) -> Result<FormData> {
        let fields = crate::forms::fields(self)?;
        let mut out = Vec::with_capacity(fields.len());
        for field in &fields {
            out.push(export_field(self, field)?);
        }
        Ok(FormData { fields: out })
    }
}

fn export_field(document: &Document, field: &Field) -> Result<FormDataField> {
    let (value, values, default) = match field.kind {
        FieldKind::Signature => (None, Vec::new(), None),
        FieldKind::Choice => {
            let mut values = field.choice_values(document)?;
            if values.len() == 1 && values[0].is_empty() {
                values.clear();
            }
            let value = values.first().cloned();
            let default = field
                .default
                .as_ref()
                .map(|default| String::from(default.as_text()));
            (value, values, default)
        }
        FieldKind::Text | FieldKind::Button => {
            let value = field
                .value
                .as_ref()
                .map(|value| String::from(value.as_text()));
            let default = field
                .default
                .as_ref()
                .map(|default| String::from(default.as_text()));
            (value, Vec::new(), default)
        }
    };
    let choices = if field.kind == FieldKind::Choice {
        field.choices(document)?
    } else {
        Vec::new()
    };
    Ok(FormDataField {
        name: field.name.clone(),
        kind: field.kind,
        value,
        values,
        default,
        choices,
    })
}

impl MutableDocument {
    /// Import field values from `data` by fully-qualified field name.
    ///
    /// Each entry's `kind` must match the document field's kind; a choice
    /// field uses [`FormDataField::values`] when non-empty, otherwise its
    /// `value` (an empty string clears the selection). Entries whose `value`
    /// is `None` and whose `values` is empty are skipped, so an exported
    /// signature or unset field imports as a no-op.
    ///
    /// A read-only field accepts its current value unchanged as a no-op and
    /// refuses any other value. Unknown names, wrong kinds and value refusals
    /// from the underlying writers are reported as [`Error::Form`]. The whole
    /// import is one transaction: a refusal leaves the overlay unchanged.
    pub fn import_form_data(&mut self, data: &FormData) -> Result<()> {
        self.import_form_data_with_need_appearances(data, None)
    }

    /// Import field values with an explicit `/NeedAppearances` preference for
    /// text and choice fields, matching
    /// [`set_choice_with_need_appearances`](Self::set_choice_with_need_appearances).
    ///
    /// Every rule of [`import_form_data`](Self::import_form_data) applies.
    pub fn import_form_data_with_need_appearances(
        &mut self,
        data: &FormData,
        need_appearances: Option<bool>,
    ) -> Result<()> {
        self.atomic(|edit| edit.import_form_data_inner(data, need_appearances))
    }

    fn import_form_data_inner(
        &mut self,
        data: &FormData,
        need_appearances: Option<bool>,
    ) -> Result<()> {
        let fields = crate::forms::fields(self.base())?;
        for entry in &data.fields {
            let Some(field) = fields.iter().find(|field| field.name == entry.name) else {
                return Err(Error::form(format!("no field named `{}`", entry.name)));
            };
            if field.kind != entry.kind {
                return Err(Error::form(format!(
                    "field `{}` is a /{} field, not /{}",
                    entry.name,
                    field.kind.as_name(),
                    entry.kind.as_name()
                )));
            }
            match entry.kind {
                FieldKind::Text => {
                    if !entry.values.is_empty() {
                        return Err(Error::form(format!(
                            "text field `{}` carries a `values` list",
                            entry.name
                        )));
                    }
                    let Some(value) = entry.value.as_deref() else {
                        continue;
                    };
                    if field.is_read_only() {
                        let current = field.value.as_ref().map(|value| value.as_text());
                        if current != Some(value) {
                            return read_only(&entry.name);
                        }
                        continue;
                    }
                    self.set_text(&entry.name, value, need_appearances)?;
                }
                FieldKind::Button => {
                    if !entry.values.is_empty() {
                        return Err(Error::form(format!(
                            "button field `{}` carries a `values` list",
                            entry.name
                        )));
                    }
                    let Some(state) = entry.value.as_deref() else {
                        continue;
                    };
                    if field.is_read_only() {
                        let current = field.value.as_ref().map(|value| value.as_text());
                        if current != Some(state) {
                            return read_only(&entry.name);
                        }
                        continue;
                    }
                    self.set_button(&entry.name, state)?;
                }
                FieldKind::Choice => {
                    let selected: Vec<&str>;
                    if !entry.values.is_empty() {
                        if let Some(value) = entry.value.as_deref()
                            && value != entry.values[0]
                        {
                            return Err(Error::form(format!(
                                "choice field `{}` has conflicting `value` and `values`",
                                entry.name
                            )));
                        }
                        selected = entry.values.iter().map(String::as_str).collect();
                    } else if let Some(value) = entry.value.as_deref() {
                        if value.is_empty() {
                            selected = Vec::new();
                        } else {
                            selected = vec![value];
                        }
                    } else {
                        continue;
                    }
                    if field.is_read_only() {
                        let mut current = field.choice_values(self.base())?;
                        if current.len() == 1 && current[0].is_empty() {
                            current.clear();
                        }
                        let wanted: Vec<String> =
                            selected.iter().map(|value| String::from(*value)).collect();
                        if current != wanted {
                            return read_only(&entry.name);
                        }
                        continue;
                    }
                    self.set_choice_with_need_appearances(
                        &entry.name,
                        &selected,
                        need_appearances,
                    )?;
                }
                FieldKind::Signature => {
                    if entry.value.is_some() || !entry.values.is_empty() {
                        return Err(Error::form(format!(
                            "field `{}` is a signature and cannot be filled",
                            entry.name
                        )));
                    }
                }
            }
        }
        Ok(())
    }
}

fn read_only(name: &str) -> Result<()> {
    Err(Error::form(format!("field `{name}` is read-only")))
}

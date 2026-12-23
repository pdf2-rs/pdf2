//! Choice-field `/Opt` option authoring (§12.7.4.4).

use alloc::format;
use alloc::vec::Vec;

use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::forms::{ChoiceOption, FieldKind};
use crate::object::{Object, PdfString};

fn option_string(text: &str) -> Result<Object> {
    crate::caps::check_text(text)?;
    let mut string = PdfString::literal(Vec::new());
    string.set_text_value(text);
    Ok(Object::String(string))
}

fn choice_write_id(edit: &MutableDocument, name: &str) -> Result<crate::object::ObjectId> {
    let fields = crate::forms::fields(edit.base())?;
    let Some(field) = fields.iter().find(|field| field.name == name) else {
        return Err(Error::form(format!("no field named `{name}`")));
    };
    if field.kind != FieldKind::Choice {
        return Err(Error::form(format!("field `{name}` is not a choice")));
    }
    let field = edit.overlay_field(field)?;
    field
        .write_id()
        .ok_or_else(|| Error::form(format!("field `{name}` has no object to write")))
}

impl MutableDocument {
    /// Replace a choice field's `/Opt` option list (§12.7.4.4).
    ///
    /// Each [`ChoiceOption`] with distinct export and display text is written
    /// as a two-string array, and one whose export equals its display as a
    /// single string. Empty export values, duplicate export values, more than
    /// 4096 options and text past the reader's limit are refused. A selection
    /// in `/V` must still match an option unless the field is an editable
    /// combo; matching selections refresh `/I` to the new option indices.
    /// Everything is validated before the field changes, and an empty slice
    /// removes `/Opt` like [`clear_field_options`](Self::clear_field_options).
    pub fn set_field_options(&mut self, name: &str, options: &[ChoiceOption]) -> Result<()> {
        if options.is_empty() {
            return self.clear_field_options(name);
        }
        self.atomic(|edit| edit.set_field_options_inner(name, options))
    }

    fn set_field_options_inner(&mut self, name: &str, options: &[ChoiceOption]) -> Result<()> {
        if options.len() > 4096 {
            return Err(Error::TooMany {
                what: "choice field /Opt entries",
                limit: 4096,
            });
        }
        let mut seen = alloc::collections::BTreeSet::new();
        for option in options {
            crate::caps::check_text(&option.export)?;
            crate::caps::check_text(&option.display)?;
            if option.export.is_empty() {
                return Err(Error::malformed(
                    "a choice option export value must not be empty",
                ));
            }
            if !seen.insert(option.export.clone()) {
                return Err(Error::malformed(
                    "choice option export values must be unique",
                ));
            }
        }
        let fields = crate::forms::fields(self.base())?;
        let Some(field) = fields.iter().find(|field| field.name == name) else {
            return Err(Error::form(format!("no field named `{name}`")));
        };
        if field.kind != FieldKind::Choice {
            return Err(Error::form(format!("field `{name}` is not a choice")));
        }
        let field = self.overlay_field(field)?;
        let selected = self.choice_values_overlay(&field)?;
        let mut indices = Vec::new();
        for value in &selected {
            match options
                .iter()
                .position(|option| option.export == *value || option.display == *value)
            {
                Some(index) => indices.push(Object::Integer(index as i64)),
                None if field.is_editable() => {
                    indices.clear();
                    break;
                }
                None => {
                    return Err(Error::form(format!(
                        "field `{name}` selects `{value}`, which is not an option"
                    )));
                }
            }
        }
        let id = field
            .write_id()
            .ok_or_else(|| Error::form(format!("field `{name}` has no object to write")))?;
        let mut dict =
            self.get_object(id)?.as_dict().cloned().ok_or_else(|| {
                Error::form(format!("field `{name}`'s object is not a dictionary"))
            })?;
        let mut items = Vec::with_capacity(options.len());
        for option in options {
            if option.export == option.display {
                items.push(option_string(&option.export)?);
            } else {
                items.push(Object::Array(alloc::vec![
                    option_string(&option.export)?,
                    option_string(&option.display)?,
                ]));
            }
        }
        dict.insert("Opt", Object::Array(items));
        if indices.len() == selected.len() && !selected.is_empty() {
            dict.insert("I", Object::Array(indices));
        } else {
            dict.remove(b"I");
        }
        self.set_object(id, Object::Dictionary(dict));
        Ok(())
    }

    /// Remove a choice field's `/Opt` option list and its `/I` selection
    /// indices, keeping `/V` untouched (§12.7.4.4).
    ///
    /// A missing field, a non-choice field or a field with no object to write
    /// is refused before anything changes.
    pub fn clear_field_options(&mut self, name: &str) -> Result<()> {
        self.atomic(|edit| {
            let id = choice_write_id(edit, name)?;
            let mut dict = edit.get_object(id)?.as_dict().cloned().ok_or_else(|| {
                Error::form(format!("field `{name}`'s object is not a dictionary"))
            })?;
            dict.remove(b"Opt");
            dict.remove(b"I");
            edit.set_object(id, Object::Dictionary(dict));
            Ok(())
        })
    }
}

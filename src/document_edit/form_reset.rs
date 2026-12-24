//! Reset form fields to their `/DV` default values (§12.7.4).

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::forms::{Field, FieldKind, inherited_entry};
use crate::object::{Object, PdfString};

fn text_string(value: &str) -> Object {
    let mut string = PdfString::literal(Vec::new());
    string.set_text_value(value);
    Object::String(string)
}

fn parse_default(value: &Object) -> Result<Vec<String>> {
    match value {
        Object::String(string) => Ok(vec![crate::caps::text(string)?]),
        Object::Name(name) => Ok(vec![crate::caps::bytes(name)?]),
        Object::Array(items) => {
            if items.len() > 4096 {
                return Err(Error::TooMany {
                    what: "a form field /DV array's entries",
                    limit: 4096,
                });
            }
            let mut out = Vec::new();
            for item in items {
                match item {
                    Object::String(string) => out.push(crate::caps::text(string)?),
                    Object::Name(name) => out.push(crate::caps::bytes(name)?),
                    Object::Null => {}
                    _ => {
                        return Err(Error::malformed(
                            "a form field /DV array holds a non-string entry",
                        ));
                    }
                }
            }
            Ok(out)
        }
        Object::Null => Ok(Vec::new()),
        _ => Err(Error::malformed(
            "a form field /DV is neither a string, a name nor an array",
        )),
    }
}

impl MutableDocument {
    /// Reset one form field to its default value (`/DV`, §12.7.4).
    ///
    /// Writes `/V` from the field's default (removing `/V` when it has none),
    /// refreshes `/I` for a choice selection, sets button `/AS` states to the
    /// default state or `/Off`, and regenerates a text or choice appearance
    /// when possible. Read-only fields may be reset. Refuses an unknown field
    /// and signature fields; any failure rolls the overlay back.
    pub fn reset_form_field(&mut self, name: &str) -> Result<()> {
        self.atomic(|edit| {
            let fields = crate::forms::fields(edit.base())?;
            let Some(field) = fields.iter().find(|field| field.name == name) else {
                return Err(Error::form(format!("no field named `{name}`")));
            };
            edit.reset_field_inner(field).map(|_| ())
        })
    }

    /// Reset every form field to its default value (`/DV`, §12.7.4).
    ///
    /// Applies [`reset_form_field`](Self::reset_form_field) to every field in
    /// document order, skipping signature fields, and sets
    /// `/AcroForm /NeedAppearances` when any text or choice appearance could
    /// not be regenerated. Any failure rolls the whole reset back.
    pub fn reset_form(&mut self) -> Result<()> {
        self.atomic(|edit| {
            let fields = crate::forms::fields(edit.base())?;
            let mut need = false;
            for field in &fields {
                if field.kind == FieldKind::Signature {
                    continue;
                }
                if edit.reset_field_inner(field)? {
                    need = true;
                }
            }
            if need {
                edit.set_need_appearances(true)?;
            } else if !fields.is_empty() {
                edit.clear_need_appearances()?;
            }
            Ok(())
        })
    }

    /// Returns whether the reset left the appearance unregenerated.
    fn reset_field_inner(&mut self, field: &Field) -> Result<bool> {
        if field.kind == FieldKind::Signature {
            return Err(Error::form(format!(
                "field `{}` is a signature and cannot be reset",
                field.name
            )));
        }
        let default = match inherited_entry(self, &field.ids, b"DV")? {
            Some(value) => parse_default(&value)?,
            None => Vec::new(),
        };
        match field.kind {
            FieldKind::Text => {
                let id = field.write_id().ok_or_else(|| {
                    Error::form(format!("field `{}` has no object to write", field.name))
                })?;
                let mut dict = self.get_object(id)?.as_dict().cloned().ok_or_else(|| {
                    Error::form(format!(
                        "field `{}`'s object is not a dictionary",
                        field.name
                    ))
                })?;
                let value = default.first().cloned().unwrap_or_default();
                match default.first() {
                    Some(text) => {
                        dict.insert("V", text_string(text));
                    }
                    None => {
                        dict.remove(b"V");
                    }
                }
                self.set_object(id, Object::Dictionary(dict));
                let field = self.overlay_field(field)?;
                Ok(!self.regenerate_text_appearance(&field, &value)?)
            }
            FieldKind::Choice => {
                let overlaid = self.overlay_field(field)?;
                let options = self.choice_options_overlay(&overlaid)?;
                let mut stored = Vec::new();
                let mut indices = Vec::new();
                for wanted in &default {
                    match options.as_ref().and_then(|options| {
                        options.iter().position(|option| {
                            option.export == *wanted || option.display == *wanted
                        })
                    }) {
                        Some(index) => {
                            if let Some(option) = options.as_ref().and_then(|o| o.get(index)) {
                                stored.push(option.export.clone());
                            } else {
                                stored.push(wanted.clone());
                            }
                            #[allow(clippy::cast_possible_truncation)]
                            indices.push(index as i64);
                        }
                        None => stored.push(wanted.clone()),
                    }
                }
                let id = field.write_id().ok_or_else(|| {
                    Error::form(format!("field `{}` has no object to write", field.name))
                })?;
                let mut dict = self.get_object(id)?.as_dict().cloned().ok_or_else(|| {
                    Error::form(format!(
                        "field `{}`'s object is not a dictionary",
                        field.name
                    ))
                })?;
                match stored.as_slice() {
                    [] => {
                        dict.remove(b"V");
                        dict.remove(b"I");
                    }
                    [single] => {
                        dict.insert("V", text_string(single));
                        if indices.is_empty() {
                            dict.remove(b"I");
                        } else {
                            dict.insert("I", Object::Array(vec![Object::Integer(indices[0])]));
                        }
                    }
                    many => {
                        dict.insert(
                            "V",
                            Object::Array(many.iter().map(|text| text_string(text)).collect()),
                        );
                        if indices.is_empty() {
                            dict.remove(b"I");
                        } else {
                            dict.insert(
                                "I",
                                Object::Array(
                                    indices
                                        .iter()
                                        .map(|index| Object::Integer(*index))
                                        .collect(),
                                ),
                            );
                        }
                    }
                }
                self.set_object(id, Object::Dictionary(dict));
                let field = self.overlay_field(field)?;
                let selected = self.choice_values_overlay(&field)?;
                Ok(!self.regenerate_choice_appearance(&field, &selected)?)
            }
            FieldKind::Button => {
                let state = default.first().cloned();
                if let Some(state) = state.as_deref() {
                    let carried = field.widgets.iter().any(|widget| {
                        widget
                            .id
                            .and_then(|id| self.get_object(id).ok())
                            .and_then(|object| object.as_dict().cloned())
                            .and_then(|dict| dict.get(b"AP").cloned())
                            .and_then(|ap| self.resolve(Some(&ap)).ok().flatten())
                            .and_then(|ap| match ap {
                                Object::Dictionary(ap) => ap.get(b"N").cloned(),
                                _ => None,
                            })
                            .and_then(|n| self.resolve(Some(&n)).ok().flatten())
                            .and_then(|n| match n {
                                Object::Dictionary(n) => Some(n),
                                _ => None,
                            })
                            .is_some_and(|n| n.get(state.as_bytes()).is_some())
                    });
                    if !carried {
                        return Err(Error::form(format!(
                            "the /AP of field `{}` does not carry a state named `{state}`",
                            field.name
                        )));
                    }
                }
                let id = field.write_id().ok_or_else(|| {
                    Error::form(format!("field `{}` has no object to write", field.name))
                })?;
                let mut dict = self.get_object(id)?.as_dict().cloned().ok_or_else(|| {
                    Error::form(format!(
                        "field `{}`'s object is not a dictionary",
                        field.name
                    ))
                })?;
                match state.as_deref() {
                    Some(state) => {
                        dict.insert("V", Object::name(state));
                    }
                    None => {
                        dict.remove(b"V");
                    }
                }
                self.set_object(id, Object::Dictionary(dict));
                for widget in &field.widgets {
                    let Some(widget_id) = widget.id else {
                        continue;
                    };
                    let mut widget_dict = self
                        .get_object(widget_id)?
                        .as_dict()
                        .cloned()
                        .ok_or_else(|| {
                            Error::form(format!(
                                "field `{}`'s widget is not a dictionary",
                                field.name
                            ))
                        })?;
                    let state_name = match state.as_deref() {
                        Some(state) => {
                            let has_state = widget_dict
                                .get(b"AP")
                                .cloned()
                                .and_then(|ap| self.resolve(Some(&ap)).ok().flatten())
                                .and_then(|ap| match ap {
                                    Object::Dictionary(ap) => ap.get(b"N").cloned(),
                                    _ => None,
                                })
                                .and_then(|n| self.resolve(Some(&n)).ok().flatten())
                                .and_then(|n| match n {
                                    Object::Dictionary(n) => Some(n),
                                    _ => None,
                                })
                                .is_some_and(|n| n.get(state.as_bytes()).is_some());
                            if has_state { state } else { "Off" }
                        }
                        None => "Off",
                    };
                    widget_dict.insert("AS", Object::name(state_name));
                    self.set_object(widget_id, Object::Dictionary(widget_dict));
                }
                Ok(false)
            }
            FieldKind::Signature => unreachable!(),
        }
    }
}

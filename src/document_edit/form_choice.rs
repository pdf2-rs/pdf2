//! Overlay reads for form fields and choice-field options (12.7.4.4).

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::forms::{ChoiceOption, Field, FieldValue};
use crate::object::Object;

impl MutableDocument {
    /// A field snapshot refreshed with attributes written in this overlay:
    /// flags, quadding, default appearance, value and widget dictionaries.
    pub(crate) fn overlay_field(&self, field: &Field) -> Result<Field> {
        let mut field = field.clone();
        if let Some(id) = field.write_id()
            && let Some(dict) = self.get_object(id)?.as_dict().cloned()
        {
            if let Some(value) = dict.get(b"Ff")
                && let Some(Object::Integer(flags)) = self.resolve(Some(value))?
            {
                field.flags = flags;
            }
            if let Some(value) = dict.get(b"Q")
                && let Some(Object::Integer(quadding)) = self.resolve(Some(value))?
            {
                field.quadding = quadding;
            }
            if let Some(value) = dict.get(b"DA")
                && let Some(Object::String(da)) = self.resolve(Some(value))?
            {
                field.default_appearance = Some(crate::caps::text(&da)?);
            }
            if let Some(value) = dict.get(b"V") {
                field.value = self.overlay_value(value)?;
            }
        }
        for widget in &mut field.widgets {
            if let Some(id) = widget.id
                && let Some(dict) = self.get_object(id)?.as_dict()
            {
                widget.dict = dict.clone();
            }
        }
        Ok(field)
    }

    fn overlay_value(&self, value: &Object) -> Result<Option<FieldValue>> {
        match self.resolve(Some(value))? {
            Some(Object::String(string)) => Ok(Some(FieldValue::Text(crate::caps::text(&string)?))),
            Some(Object::Name(name)) => Ok(Some(FieldValue::Name(crate::caps::bytes(&name)?))),
            Some(Object::Array(items)) => {
                if items.len() > 4096 {
                    return Err(Error::TooMany {
                        what: "a choice field /V array's entries",
                        limit: 4096,
                    });
                }
                let mut texts = Vec::with_capacity(items.len());
                for item in items {
                    match self.resolve(Some(&item))? {
                        Some(Object::String(string)) => {
                            texts.push(crate::caps::text(&string)?);
                        }
                        Some(Object::Null) | None => {}
                        Some(_) => {
                            return Err(Error::malformed(
                                "a field /V array holds something that is not a string",
                            ));
                        }
                    }
                }
                Ok(Some(FieldValue::Text(
                    texts.into_iter().next().unwrap_or_default(),
                )))
            }
            Some(Object::Null) | None => Ok(None),
            Some(_) => Err(Error::malformed(
                "a field /V is neither a string, a name nor an array",
            )),
        }
    }

    /// The selected choice values from the overlay's `/V` entry, inherited from
    /// the nearest ancestor field that carries `/V`.
    pub(crate) fn choice_values_overlay(&self, field: &Field) -> Result<Vec<String>> {
        let mut value = None;
        for id in &field.ids {
            let object = self.get_object(*id)?;
            if let Some(dict) = object.as_dict()
                && let Some(entry) = dict.get(b"V")
            {
                value = Some(entry.clone());
                break;
            }
        }
        let Some(value) = value else {
            return Ok(Vec::new());
        };
        match self.resolve(Some(&value))? {
            Some(Object::String(string)) => Ok(alloc::vec![crate::caps::text(&string)?]),
            Some(Object::Array(items)) => {
                if items.len() > 4096 {
                    return Err(Error::TooMany {
                        what: "a choice field /V array's entries",
                        limit: 4096,
                    });
                }
                let mut values = Vec::with_capacity(items.len());
                for item in items {
                    match self.resolve(Some(&item))? {
                        Some(Object::String(string)) => {
                            values.push(crate::caps::text(&string)?);
                        }
                        Some(Object::Null) | None => {}
                        Some(_) => {
                            return Err(Error::malformed(
                                "a field /V array holds something that is not a string",
                            ));
                        }
                    }
                }
                Ok(values)
            }
            Some(Object::Null) | None => Ok(Vec::new()),
            Some(_) => Err(Error::malformed(
                "a field /V is neither a string nor an array",
            )),
        }
    }

    /// Parse a choice field's `/Opt` from the overlay: `None` when the field
    /// carries no `/Opt`, an error when it is malformed or exceeds the caps.
    pub(crate) fn choice_options_overlay(
        &self,
        field: &Field,
    ) -> Result<Option<Vec<ChoiceOption>>> {
        let Some(id) = field.write_id() else {
            return Ok(None);
        };
        let Some(dict) = self.get_object(id)?.as_dict().cloned() else {
            return Err(Error::malformed("the field's object is not a dictionary"));
        };
        let Some(opt) = dict.get(b"Opt") else {
            return Ok(None);
        };
        let Some(resolved) = self.resolve(Some(opt))? else {
            return Err(Error::malformed("/Opt must be an array"));
        };
        let Object::Array(items) = resolved else {
            return Err(Error::malformed("/Opt must be an array"));
        };
        if items.len() > 4096 {
            return Err(Error::TooMany {
                what: "/Opt entries",
                limit: 4096,
            });
        }
        let mut options = Vec::with_capacity(items.len());
        for item in items {
            if let Object::Array(parts) = &item
                && parts.len() > 4096
            {
                return Err(Error::TooMany {
                    what: "/Opt choice option entries",
                    limit: 4096,
                });
            }
            let resolved_item = match &item {
                Object::Array(_) => item.clone(),
                other => self.resolve(Some(other))?.unwrap_or(Object::Null),
            };
            match resolved_item {
                Object::String(string) => {
                    let text = crate::caps::text(&string)?;
                    options.push(ChoiceOption {
                        export: text.clone(),
                        display: text,
                    });
                }
                Object::Array(parts) => {
                    let mut strings = Vec::new();
                    for part in parts {
                        let string = match &part {
                            Object::String(string) => Some(string.clone()),
                            other => {
                                self.resolve(Some(other))
                                    .ok()
                                    .flatten()
                                    .and_then(|part| match part {
                                        Object::String(string) => Some(string),
                                        _ => None,
                                    })
                            }
                        };
                        if let Some(string) = string {
                            strings.push(crate::caps::text(&string)?);
                        }
                    }
                    match strings.as_slice() {
                        [export, display, ..] => options.push(ChoiceOption {
                            export: export.clone(),
                            display: display.clone(),
                        }),
                        [text] => options.push(ChoiceOption {
                            export: text.clone(),
                            display: text.clone(),
                        }),
                        [] => {}
                    }
                }
                Object::Null => {}
                _ => {
                    return Err(Error::malformed(
                        "a choice option is neither a string nor an array",
                    ));
                }
            }
        }
        Ok(Some(options))
    }

    /// The display string of one selected `/Opt` value, or an editable
    /// combo's literal value when it matches no option.
    pub(crate) fn choice_display(&self, field: &Field, selected: &str) -> Result<Option<String>> {
        let options = self.choice_options_overlay(field)?;
        if let Some(options) = &options {
            for option in options {
                if option.export == selected || option.display == selected {
                    return Ok(Some(option.display.clone()));
                }
            }
        }
        if field.is_editable() {
            Ok(Some(String::from(selected)))
        } else {
            Ok(None)
        }
    }
}

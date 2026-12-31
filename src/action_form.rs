//! Form and optional-content action readers (§12.7.5, §12.6.4.12).

use alloc::string::String;
use alloc::vec::Vec;

use crate::action::Action;
use crate::action_detail::{ActionBudget, ActionDetail, MAX_ACTION_ENTRIES, OcgStateChange};
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

impl Document {
    fn action_file_name(&self, value: Option<&Object>) -> Result<Option<String>> {
        let Some(value) = value else {
            return Ok(None);
        };
        let Some(resolved) = self.resolve_shallow(Some(value))? else {
            return Ok(None);
        };
        match resolved {
            Object::String(string) => Ok(Some(crate::caps::text(&string)?)),
            Object::Dictionary(dict) => {
                let Some(entry) = dict.get(b"UF").or_else(|| dict.get(b"F")) else {
                    return Ok(None);
                };
                match self.resolve_shallow(Some(entry))? {
                    Some(Object::String(string)) => Ok(Some(crate::caps::text(&string)?)),
                    _ => Ok(None),
                }
            }
            _ => Ok(None),
        }
    }

    fn action_flags(&self, dict: &Dictionary) -> Result<Option<u32>> {
        match dict.get(b"Flags") {
            None | Some(Object::Null) => Ok(Some(0)),
            Some(value) => match self.resolve_shallow(Some(value))? {
                Some(Object::Integer(value)) => Ok(u32::try_from(value).ok()),
                Some(Object::Null) | None => Ok(Some(0)),
                Some(_) => Ok(None),
            },
        }
    }

    fn form_fields(
        &self,
        value: Option<&Object>,
        budget: &mut ActionBudget,
    ) -> Result<Option<Vec<String>>> {
        let Some(value) = value else {
            return Ok(Some(Vec::new()));
        };
        let owned;
        let value = match value {
            Object::Reference(id) => {
                // Check an indirect array's length before cloning it.
                owned = self.with_object(*id, |object| {
                    if let Object::Array(items) = object
                        && items.len() > MAX_ACTION_ENTRIES
                    {
                        return Err(Error::TooMany {
                            what: "a form action's /Fields entries",
                            limit: MAX_ACTION_ENTRIES,
                        });
                    }
                    Ok(object.clone())
                })?;
                &owned
            }
            other => other,
        };
        let Object::Array(items) = value else {
            if matches!(value, Object::Null) {
                return Ok(Some(Vec::new()));
            }
            return Ok(None);
        };
        if items.len() > MAX_ACTION_ENTRIES {
            return Err(Error::TooMany {
                what: "a form action's /Fields entries",
                limit: MAX_ACTION_ENTRIES,
            });
        }
        let mut fields = Vec::with_capacity(items.len());
        let mut known: Option<Vec<crate::forms::Field>> = None;
        for item in items {
            match item {
                Object::String(string) => {
                    fields.push(crate::caps::text(string)?);
                    budget.charge(1)?;
                }
                Object::Reference(id) => match self.resolve_shallow(Some(item))? {
                    Some(Object::String(string)) => {
                        fields.push(crate::caps::text(&string)?);
                        budget.charge(1)?;
                    }
                    Some(Object::Dictionary(_)) => {
                        if known.is_none() {
                            known = Some(crate::forms::fields(self)?);
                        }
                        let name = known.as_ref().and_then(|entries| {
                            entries
                                .iter()
                                .find(|field| {
                                    crate::forms::field_write_id(field, None)
                                        .is_ok_and(|target| target == Some(*id))
                                        || field.widgets.iter().any(|widget| widget.id == Some(*id))
                                })
                                .map(|field| field.name.clone())
                        });
                        match name {
                            Some(name) => {
                                fields.push(name);
                                budget.charge(1)?;
                            }
                            None => return Ok(None),
                        }
                    }
                    _ => return Ok(None),
                },
                _ => return Ok(None),
            }
        }
        Ok(Some(fields))
    }

    pub(crate) fn submit_form_action(
        &self,
        dict: &Dictionary,
        budget: &mut ActionBudget,
    ) -> Result<ActionDetail> {
        let Some(file) = self.action_file_name(dict.get(b"F"))? else {
            return Ok(ActionDetail::Action(Action::Other("other")));
        };
        if file.is_empty() {
            return Err(Error::malformed("a /SubmitForm action needs a URL"));
        }
        let Some(fields) = self.form_fields(dict.get(b"Fields"), budget)? else {
            return Ok(ActionDetail::Action(Action::Other("other")));
        };
        let Some(flags) = self.action_flags(dict)? else {
            return Ok(ActionDetail::Action(Action::Other("other")));
        };
        Ok(ActionDetail::SubmitForm {
            file,
            fields,
            flags,
        })
    }

    pub(crate) fn reset_form_action(
        &self,
        dict: &Dictionary,
        budget: &mut ActionBudget,
    ) -> Result<ActionDetail> {
        let Some(fields) = self.form_fields(dict.get(b"Fields"), budget)? else {
            return Ok(ActionDetail::Action(Action::Other("other")));
        };
        let Some(flags) = self.action_flags(dict)? else {
            return Ok(ActionDetail::Action(Action::Other("other")));
        };
        Ok(ActionDetail::ResetForm { fields, flags })
    }

    pub(crate) fn import_data_action(&self, dict: &Dictionary) -> Result<ActionDetail> {
        match self.action_file_name(dict.get(b"F"))? {
            Some(file) => Ok(ActionDetail::ImportData { file }),
            None => Ok(ActionDetail::Action(Action::Other("other"))),
        }
    }

    pub(crate) fn set_ocg_state_action(
        &self,
        dict: &Dictionary,
        budget: &mut ActionBudget,
    ) -> Result<ActionDetail> {
        let Some(state) = dict.get(b"State") else {
            return Ok(ActionDetail::Action(Action::Other("other")));
        };
        let owned;
        let state = match state {
            Object::Reference(id) => {
                // Check an indirect array's length before cloning it.
                owned = self.with_object(*id, |object| {
                    if let Object::Array(items) = object
                        && items.len() > MAX_ACTION_ENTRIES
                    {
                        return Err(Error::TooMany {
                            what: "a /SetOCGState action's /State entries",
                            limit: MAX_ACTION_ENTRIES,
                        });
                    }
                    Ok(object.clone())
                })?;
                &owned
            }
            other => other,
        };
        let Object::Array(items) = state else {
            return Ok(ActionDetail::Action(Action::Other("other")));
        };
        if items.len() > MAX_ACTION_ENTRIES {
            return Err(Error::TooMany {
                what: "a /SetOCGState action's /State entries",
                limit: MAX_ACTION_ENTRIES,
            });
        }
        let mut changes = Vec::new();
        let mut current: Option<u8> = None;
        for item in items {
            match item {
                Object::Name(name) => match name.as_slice() {
                    b"ON" => current = Some(0),
                    b"OFF" => current = Some(1),
                    b"Toggle" => current = Some(2),
                    _ => return Ok(ActionDetail::Action(Action::Other("other"))),
                },
                Object::Reference(id) => {
                    let Some(state) = current else {
                        return Ok(ActionDetail::Action(Action::Other("other")));
                    };
                    let id = *id;
                    changes.push(match state {
                        0 => OcgStateChange::On(id),
                        1 => OcgStateChange::Off(id),
                        _ => OcgStateChange::Toggle(id),
                    });
                    budget.charge(1)?;
                }
                _ => return Ok(ActionDetail::Action(Action::Other("other"))),
            }
        }
        if changes.is_empty() {
            return Ok(ActionDetail::Action(Action::Other("other")));
        }
        let preserve_radio_buttons = match dict.get(b"PreserveRB") {
            None | Some(Object::Null) => true,
            Some(value) => match self.resolve_shallow(Some(value))? {
                Some(Object::Boolean(value)) => value,
                Some(Object::Null) | None => true,
                Some(_) => return Ok(ActionDetail::Action(Action::Other("other"))),
            },
        };
        Ok(ActionDetail::SetOcgState {
            changes,
            preserve_radio_buttons,
        })
    }
}

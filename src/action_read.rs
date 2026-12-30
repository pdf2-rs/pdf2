//! Reading `/A` action dictionaries into [`Action`] (§12.6).

use alloc::string::String;
use alloc::vec::Vec;

use crate::action::{Action, RemoteDestination};
use crate::action_detail::ActionBudget;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::navigate::DestinationKind;
use crate::object::{Dictionary, Object};

/// Most field names or destination entries one action may state.
const MAX_ACTION_ENTRIES: usize = 4096;

impl Document {
    /// Read a `/A` action dictionary as a [`Action`].
    pub(crate) fn action_detail(&self, action: Option<&Object>) -> Result<Action> {
        let mut budget = ActionBudget::new();
        self.action_detail_budget(action, &mut budget)
    }

    pub(crate) fn action_detail_budget(
        &self,
        action: Option<&Object>,
        budget: &mut ActionBudget,
    ) -> Result<Action> {
        let Some(Object::Dictionary(dict)) = action else {
            return Ok(Action::Other("none"));
        };
        let kind = match dict.get(b"S") {
            Some(value) => self
                .resolve_shallow(Some(value))?
                .and_then(|value| value.as_name().map(<[u8]>::to_vec)),
            None => None,
        };
        match kind.as_deref() {
            Some(name) if name == b"URI" => self.uri_action(dict),
            Some(name) if name == b"GoTo" => self.goto_action(dict),
            Some(name) if name == b"GoToR" => self.goto_r_action(dict),
            Some(name) if name == b"Launch" => self.launch_action(dict),
            Some(name) if name == b"Thread" => self.thread_action(dict),
            Some(name) if name == b"Hide" => self.hide_action(dict, budget),
            Some(name) if name == b"Named" => self.named_action(dict),
            Some(_) => Ok(Action::Other("other")),
            None => Ok(Action::Other("none")),
        }
    }

    fn uri_action(&self, dict: &Dictionary) -> Result<Action> {
        match dict.get(b"URI") {
            Some(value) => {
                let resolved = if matches!(value, Object::Reference(_)) {
                    Some(self.resolve(Some(value))?.unwrap_or(Object::Null))
                } else {
                    None
                };
                match resolved.as_ref().unwrap_or(value) {
                    Object::String(string) => Ok(Action::Uri(crate::caps::text(string)?)),
                    _ => Ok(Action::Other("uri")),
                }
            }
            None => Ok(Action::Other("uri")),
        }
    }

    fn goto_action(&self, dict: &Dictionary) -> Result<Action> {
        match dict.get(b"D") {
            Some(dest @ Object::Reference(_)) => {
                let dest = self.resolve(Some(dest))?.unwrap_or(Object::Null);
                Ok(Action::GoTo(self.resolve_destination(&dest)?))
            }
            Some(dest) => Ok(Action::GoTo(self.resolve_destination(dest)?)),
            None => Ok(Action::Other("goto")),
        }
    }

    fn goto_r_action(&self, dict: &Dictionary) -> Result<Action> {
        let Some(file) = self.file_spec_name(dict.get(b"F"))? else {
            return Ok(Action::Other("gotor"));
        };
        let Some(destination) = self.remote_destination(dict.get(b"D"))? else {
            return Ok(Action::Other("gotor"));
        };
        let new_window = match dict.get(b"NewWindow") {
            Some(value) => match self.resolve_shallow(Some(value))? {
                Some(Object::Boolean(value)) => value,
                Some(Object::Null) | None => false,
                Some(_) => return Ok(Action::Other("gotor")),
            },
            None => false,
        };
        Ok(Action::GoToR {
            file,
            destination,
            new_window,
        })
    }

    fn launch_action(&self, dict: &Dictionary) -> Result<Action> {
        match self.file_spec_name(dict.get(b"F"))? {
            Some(file) => Ok(Action::Launch { file }),
            None => Ok(Action::Other("launch")),
        }
    }

    fn thread_action(&self, dict: &Dictionary) -> Result<Action> {
        let Some(thread_value) = dict.get(b"D") else {
            return Ok(Action::Other("thread"));
        };
        let resolved = self.resolve_shallow(Some(thread_value))?;
        let thread = match resolved.as_ref() {
            Some(Object::Dictionary(thread_dict)) => {
                self.thread_identifier(thread_dict.get(b"I"))?
            }
            Some(Object::Integer(identifier)) => Some(alloc::format!("{identifier}")),
            Some(Object::String(string)) => Some(crate::caps::text(string)?),
            Some(Object::Name(name)) => Some(crate::caps::bytes(name)?),
            Some(_) | None => return Ok(Action::Other("thread")),
        };
        let file = self.file_spec_name(dict.get(b"F"))?;
        Ok(Action::Thread { file, thread })
    }

    fn hide_action(&self, dict: &Dictionary, budget: &mut ActionBudget) -> Result<Action> {
        let fields = match dict.get(b"T") {
            Some(value) => match self.hide_fields(value, budget)? {
                Some(fields) => fields,
                None => return Ok(Action::Other("hide")),
            },
            None => Vec::new(),
        };
        let hidden = match dict.get(b"H") {
            Some(value) => match self.resolve_shallow(Some(value))? {
                Some(Object::Boolean(value)) => value,
                Some(Object::Null) | None => true,
                Some(_) => return Ok(Action::Other("hide")),
            },
            None => true,
        };
        Ok(Action::Hide { fields, hidden })
    }

    fn named_action(&self, dict: &Dictionary) -> Result<Action> {
        match dict.get(b"N") {
            Some(value) => match self.resolve_shallow(Some(value))? {
                Some(Object::Name(name)) => Ok(Action::Named(crate::caps::bytes(&name)?)),
                Some(_) | None => Ok(Action::Other("named")),
            },
            None => Ok(Action::Other("named")),
        }
    }

    /// A file specification's display name (§7.11.2): `/UF` when present, else
    /// `/F`, from a string or a file-specification dictionary.
    pub(crate) fn file_spec_name(&self, value: Option<&Object>) -> Result<Option<String>> {
        let Some(value) = value else {
            return Ok(None);
        };
        let Some(resolved) = self.resolve_shallow(Some(value))? else {
            return Ok(None);
        };
        match resolved {
            Object::String(string) => Ok(Some(crate::caps::text(&string)?)),
            Object::Dictionary(dict) => {
                let entry = dict.get(b"UF").or_else(|| dict.get(b"F"));
                let Some(entry) = entry else {
                    return Ok(None);
                };
                match self.resolve_shallow(Some(entry))? {
                    Some(Object::String(string)) => Ok(Some(crate::caps::text(&string)?)),
                    Some(_) | None => Ok(None),
                }
            }
            _ => Ok(None),
        }
    }

    /// Read a `/GoToR` destination: a remote page number, a destination array,
    /// or a named destination.
    pub(crate) fn remote_destination(
        &self,
        value: Option<&Object>,
    ) -> Result<Option<RemoteDestination>> {
        let Some(value) = value else {
            return Ok(None);
        };
        // Follow only an indirect top-level object; a direct destination array
        // is read on demand so trailing entries are never resolved.
        let owned;
        let value = match value {
            Object::Reference(_) => {
                owned = self.resolve(Some(value))?.unwrap_or(Object::Null);
                &owned
            }
            other => other,
        };
        match value {
            Object::Integer(page) => {
                Ok(usize::try_from(*page).ok().map(|page| RemoteDestination {
                    page: Some(page),
                    kind: DestinationKind::Unknown,
                    name: None,
                }))
            }
            Object::Array(items) => {
                // Read only the first two entries in place, following a top-level
                // reference so a nested direct array is classified without
                // resolving every entry it names.
                let first_owned;
                let first: &Object = match items.first() {
                    Some(item @ Object::Reference(_)) => {
                        first_owned = self.resolve_shallow(Some(item))?.unwrap_or(Object::Null);
                        &first_owned
                    }
                    Some(item) => item,
                    None => &Object::Null,
                };
                let (page, name) = match first {
                    Object::Integer(page) => match usize::try_from(*page) {
                        Ok(page) => (Some(page), None),
                        Err(_) => return Ok(None),
                    },
                    Object::Name(name) => (None, Some(crate::caps::bytes(name)?)),
                    Object::String(string) => (None, Some(crate::caps::text(string)?)),
                    _ => (None, None),
                };
                let second_owned;
                let second: Option<&Object> = match items.get(1) {
                    Some(value @ Object::Reference(_)) => {
                        second_owned = self.resolve_shallow(Some(value))?;
                        second_owned.as_ref()
                    }
                    Some(value) => Some(value),
                    None => None,
                };
                let kind = second
                    .and_then(Object::as_name)
                    .map(destination_kind)
                    .unwrap_or(DestinationKind::Unknown);
                Ok(Some(RemoteDestination { page, kind, name }))
            }
            Object::Name(name) => Ok(Some(RemoteDestination {
                page: None,
                kind: DestinationKind::Unknown,
                name: Some(crate::caps::bytes(name)?),
            })),
            Object::String(string) => Ok(Some(RemoteDestination {
                page: None,
                kind: DestinationKind::Unknown,
                name: Some(crate::caps::text(string)?),
            })),
            _ => Ok(None),
        }
    }

    fn hide_fields(
        &self,
        value: &Object,
        budget: &mut ActionBudget,
    ) -> Result<Option<Vec<String>>> {
        // Borrow a direct /T array and check its entry ceiling before resolving
        // anything; resolving the array eagerly would clone every referenced
        // object before the cap ran. An indirect array is measured through the
        // cached object before it is cloned.
        let owned;
        let value = match value {
            Object::Reference(id) => {
                owned = self.with_object(*id, |object| {
                    if let Object::Array(items) = object
                        && items.len() > MAX_ACTION_ENTRIES
                    {
                        return Err(Error::TooMany {
                            what: "a /Hide action's /T entries",
                            limit: MAX_ACTION_ENTRIES,
                        });
                    }
                    Ok(object.clone())
                })?;
                &owned
            }
            other => other,
        };
        match value {
            Object::Null => Ok(Some(Vec::new())),
            Object::String(string) => Ok(Some(alloc::vec![crate::caps::text(string)?])),
            Object::Array(items) => {
                if items.len() > MAX_ACTION_ENTRIES {
                    return Err(Error::TooMany {
                        what: "a /Hide action's /T entries",
                        limit: MAX_ACTION_ENTRIES,
                    });
                }
                let mut fields = Vec::with_capacity(items.len());
                for item in items {
                    let resolved;
                    let item = match item {
                        Object::Reference(_) => {
                            resolved = self.resolve(Some(item))?.unwrap_or(Object::Null);
                            &resolved
                        }
                        other => other,
                    };
                    match item {
                        Object::String(string) => {
                            fields.push(crate::caps::text(string)?);
                            budget.charge(1)?;
                        }
                        _ => return Ok(None),
                    }
                }
                Ok(Some(fields))
            }
            _ => Ok(None),
        }
    }

    fn thread_identifier(&self, value: Option<&Object>) -> Result<Option<String>> {
        let Some(value) = value else {
            return Ok(None);
        };
        match self.resolve_shallow(Some(value))? {
            Some(Object::String(string)) => Ok(Some(crate::caps::text(&string)?)),
            Some(Object::Name(name)) => Ok(Some(crate::caps::bytes(&name)?)),
            Some(_) | None => Ok(None),
        }
    }
}

fn destination_kind(name: &[u8]) -> DestinationKind {
    match name {
        b"Fit" => DestinationKind::Fit,
        b"FitH" | b"FitBH" => DestinationKind::FitHorizontally,
        b"FitV" | b"FitBV" => DestinationKind::FitVertically,
        b"FitR" => DestinationKind::FitRectangle,
        b"XYZ" => DestinationKind::Xyz,
        _ => DestinationKind::Unknown,
    }
}

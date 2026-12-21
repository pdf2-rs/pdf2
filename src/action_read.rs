//! Reading `/A` action dictionaries into [`LinkAction`] (§12.6).

use alloc::string::String;
use alloc::vec::Vec;

use crate::action::{LinkAction, RemoteDestination};
use crate::document::Document;
use crate::error::{Error, Result};
use crate::navigate::DestinationKind;
use crate::object::{Dictionary, Object};

/// Most field names or destination entries one action may state.
const MAX_ACTION_ENTRIES: usize = 4096;

impl Document {
    /// Read a `/A` action dictionary as a [`LinkAction`].
    pub(crate) fn link_action(&self, action: Option<&Object>) -> Result<LinkAction> {
        let Some(Object::Dictionary(dict)) = action else {
            return Ok(LinkAction::Other("none"));
        };
        let kind = match dict.get(b"S") {
            Some(value) => self
                .resolve(Some(value))?
                .and_then(|value| value.as_name().map(<[u8]>::to_vec)),
            None => None,
        };
        match kind.as_deref() {
            Some(name) if name == b"URI" => self.uri_action(dict),
            Some(name) if name == b"GoTo" => self.goto_action(dict),
            Some(name) if name == b"GoToR" => self.goto_r_action(dict),
            Some(name) if name == b"Launch" => self.launch_action(dict),
            Some(name) if name == b"Thread" => self.thread_action(dict),
            Some(name) if name == b"Hide" => self.hide_action(dict),
            Some(name) if name == b"Named" => self.named_action(dict),
            Some(_) => Ok(LinkAction::Other("other")),
            None => Ok(LinkAction::Other("none")),
        }
    }

    fn uri_action(&self, dict: &Dictionary) -> Result<LinkAction> {
        match dict.get(b"URI") {
            Some(value) => {
                let resolved = if matches!(value, Object::Reference(_)) {
                    Some(self.resolve(Some(value))?.unwrap_or(Object::Null))
                } else {
                    None
                };
                match resolved.as_ref().unwrap_or(value) {
                    Object::String(string) => Ok(LinkAction::Uri(crate::caps::text(string)?)),
                    _ => Ok(LinkAction::Other("uri")),
                }
            }
            None => Ok(LinkAction::Other("uri")),
        }
    }

    fn goto_action(&self, dict: &Dictionary) -> Result<LinkAction> {
        match dict.get(b"D") {
            Some(dest @ Object::Reference(_)) => {
                let dest = self.resolve(Some(dest))?.unwrap_or(Object::Null);
                Ok(LinkAction::GoTo(self.resolve_destination(&dest)?))
            }
            Some(dest) => Ok(LinkAction::GoTo(self.resolve_destination(dest)?)),
            None => Ok(LinkAction::Other("goto")),
        }
    }

    fn goto_r_action(&self, dict: &Dictionary) -> Result<LinkAction> {
        let Some(file) = self.file_spec_name(dict.get(b"F"))? else {
            return Ok(LinkAction::Other("gotor"));
        };
        let Some(destination) = self.remote_destination(dict.get(b"D"))? else {
            return Ok(LinkAction::Other("gotor"));
        };
        let new_window = match dict.get(b"NewWindow") {
            Some(value) => match self.resolve(Some(value))? {
                Some(Object::Boolean(value)) => value,
                Some(_) => return Ok(LinkAction::Other("gotor")),
                None => false,
            },
            None => false,
        };
        Ok(LinkAction::GoToR {
            file,
            destination,
            new_window,
        })
    }

    fn launch_action(&self, dict: &Dictionary) -> Result<LinkAction> {
        match self.file_spec_name(dict.get(b"F"))? {
            Some(file) => Ok(LinkAction::Launch { file }),
            None => Ok(LinkAction::Other("launch")),
        }
    }

    fn thread_action(&self, dict: &Dictionary) -> Result<LinkAction> {
        let Some(thread_value) = dict.get(b"D") else {
            return Ok(LinkAction::Other("thread"));
        };
        let resolved = self.resolve(Some(thread_value))?;
        let thread = match resolved.as_ref() {
            Some(Object::Dictionary(thread_dict)) => {
                self.thread_identifier(thread_dict.get(b"I"))?
            }
            Some(Object::String(string)) => Some(crate::caps::text(string)?),
            Some(Object::Name(name)) => Some(crate::caps::bytes(name)?),
            Some(_) | None => return Ok(LinkAction::Other("thread")),
        };
        let file = self.file_spec_name(dict.get(b"F"))?;
        Ok(LinkAction::Thread { file, thread })
    }

    fn hide_action(&self, dict: &Dictionary) -> Result<LinkAction> {
        let fields = match dict.get(b"T") {
            Some(value) => match self.hide_fields(value)? {
                Some(fields) => fields,
                None => return Ok(LinkAction::Other("hide")),
            },
            None => Vec::new(),
        };
        let hidden = match dict.get(b"H") {
            Some(value) => match self.resolve(Some(value))? {
                Some(Object::Boolean(value)) => value,
                Some(_) => return Ok(LinkAction::Other("hide")),
                None => true,
            },
            None => true,
        };
        Ok(LinkAction::Hide { fields, hidden })
    }

    fn named_action(&self, dict: &Dictionary) -> Result<LinkAction> {
        match dict.get(b"N") {
            Some(value) => match self.resolve(Some(value))? {
                Some(Object::Name(name)) => Ok(LinkAction::Named(crate::caps::bytes(&name)?)),
                Some(_) | None => Ok(LinkAction::Other("named")),
            },
            None => Ok(LinkAction::Other("named")),
        }
    }

    /// A file specification's display name (§7.11.2): `/UF` when present, else
    /// `/F`, from a string or a file-specification dictionary.
    fn file_spec_name(&self, value: Option<&Object>) -> Result<Option<String>> {
        let Some(value) = value else {
            return Ok(None);
        };
        let Some(resolved) = self.resolve(Some(value))? else {
            return Ok(None);
        };
        match resolved {
            Object::String(string) => Ok(Some(crate::caps::text(&string)?)),
            Object::Dictionary(dict) => {
                let entry = dict.get(b"UF").or_else(|| dict.get(b"F"));
                let Some(entry) = entry else {
                    return Ok(None);
                };
                match self.resolve(Some(entry))? {
                    Some(Object::String(string)) => Ok(Some(crate::caps::text(&string)?)),
                    Some(_) | None => Ok(None),
                }
            }
            _ => Ok(None),
        }
    }

    /// Read a `/GoToR` destination: a remote page number, a destination array,
    /// or a named destination.
    fn remote_destination(&self, value: Option<&Object>) -> Result<Option<RemoteDestination>> {
        let Some(value) = value else {
            return Ok(None);
        };
        let Some(resolved) = self.resolve(Some(value))? else {
            return Ok(None);
        };
        match resolved {
            Object::Integer(page) => Ok(usize::try_from(page).ok().map(|page| RemoteDestination {
                page: Some(page),
                kind: DestinationKind::Unknown,
                name: None,
            })),
            Object::Array(items) => {
                let (page, name) = match items.first() {
                    Some(Object::Integer(page)) => match usize::try_from(*page) {
                        Ok(page) => (Some(page), None),
                        Err(_) => return Ok(None),
                    },
                    Some(Object::Name(name)) => (None, Some(crate::caps::bytes(name)?)),
                    Some(Object::String(string)) => (None, Some(crate::caps::text(string)?)),
                    Some(_) | None => (None, None),
                };
                let kind = match items.get(1) {
                    Some(value) => self
                        .resolve(Some(value))?
                        .and_then(|value| value.as_name().map(destination_kind))
                        .unwrap_or(DestinationKind::Unknown),
                    None => DestinationKind::Unknown,
                };
                Ok(Some(RemoteDestination { page, kind, name }))
            }
            Object::Name(name) => Ok(Some(RemoteDestination {
                page: None,
                kind: DestinationKind::Unknown,
                name: Some(crate::caps::bytes(&name)?),
            })),
            Object::String(string) => Ok(Some(RemoteDestination {
                page: None,
                kind: DestinationKind::Unknown,
                name: Some(crate::caps::text(&string)?),
            })),
            _ => Ok(None),
        }
    }

    fn hide_fields(&self, value: &Object) -> Result<Option<Vec<String>>> {
        let Some(resolved) = self.resolve(Some(value))? else {
            return Ok(None);
        };
        match resolved {
            Object::String(string) => Ok(Some(alloc::vec![crate::caps::text(&string)?])),
            Object::Array(items) => {
                if items.len() > MAX_ACTION_ENTRIES {
                    return Err(Error::TooMany {
                        what: "a /Hide action's /T entries",
                        limit: MAX_ACTION_ENTRIES,
                    });
                }
                let mut fields = Vec::with_capacity(items.len());
                for item in &items {
                    match self.resolve(Some(item))? {
                        Some(Object::String(string)) => fields.push(crate::caps::text(&string)?),
                        Some(_) | None => return Ok(None),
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
        match self.resolve(Some(value))? {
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

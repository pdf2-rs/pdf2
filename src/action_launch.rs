//! `/Launch` action details (§12.6.4.6, Table 207).
//!
//! A launch action starts an application or opens a file. It is modelled in
//! parallel types so the existing exhaustive [`Action`](crate::Action) and
//! [`ActionDetail`](crate::ActionDetail) enums keep their shapes.

use alloc::string::String;
use alloc::vec::Vec;

use crate::action_detail::MAX_ACTION_ENTRIES;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

/// A `/Launch` action with its `/F` file specification and `/NewWindow` flag
/// (§12.6.4.6, Table 207).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchActionDetail {
    /// `/F`: the file specification name, preferring `/UF` when the `/F`
    /// entry is a file-specification dictionary.
    pub file: String,
    /// `/NewWindow`: whether to open the target document in a new window;
    /// `false` when the entry is absent.
    pub new_window: bool,
}

impl Document {
    /// The `/Launch` actions of the page's link annotations, in `/Annots`
    /// order (§12.4, §12.6.4.6 Table 207).
    ///
    /// Every `/Annots` entry contributes one item: `Some` when the entry is a
    /// `/Link` annotation whose `/A` action has `/S /Launch`, and `None` for
    /// every other annotation or link. A missing or malformed `/F` file
    /// specification, a non-boolean `/NewWindow` and an oversized action
    /// dictionary are refused as malformed.
    pub fn page_annotation_launch_actions(
        &self,
        index: usize,
    ) -> Result<Vec<Option<LaunchActionDetail>>> {
        let page = self.page(index)?;
        let entries = self.annotation_entries(&page)?;
        let mut out = Vec::with_capacity(entries.len());
        for entry in &entries {
            out.push(self.launch_action_of(entry)?);
        }
        Ok(out)
    }

    /// Alias of [`Document::page_annotation_launch_actions`].
    pub fn page_annotation_launch_action_details(
        &self,
        index: usize,
    ) -> Result<Vec<Option<LaunchActionDetail>>> {
        self.page_annotation_launch_actions(index)
    }

    /// The catalog's `/OpenAction` when it is a `/Launch` action
    /// (§12.3.2, §12.6.4.6 Table 207).
    ///
    /// Returns `None` when `/OpenAction` is absent, null, a destination or a
    /// non-`/Launch` action. A `/Launch` action with a missing or malformed
    /// `/F` or a non-boolean `/NewWindow` is refused as malformed.
    pub fn open_action_launch_action(&self) -> Result<Option<LaunchActionDetail>> {
        let root = match self.trailer().get(b"Root") {
            Some(Object::Reference(id)) => *id,
            _ => {
                return Err(Error::Malformed {
                    what: "trailer /Root must be an indirect reference",
                    offset: None,
                });
            }
        };
        let Some(open) = self.with_object(root, |object| {
            let Object::Dictionary(catalog) = object else {
                return Err(Error::Malformed {
                    what: "catalog /Root is not a dictionary",
                    offset: None,
                });
            };
            Ok(catalog.get(b"OpenAction").cloned())
        })?
        else {
            return Ok(None);
        };
        let resolved = self.resolve_shallow(Some(&open))?;
        let Some(Object::Dictionary(action)) = resolved else {
            return Ok(None);
        };
        if !is_launch_action(self, &action)? {
            return Ok(None);
        }
        if action.entries().len() > MAX_ACTION_ENTRIES {
            return Err(Error::TooMany {
                what: "a /Launch action dictionary's entries",
                limit: MAX_ACTION_ENTRIES,
            });
        }
        Ok(Some(launch_action_from_dict(self, &action)?))
    }

    fn launch_action_of(&self, entry: &Object) -> Result<Option<LaunchActionDetail>> {
        let Some(Object::Dictionary(dict)) = self.resolve_shallow(Some(entry))? else {
            return Ok(None);
        };
        let subtype = self.resolve_shallow(dict.get(b"Subtype"))?;
        let Some(Object::Name(name)) = subtype else {
            return Ok(None);
        };
        if name.as_slice() != b"Link" {
            return Ok(None);
        }
        let Some(action_value) = dict.get(b"A") else {
            return Ok(None);
        };
        let Some(Object::Dictionary(action)) = self.resolve_shallow(Some(action_value))? else {
            return Ok(None);
        };
        if !is_launch_action(self, &action)? {
            return Ok(None);
        }
        if action.entries().len() > MAX_ACTION_ENTRIES {
            return Err(Error::TooMany {
                what: "a /Launch action dictionary's entries",
                limit: MAX_ACTION_ENTRIES,
            });
        }
        Ok(Some(launch_action_from_dict(self, &action)?))
    }
}

fn is_launch_action(document: &Document, action: &Dictionary) -> Result<bool> {
    let kind = document.resolve_shallow(action.get(b"S"))?;
    Ok(kind.as_ref().and_then(Object::as_name) == Some(b"Launch".as_slice()))
}

fn launch_action_from_dict(document: &Document, action: &Dictionary) -> Result<LaunchActionDetail> {
    let file = launch_file_name(document, action.get(b"F"))?;
    let new_window = match action.get(b"NewWindow") {
        None => false,
        Some(value) => match document.resolve_shallow(Some(value))? {
            None | Some(Object::Null) => false,
            Some(Object::Boolean(value)) => value,
            Some(_) => {
                return Err(Error::malformed(
                    "a /Launch action /NewWindow must be a boolean",
                ));
            }
        },
    };
    Ok(LaunchActionDetail { file, new_window })
}

fn launch_file_name(document: &Document, value: Option<&Object>) -> Result<String> {
    let Some(value) = value else {
        return Err(Error::malformed(
            "a /Launch action needs an /F file specification",
        ));
    };
    let Some(resolved) = document.resolve_shallow(Some(value))? else {
        return Err(Error::malformed(
            "a /Launch action needs an /F file specification",
        ));
    };
    let string = match resolved {
        Object::String(string) => string,
        Object::Dictionary(dict) => {
            if dict.entries().len() > MAX_ACTION_ENTRIES {
                return Err(Error::TooMany {
                    what: "a /Launch action file specification dictionary's entries",
                    limit: MAX_ACTION_ENTRIES,
                });
            }
            let Some(entry) = dict.get(b"UF").or_else(|| dict.get(b"F")) else {
                return Err(Error::malformed(
                    "a /Launch action /F file specification has no name",
                ));
            };
            match document.resolve_shallow(Some(entry))? {
                Some(Object::String(string)) => string,
                _ => {
                    return Err(Error::malformed(
                        "a /Launch action /F file specification name must be a string",
                    ));
                }
            }
        }
        _ => {
            return Err(Error::malformed(
                "a /Launch action /F must be a string or file specification dictionary",
            ));
        }
    };
    let file = crate::caps::text(&string)?;
    if file.is_empty() {
        return Err(Error::malformed(
            "a /Launch action /F file specification name is empty",
        ));
    }
    Ok(file)
}

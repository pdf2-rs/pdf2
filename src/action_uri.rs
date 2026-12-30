//! `/URI` action details (§12.6.4.8, Table 210).
//!
//! The `/IsMap` flag is exposed through a parallel [`UriActionDetail`] type so
//! the existing exhaustive [`Action`](crate::Action) and
//! [`ActionDetail`](crate::ActionDetail) enums keep their original shapes.

use alloc::string::String;
use alloc::vec::Vec;

use crate::action_detail::MAX_ACTION_ENTRIES;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

/// A `/URI` action with its optional `/IsMap` flag (§12.6.4.8, Table 210).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UriActionDetail {
    /// `/URI`: the uniform resource identifier the action targets.
    pub uri: String,
    /// `/IsMap`: whether click coordinates are appended to the URI; `false`
    /// when the entry is absent (Table 210).
    pub is_map: bool,
}

/// Validate a URI action's `/URI` text: non-empty, bounded by the text cap
/// and free of control characters.
pub(crate) fn validate_uri(uri: &str) -> Result<()> {
    if uri.is_empty() {
        return Err(Error::malformed("a /URI action's /URI must not be empty"));
    }
    if uri.chars().any(char::is_control) {
        return Err(Error::malformed(
            "a /URI action's /URI must not contain control characters",
        ));
    }
    crate::caps::check_text(uri)?;
    Ok(())
}

/// Read and validate a `/URI` action dictionary.
pub(crate) fn uri_action_from_dict<S: ObjectSource + ?Sized>(
    source: &S,
    action: &Dictionary,
) -> Result<UriActionDetail> {
    if action.entries().len() > MAX_ACTION_ENTRIES {
        return Err(Error::TooMany {
            what: "a /URI action dictionary's entries",
            limit: MAX_ACTION_ENTRIES,
        });
    }
    let uri = match action.get(b"URI") {
        Some(value) => match source.resolve_shallow(Some(value))? {
            Some(Object::String(string)) => {
                let uri = crate::caps::text(&string)?;
                validate_uri(&uri)?;
                uri
            }
            _ => {
                return Err(Error::malformed(
                    "a /URI action's /URI must be a text string",
                ));
            }
        },
        None => return Err(Error::malformed("a /URI action needs /URI")),
    };
    let is_map = match action.get(b"IsMap") {
        None => false,
        Some(value) => match source.resolve_shallow(Some(value))? {
            Some(Object::Boolean(value)) => value,
            _ => {
                return Err(Error::malformed("a /URI action's /IsMap must be a boolean"));
            }
        },
    };
    Ok(UriActionDetail { uri, is_map })
}

impl Document {
    /// The `/URI` actions of the page's link annotations, aligned to
    /// `/Annots` order (§12.6.4.8 Table 210).
    ///
    /// Each entry is `Some` when the annotation is a `/Link` whose `/A` action
    /// has `/S /URI`, and `None` for every other annotation or action. The
    /// `/URI` entry must be a non-empty text string free of control characters
    /// and `/IsMap`, when present, must be a boolean (absent is `false`);
    /// missing, malformed or unbounded values are refused.
    pub fn page_annotation_uri_actions(
        &self,
        index: usize,
    ) -> Result<Vec<Option<UriActionDetail>>> {
        let page = self.page(index)?;
        let entries = self.annotation_entries(&page)?;
        let mut out = Vec::with_capacity(entries.len());
        for entry in &entries {
            let resolved = self.resolve_shallow(Some(entry))?;
            let Some(Object::Dictionary(dict)) = resolved else {
                out.push(None);
                continue;
            };
            let subtype = match dict.get(b"Subtype") {
                Some(value) => self
                    .resolve_shallow(Some(value))?
                    .and_then(|value| value.as_name().map(<[u8]>::to_vec)),
                None => None,
            };
            if subtype.as_deref() != Some(b"Link".as_slice()) {
                out.push(None);
                continue;
            }
            let action = match dict.get(b"A") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::Dictionary(action)) => action,
                    _ => {
                        out.push(None);
                        continue;
                    }
                },
                None => {
                    out.push(None);
                    continue;
                }
            };
            let kind = match action.get(b"S") {
                Some(value) => self
                    .resolve_shallow(Some(value))?
                    .and_then(|value| value.as_name().map(<[u8]>::to_vec)),
                None => None,
            };
            if kind.as_deref() != Some(b"URI".as_slice()) {
                out.push(None);
                continue;
            }
            out.push(Some(uri_action_from_dict(self, &action)?));
        }
        Ok(out)
    }
}

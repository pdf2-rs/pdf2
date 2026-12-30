//! Link annotation original URI actions (`/PA`, §12.5.6.5 Table 176).

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

/// Most entries one `/PA` action dictionary may hold.
const MAX_PA_ACTION_ENTRIES: usize = 4096;

fn original_uri(document: &Document, dict: &Dictionary) -> Result<Option<String>> {
    let Some(value) = dict.get(b"PA") else {
        return Ok(None);
    };
    let action = match document.resolve_shallow(Some(value))? {
        None | Some(Object::Null) => return Ok(None),
        Some(Object::Dictionary(action)) => action,
        Some(_) => {
            return Err(Error::malformed(
                "a link annotation /PA must be an action dictionary",
            ));
        }
    };
    if action.entries().len() > MAX_PA_ACTION_ENTRIES {
        return Err(Error::TooMany {
            what: "a link annotation /PA action dictionary's entries",
            limit: MAX_PA_ACTION_ENTRIES,
        });
    }
    match action.get(b"S") {
        Some(value) => match document.resolve_shallow(Some(value))? {
            Some(Object::Name(name)) if name.as_slice() == b"URI" => {}
            _ => {
                return Err(Error::malformed(
                    "a link annotation /PA must be a /URI action",
                ));
            }
        },
        None => {
            return Err(Error::malformed(
                "a link annotation /PA must be a /URI action",
            ));
        }
    }
    match action.get(b"URI") {
        Some(value) => match document.resolve_shallow(Some(value))? {
            Some(Object::String(string)) => {
                let uri = crate::caps::text(&string)?;
                if uri.is_empty() {
                    return Err(Error::malformed(
                        "a link annotation original URI must not be empty",
                    ));
                }
                if uri.chars().any(char::is_control) {
                    return Err(Error::malformed(
                        "a link annotation original URI must not contain control characters",
                    ));
                }
                Ok(Some(uri))
            }
            _ => Err(Error::malformed(
                "a link annotation /PA /URI must be a string",
            )),
        },
        None => Err(Error::malformed("a link annotation /PA has no /URI")),
    }
}

impl Document {
    /// Original URI targets (`/PA`) of the page's link annotations (§12.5.6.5
    /// Table 176), in `/Annots` order.
    ///
    /// Each page annotation contributes one entry: `Some(uri)` when a `/Link`
    /// annotation carries a `/PA` action dictionary whose `/S` is `/URI` and
    /// whose `/URI` is a string, and `None` for other annotations or when
    /// `/PA` is absent or null. A `/PA` that is not such an action dictionary,
    /// an action with another `/S` type or a non-string `/URI` is refused as
    /// malformed; a string past the text cap is refused as [`Error::TooMany`].
    pub fn page_link_original_uris(&self, index: usize) -> Result<Vec<Option<String>>> {
        let entries = self.annotation_dicts(index)?;
        let mut uris = Vec::with_capacity(entries.len());
        for (_, dict) in entries {
            if dict.subtype() != "Link" {
                uris.push(None);
                continue;
            }
            uris.push(original_uri(self, &dict)?);
        }
        Ok(uris)
    }
}

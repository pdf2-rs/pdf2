//! `/Launch` action `/Unix` compatibility entry (§12.6.4.6, Table 207).
//!
//! PDF 2.0 deprecates the platform-specific `/Win`, `/Mac` and `/Unix`
//! entries of a launch action and leaves the type of `/Unix` undefined. This
//! module carries the entry as an opaque value in a parallel type so the
//! existing [`LaunchActionDetail`](crate::LaunchActionDetail) keeps its shape.

use alloc::vec::Vec;

use crate::action_detail::MAX_ACTION_ENTRIES;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

/// A `/Launch` action's deprecated `/Unix` platform entry (§12.6.4.6,
/// Table 207).
///
/// PDF 2.0 leaves the value type undefined, so the entry is carried verbatim:
/// its PDF object type and contents are preserved and no entries are
/// interpreted. Read with [`Document::page_annotation_launch_unix_details`] or
/// [`Document::open_action_launch_unix_detail`].
#[derive(Debug, Clone, PartialEq)]
pub struct LaunchUnixDetail {
    /// The opaque `/Unix` value, preserving its original PDF object type.
    pub value: Object,
}

impl Document {
    /// The `/Unix` entries of the page's `/Launch` link actions, in `/Annots`
    /// order (§12.4, §12.6.4.6 Table 207).
    ///
    /// Every `/Annots` entry contributes one item: `Some` when the entry is a
    /// `/Link` annotation whose `/A` action has `/S /Launch` and a `/Unix`
    /// entry, and `None` for every other annotation, link action or launch
    /// action without `/Unix`. Because PDF 2.0 leaves the `/Unix` type
    /// undefined, any non-null value is returned as an opaque [`Object`]. An
    /// oversized action dictionary, an oversized `/Unix` dictionary or array,
    /// and an unresolvable indirect value are refused as too large or
    /// malformed.
    pub fn page_annotation_launch_unix_details(
        &self,
        index: usize,
    ) -> Result<Vec<Option<LaunchUnixDetail>>> {
        let page = self.page(index)?;
        let entries = self.annotation_entries(&page)?;
        let mut out = Vec::with_capacity(entries.len());
        for entry in &entries {
            out.push(self.launch_unix_of(entry)?);
        }
        Ok(out)
    }

    /// The catalog's `/OpenAction` `/Unix` entry when it is a `/Launch` action
    /// (§12.3.2, §12.6.4.6 Table 207).
    ///
    /// Returns `None` when `/OpenAction` is absent, null, a destination, a
    /// non-`/Launch` action or a launch action without `/Unix`. An oversized
    /// action dictionary, an oversized `/Unix` dictionary or array, and an
    /// unresolvable indirect value are refused as too large or malformed.
    pub fn open_action_launch_unix_detail(&self) -> Result<Option<LaunchUnixDetail>> {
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
        let Some(Object::Dictionary(action)) = self.resolve_shallow(Some(&open))? else {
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
        launch_unix_from_action(self, &action)
    }

    fn launch_unix_of(&self, entry: &Object) -> Result<Option<LaunchUnixDetail>> {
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
        launch_unix_from_action(self, &action)
    }
}

fn is_launch_action(document: &Document, action: &Dictionary) -> Result<bool> {
    let kind = document.resolve_shallow(action.get(b"S"))?;
    Ok(kind.as_ref().and_then(Object::as_name) == Some(b"Launch".as_slice()))
}

fn launch_unix_from_action(
    document: &Document,
    action: &Dictionary,
) -> Result<Option<LaunchUnixDetail>> {
    let Some(value) = action.get(b"Unix") else {
        return Ok(None);
    };
    let value = match document.resolve_shallow(Some(value))? {
        None | Some(Object::Null) => return Ok(None),
        Some(value) => value,
    };
    check_unix_bounds(&value)?;
    Ok(Some(LaunchUnixDetail { value }))
}

/// Cap an opaque `/Unix` dictionary or array at the action entry ceiling.
pub(crate) fn check_unix_bounds(value: &Object) -> Result<()> {
    match value {
        Object::Dictionary(dict) if dict.entries().len() > MAX_ACTION_ENTRIES => {
            Err(Error::TooMany {
                what: "a /Launch action /Unix dictionary's entries",
                limit: MAX_ACTION_ENTRIES,
            })
        }
        Object::Array(items) if items.len() > MAX_ACTION_ENTRIES => Err(Error::TooMany {
            what: "a /Launch action /Unix array's entries",
            limit: MAX_ACTION_ENTRIES,
        }),
        _ => Ok(()),
    }
}

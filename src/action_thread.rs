//! Thread action details, including the optional `/B` bead selector
//! (§12.6.4.7 Table 209).
//!
//! The exhaustive [`Action`](crate::Action) enum keeps its original `/Thread`
//! shape; this parallel model exposes the required `/D` thread destination and
//! optional `/B` bead selector.

use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;

use crate::action_detail::MAX_ACTION_ENTRIES;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page::Rect;

/// The `/D` destination of a `/Thread` action (Table 209).
#[derive(Debug, Clone, PartialEq)]
pub enum ThreadDestination {
    /// An indirect reference to a thread dictionary.
    Reference(ObjectId),
    /// A direct thread dictionary.
    Dictionary(Dictionary),
    /// A zero-based index into the catalog's `/Threads` array.
    Index(usize),
}

/// The `/B` bead selector of a `/Thread` action (Table 209).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThreadBeadSelector {
    /// An indirect reference to a bead dictionary.
    Reference(ObjectId),
    /// A zero-based bead index within the thread.
    Index(usize),
}

/// A `/Thread` action with its required `/D` destination and optional `/B`
/// bead selector (§12.6.4.7 Table 209).
#[derive(Debug, Clone, PartialEq)]
pub struct ThreadActionDetail {
    /// `/F`: the file containing the thread, when named.
    pub file: Option<String>,
    /// `/D`: the thread to follow.
    pub destination: ThreadDestination,
    /// `/B`: the bead in the thread to jump to, when named.
    pub bead: Option<ThreadBeadSelector>,
}

pub(crate) fn page_ids_from_pages(pages: &[crate::page::Page]) -> BTreeSet<u32> {
    let mut numbers = BTreeSet::new();
    for page in pages {
        if let Some(id) = page.id {
            numbers.insert(id.number);
        }
    }
    numbers
}

fn text_string<S: ObjectSource + ?Sized>(source: &S, value: &Object) -> Result<String> {
    match source.resolve_shallow(Some(value))? {
        Some(Object::String(string)) => {
            let text = crate::caps::text(&string)?;
            if text.is_empty() {
                return Err(Error::malformed("a /Thread action file name is empty"));
            }
            Ok(text)
        }
        _ => Err(Error::malformed(
            "a /Thread action /F must be a file specification",
        )),
    }
}

fn file_name<S: ObjectSource + ?Sized>(
    source: &S,
    value: Option<&Object>,
) -> Result<Option<String>> {
    let mut visited = BTreeSet::new();
    resolve_file_name(source, value, &mut visited, 0)
}

fn resolve_file_name<S: ObjectSource + ?Sized>(
    source: &S,
    value: Option<&Object>,
    visited: &mut BTreeSet<ObjectId>,
    depth: usize,
) -> Result<Option<String>> {
    let Some(value) = value else {
        return Ok(None);
    };
    match value {
        Object::Null => Ok(None),
        Object::String(_) => text_string(source, value).map(Some),
        Object::Reference(id) => {
            if !visited.insert(*id) {
                return Err(Error::malformed("a /Thread action /F reference cycle"));
            }
            let depth = depth + 1;
            if depth > MAX_ACTION_ENTRIES {
                return Err(Error::TooMany {
                    what: "a /Thread action /F reference chain",
                    limit: MAX_ACTION_ENTRIES,
                });
            }
            match source.resolve_shallow(Some(value))? {
                None | Some(Object::Null) => Ok(None),
                Some(resolved) => resolve_file_name(source, Some(&resolved), visited, depth),
            }
        }
        Object::Dictionary(dict) => {
            if dict.entries().len() > MAX_ACTION_ENTRIES {
                return Err(Error::TooMany {
                    what: "a /Thread action file specification entries",
                    limit: MAX_ACTION_ENTRIES,
                });
            }
            let entry = dict.get(b"UF").or_else(|| dict.get(b"F")).ok_or_else(|| {
                Error::malformed("a /Thread action file specification needs /UF or /F")
            })?;
            text_string(source, entry).map(Some)
        }
        _ => Err(Error::malformed(
            "a /Thread action /F must be a file specification",
        )),
    }
}

/// Validate a referenced bead dictionary: it must resolve to a dictionary
/// carrying a `/P` page reference and a finite `/R` rectangle (Table 157).
pub(crate) fn validate_bead_reference<S: ObjectSource + ?Sized>(
    source: &S,
    id: ObjectId,
    page_ids: &BTreeSet<u32>,
) -> Result<()> {
    let object = source
        .get_object(id)
        .map_err(|_| Error::malformed("a /Thread action bead reference does not resolve"))?;
    let Object::Dictionary(bead) = object else {
        return Err(Error::malformed(
            "a /Thread action bead reference must resolve to a dictionary",
        ));
    };
    if bead.entries().len() > MAX_ACTION_ENTRIES {
        return Err(Error::TooMany {
            what: "a bead dictionary's entries",
            limit: MAX_ACTION_ENTRIES,
        });
    }
    if let Some(value) = bead.get(b"Type") {
        match source.resolve_shallow(Some(value))? {
            Some(Object::Name(name)) if name.as_slice() == b"Bead" => {}
            _ => return Err(Error::malformed("a bead dictionary /Type must be /Bead")),
        }
    }
    let page = match bead.get(b"P") {
        Some(Object::Reference(page)) => *page,
        Some(_) => {
            return Err(Error::malformed(
                "a bead dictionary /P must be an indirect page reference",
            ));
        }
        None => return Err(Error::malformed("a bead dictionary needs /P")),
    };
    if !page_ids.contains(&page.number) {
        return Err(Error::malformed("a bead dictionary names an unknown page"));
    }
    let rect = match bead.get(b"R") {
        Some(value) => match source.resolve_shallow(Some(value))? {
            Some(Object::Array(items)) => Rect::from_array(&items)?,
            _ => return Err(Error::malformed("a bead dictionary /R must be an array")),
        },
        None => return Err(Error::malformed("a bead dictionary needs /R")),
    };
    for value in [rect.x0, rect.y0, rect.x1, rect.y1] {
        if !value.is_finite() {
            return Err(Error::malformed("a bead dictionary /R must be finite"));
        }
    }
    Ok(())
}

fn validate_thread_dictionary<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
    page_ids: &BTreeSet<u32>,
) -> Result<()> {
    if dict.entries().len() > MAX_ACTION_ENTRIES {
        return Err(Error::TooMany {
            what: "a thread dictionary's entries",
            limit: MAX_ACTION_ENTRIES,
        });
    }
    if let Some(value) = dict.get(b"Type") {
        match source.resolve_shallow(Some(value))? {
            Some(Object::Name(name)) if name.as_slice() == b"Thread" => {}
            _ => {
                return Err(Error::malformed(
                    "a thread dictionary /Type must be /Thread",
                ));
            }
        }
    }
    if let Some(value) = dict.get(b"F") {
        match value {
            Object::Reference(bead) => validate_bead_reference(source, *bead, page_ids)?,
            _ => {
                return Err(Error::malformed(
                    "a thread dictionary /F must be an indirect bead reference",
                ));
            }
        }
    }
    if let Some(value) = dict.get(b"I") {
        match source.resolve_shallow(Some(value))? {
            Some(Object::Dictionary(info)) => {
                if info.entries().len() > MAX_ACTION_ENTRIES {
                    return Err(Error::TooMany {
                        what: "a thread information dictionary's entries",
                        limit: MAX_ACTION_ENTRIES,
                    });
                }
            }
            Some(Object::Null) | None => {}
            _ => return Err(Error::malformed("a thread /I must be a dictionary")),
        }
    }
    Ok(())
}

pub(crate) fn destination_from_value<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
    page_ids: &BTreeSet<u32>,
) -> Result<ThreadDestination> {
    match value {
        Object::Integer(index) => {
            let index = usize::try_from(*index)
                .map_err(|_| Error::malformed("a /Thread action /D index is negative"))?;
            Ok(ThreadDestination::Index(index))
        }
        Object::Reference(id) => {
            validate_thread_reference(source, *id, page_ids)?;
            Ok(ThreadDestination::Reference(*id))
        }
        Object::Dictionary(dict) => {
            validate_thread_dictionary(source, dict, page_ids)?;
            Ok(ThreadDestination::Dictionary(dict.clone()))
        }
        _ => Err(Error::malformed(
            "a /Thread action /D must be a thread dictionary or non-negative index",
        )),
    }
}

fn validate_thread_reference<S: ObjectSource + ?Sized>(
    source: &S,
    id: ObjectId,
    page_ids: &BTreeSet<u32>,
) -> Result<()> {
    let object = source
        .get_object(id)
        .map_err(|_| Error::malformed("a /Thread action /D reference does not resolve"))?;
    let Object::Dictionary(dict) = object else {
        return Err(Error::malformed(
            "a /Thread action /D reference must resolve to a thread dictionary",
        ));
    };
    validate_thread_dictionary(source, &dict, page_ids)
}

pub(crate) fn bead_from_value<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
    page_ids: &BTreeSet<u32>,
) -> Result<ThreadBeadSelector> {
    match value {
        Object::Integer(index) => {
            let index = usize::try_from(*index)
                .map_err(|_| Error::malformed("a /Thread action /B index is negative"))?;
            Ok(ThreadBeadSelector::Index(index))
        }
        Object::Reference(id) => {
            validate_bead_reference(source, *id, page_ids)?;
            Ok(ThreadBeadSelector::Reference(*id))
        }
        _ => Err(Error::malformed(
            "a /Thread action /B must be an indirect bead reference or non-negative index",
        )),
    }
}

pub(crate) fn read_thread_fields<S: ObjectSource + ?Sized>(
    source: &S,
    action: &Dictionary,
    page_ids: &BTreeSet<u32>,
) -> Result<(Option<String>, ThreadDestination)> {
    if action.entries().len() > MAX_ACTION_ENTRIES {
        return Err(Error::TooMany {
            what: "a /Thread action dictionary's entries",
            limit: MAX_ACTION_ENTRIES,
        });
    }
    let file = file_name(source, action.get(b"F"))?;
    let destination_value = action
        .get(b"D")
        .ok_or_else(|| Error::malformed("a /Thread action needs /D"))?;
    let destination = destination_from_value(source, destination_value, page_ids)?;
    Ok((file, destination))
}

/// Read a `/Thread` action dictionary already known to have `/S /Thread`.
pub(crate) fn read_thread_action<S: ObjectSource + ?Sized>(
    source: &S,
    action: &Dictionary,
    page_ids: &BTreeSet<u32>,
) -> Result<ThreadActionDetail> {
    let (file, destination) = read_thread_fields(source, action, page_ids)?;
    let bead = match action.get(b"B") {
        None | Some(Object::Null) => None,
        Some(value) => Some(bead_from_value(source, value, page_ids)?),
    };
    Ok(ThreadActionDetail {
        file,
        destination,
        bead,
    })
}

/// Serialize and validate an authored `/D` destination.
pub(crate) fn destination_object<S: ObjectSource + ?Sized>(
    source: &S,
    destination: &ThreadDestination,
    page_ids: &BTreeSet<u32>,
) -> Result<Object> {
    match destination {
        ThreadDestination::Reference(id) => {
            validate_thread_reference(source, *id, page_ids)?;
            Ok(Object::Reference(*id))
        }
        ThreadDestination::Dictionary(dict) => {
            validate_thread_dictionary(source, dict, page_ids)?;
            Ok(Object::Dictionary(dict.clone()))
        }
        ThreadDestination::Index(index) => {
            let index = i64::try_from(*index)
                .map_err(|_| Error::malformed("a /Thread action /D index is too large"))?;
            destination_from_value(source, &Object::Integer(index), page_ids)?;
            Ok(Object::Integer(index))
        }
    }
}

/// Serialize and validate an authored `/B` bead selector.
pub(crate) fn bead_object<S: ObjectSource + ?Sized>(
    source: &S,
    bead: &ThreadBeadSelector,
    page_ids: &BTreeSet<u32>,
) -> Result<Object> {
    match bead {
        ThreadBeadSelector::Reference(id) => {
            validate_bead_reference(source, *id, page_ids)?;
            Ok(Object::Reference(*id))
        }
        ThreadBeadSelector::Index(index) => {
            let index = i64::try_from(*index)
                .map_err(|_| Error::malformed("a /Thread action /B index is too large"))?;
            bead_from_value(source, &Object::Integer(index), page_ids)?;
            Ok(Object::Integer(index))
        }
    }
}

impl Document {
    /// The `/Thread` action of every annotation on page `index`, aligned to
    /// `/Annots` order (§12.6.4.7 Table 209).
    ///
    /// Each entry is `Some` only for a `/Link` annotation whose `/A` dictionary
    /// has `/S /Thread`; every other annotation or action is `None`. The
    /// action must carry a valid `/D` thread dictionary or non-negative thread
    /// index, and `/F` (when present) a file specification. `/B`, when present,
    /// must be a non-negative bead index or an indirect reference resolving to
    /// a bead dictionary with a finite `/R` and a `/P` reference to a page in this
    /// document.
    pub fn page_annotation_thread_actions(
        &self,
        index: usize,
    ) -> Result<Vec<Option<ThreadActionDetail>>> {
        let page = self.page(index)?;
        let entries = self.annotation_entries(&page)?;
        let page_ids = page_ids_from_pages(&self.pages()?);
        let mut out = Vec::with_capacity(entries.len());
        for entry in &entries {
            let resolved = self.resolve_shallow(Some(entry))?;
            let Some(Object::Dictionary(annot)) = resolved else {
                out.push(None);
                continue;
            };
            let subtype = self.resolve_shallow(annot.get(b"Subtype"))?;
            if subtype.as_ref().and_then(Object::as_name) != Some(b"Link".as_slice()) {
                out.push(None);
                continue;
            }
            let action = match annot.get(b"A") {
                Some(value) => self.resolve_shallow(Some(value))?,
                None => None,
            };
            let Some(Object::Dictionary(action)) = action else {
                out.push(None);
                continue;
            };
            let kind = self.resolve_shallow(action.get(b"S"))?;
            if kind.as_ref().and_then(Object::as_name) != Some(b"Thread".as_slice()) {
                out.push(None);
                continue;
            }
            out.push(Some(read_thread_action(self, &action, &page_ids)?));
        }
        Ok(out)
    }
}

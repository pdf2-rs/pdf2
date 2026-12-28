//! Borrowed resource-dictionary lookups for the content walker.
//!
//! Resource sub-dictionaries (`/ColorSpace`, `/ExtGState`, `/Pattern`,
//! `/Shading`, `/Font`) may be direct or indirect and their entries may be
//! direct values or references. These helpers borrow direct values and resolve
//! only what has to be owned, so a per-operator lookup never clones a whole
//! sub-dictionary.

use super::*;

/// A named resource entry: borrowed when its sub-dictionary is direct, owned
/// (only the entry cloned) when the sub-dictionary is an indirect object.
pub(super) enum Entry<'a> {
    Borrowed(&'a Object),
    Owned(Object),
}

impl Entry<'_> {
    pub(super) fn as_ref(&self) -> &Object {
        match self {
            Self::Borrowed(object) => object,
            Self::Owned(object) => object,
        }
    }
}

/// Look up `name` in the `category` resource sub-dictionary. A direct
/// sub-dictionary is borrowed and only the named entry is cloned; an indirect
/// one is opened through `with_object` so its whole dictionary is not cloned.
/// Resolution errors propagate.
pub(super) fn entry<'a>(
    document: &Document,
    resources: &'a Dictionary,
    category: &[u8],
    name: &[u8],
) -> crate::Result<Option<Entry<'a>>> {
    match resources.get(category) {
        Some(Object::Dictionary(entries)) => Ok(entries.get(name).map(Entry::Borrowed)),
        Some(Object::Reference(id)) => document.with_object(*id, |object| match object {
            Object::Dictionary(entries) => Ok(entries.get(name).cloned().map(Entry::Owned)),
            _ => Ok(None),
        }),
        _ => Ok(None),
    }
}

/// Resolve `object` when it is an indirect reference, borrowing a direct value
/// rather than cloning it. Resolution errors propagate.
pub(super) fn value<'a>(
    document: &Document,
    object: &'a Object,
    resolved: &'a mut Option<Object>,
) -> crate::Result<&'a Object> {
    match object {
        Object::Reference(id) => {
            *resolved = Some(document.get_object(*id)?);
            Ok(resolved.as_ref().expect("object was just resolved"))
        }
        other => Ok(other),
    }
}

/// Borrow the dictionary `entry` names. A direct dictionary is handed back
/// as-is; an indirect reference is resolved into `resolved` so the caller can
/// keep reading it without another clone. Resolution errors propagate.
pub(super) fn dictionary<'a>(
    document: &Document,
    entry: &'a Object,
    resolved: &'a mut Option<Object>,
) -> crate::Result<Option<&'a Dictionary>> {
    match entry {
        Object::Dictionary(dict) => Ok(Some(dict)),
        Object::Reference(id) => {
            *resolved = Some(document.get_object(*id)?);
            Ok(match resolved.as_ref() {
                Some(Object::Dictionary(dict)) => Some(dict),
                _ => None,
            })
        }
        _ => Ok(None),
    }
}

/// Borrow an array field: a direct array is read in place and an indirect one
/// is resolved into `resolved`.
pub(super) fn array<'a>(
    document: &Document,
    object: Option<&'a Object>,
    resolved: &'a mut Option<Object>,
) -> Option<&'a [Object]> {
    match object? {
        Object::Array(items) => Some(items),
        value => {
            *resolved = Some(resolve(document, Some(value)).ok()?);
            match resolved.as_ref()? {
                Object::Array(items) => Some(items),
                _ => None,
            }
        }
    }
}

/// Borrow a name field: a direct name is read in place and an indirect one is
/// resolved into `resolved`. Resolution errors propagate.
pub(super) fn name<'a>(
    document: &Document,
    object: Option<&'a Object>,
    resolved: &'a mut Option<Object>,
) -> crate::Result<Option<&'a [u8]>> {
    match object {
        None => Ok(None),
        Some(Object::Name(name)) => Ok(Some(name)),
        Some(Object::Reference(id)) => {
            *resolved = Some(document.get_object(*id)?);
            Ok(resolved.as_ref().and_then(Object::as_name))
        }
        Some(_) => Ok(None),
    }
}

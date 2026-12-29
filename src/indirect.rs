//! Bounded indirect-reference resolution for readers that must follow chains.

use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};

/// Deepest indirect reference chain followed while resolving catalog entries.
const MAX_INDIRECT_DEPTH: usize = 16;

/// Follow indirect references to their final value, remembering the last
/// reference followed and refusing cycles and deep chains instead of looping.
/// A chain that ends at null resolves to `Object::Null`; an absent object is
/// an error.
pub(crate) fn resolve_chain_with_id(
    document: &Document,
    value: &Object,
) -> Result<(Option<ObjectId>, Object)> {
    let mut current = value.clone();
    let mut id = None;
    let mut seen: Vec<ObjectId> = Vec::new();
    loop {
        let Object::Reference(next) = current else {
            return Ok((id, current));
        };
        if seen.contains(&next) {
            return Err(Error::malformed("a cyclic indirect reference"));
        }
        if seen.len() >= MAX_INDIRECT_DEPTH {
            return Err(Error::malformed(
                "an indirect reference chain deeper than 16",
            ));
        }
        seen.push(next);
        id = Some(next);
        current = document.get_object(next)?;
    }
}

/// Follow indirect references to their final value, refusing cycles and deep
/// chains instead of looping. A chain that ends at null or an absent object
/// resolves to `None`.
pub(crate) fn resolve_chain(document: &Document, value: &Object) -> Result<Option<Object>> {
    Ok(match resolve_chain_with_id(document, value)?.1 {
        Object::Null => None,
        other => Some(other),
    })
}

/// Whether a catalog entry exists and resolves to a stream.
pub(crate) fn catalog_has_stream(document: &Document, key: &[u8]) -> Result<bool> {
    let catalog = document.catalog_dict()?;
    let Some(value) = catalog.get(key) else {
        return Ok(false);
    };
    Ok(matches!(
        resolve_chain(document, value)?,
        Some(Object::Stream(_))
    ))
}

//! Bounded indirect-reference resolution for readers that must follow chains.

use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};

/// Deepest indirect reference chain followed while resolving catalog entries.
const MAX_INDIRECT_DEPTH: usize = 16;

/// Follow indirect references to their final value, refusing cycles and deep
/// chains instead of looping. A chain that ends at null or an absent object
/// resolves to `None`.
pub(crate) fn resolve_chain(document: &Document, value: &Object) -> Result<Option<Object>> {
    let mut current = value.clone();
    let mut seen: Vec<ObjectId> = Vec::new();
    loop {
        match current {
            Object::Reference(id) => {
                if seen.contains(&id) {
                    return Err(Error::malformed("a cyclic indirect reference"));
                }
                if seen.len() >= MAX_INDIRECT_DEPTH {
                    return Err(Error::malformed(
                        "an indirect reference chain deeper than 16",
                    ));
                }
                seen.push(id);
                current = document.get_object(id)?;
            }
            Object::Null => return Ok(None),
            other => return Ok(Some(other)),
        }
    }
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

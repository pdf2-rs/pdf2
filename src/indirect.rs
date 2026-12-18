//! Bounded indirect-reference resolution for readers that must follow chains.

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::Object;

/// Whether a catalog entry exists and resolves to a stream.
pub(crate) fn catalog_has_stream(document: &Document, key: &[u8]) -> Result<bool> {
    let catalog = document.catalog_dict()?;
    let Some(value) = catalog.get(key).cloned() else {
        return Ok(false);
    };
    Ok(matches!(
        document.resolve(Some(&value))?,
        Some(Object::Stream(_))
    ))
}

/// Follow an indirect reference chain until a non-reference object is reached.
///
/// `Document::resolve` resolves one reference level; several reader paths
/// want a value that may be stored behind a short chain, and must refuse a
/// cycle instead of looping.
pub(crate) fn resolve_chain(document: &Document, value: &Object) -> Result<Object> {
    let mut current = value.clone();
    for _ in 0..32 {
        let Object::Reference(id) = current else {
            return Ok(current);
        };
        current = document.get_object(id)?;
    }
    Err(Error::malformed("an indirect reference chain is too deep"))
}

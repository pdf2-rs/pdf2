//! Bounded indirect-reference resolution for readers that must follow chains.

use crate::document::Document;
use crate::error::Result;
use crate::object::Object;

/// Whether a catalog entry exists and resolves to a stream.
pub(crate) fn catalog_has_stream(document: &Document, key: &[u8]) -> Result<bool> {
    let catalog = document.catalog_dict()?;
    let Some(value) = catalog.get(key).cloned() else {
        return Ok(false);
    };
    Ok(matches!(
        document.resolve_shallow(Some(&value))?,
        Some(Object::Stream(_))
    ))
}

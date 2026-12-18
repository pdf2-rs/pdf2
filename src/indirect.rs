//! Bounded indirect-reference resolution for readers that must follow chains.

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::Object;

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

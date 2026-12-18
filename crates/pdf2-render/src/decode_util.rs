//! Resolve image `/Decode` arrays that may be indirect references.

use pdf2::{Dictionary, Document, Object};

use crate::Result;

/// A dictionary's `/Decode` value, resolving one indirect reference.
pub(crate) fn resolved_decode(document: &Document, dict: &Dictionary) -> Result<Object> {
    match dict.get(b"Decode") {
        Some(value) => crate::image::resolve(document, Some(value)),
        None => Ok(Object::Null),
    }
}

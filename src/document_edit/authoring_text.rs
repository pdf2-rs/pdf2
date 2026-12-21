//! Bounded PDF name and text string builders shared by metadata authoring.

use alloc::vec::Vec;

use crate::caps;
use crate::error::{Error, Result};
use crate::object::{Object, PdfString};

/// Validate a non-empty, bounded PDF name and return its decoded bytes.
///
/// `empty` is the malformed-input description used for an empty name or one
/// containing NUL, which a name cannot carry.
pub(super) fn name_bytes(value: &str, empty: &'static str) -> Result<Vec<u8>> {
    if value.is_empty() || value.as_bytes().contains(&0) {
        return Err(Error::malformed(empty));
    }
    if value.len() > caps::MAX_TEXT_BYTES {
        return Err(Error::TooMany {
            what: "a name-key string",
            limit: caps::MAX_TEXT_BYTES,
        });
    }
    Ok(value.as_bytes().to_vec())
}

/// Build a non-empty, bounded PDF name object.
pub(super) fn name_object(value: &str, empty: &'static str) -> Result<Object> {
    Ok(Object::Name(name_bytes(value, empty)?))
}

/// Build a bounded PDF text string object.
pub(super) fn text_object(value: &str) -> Result<Object> {
    caps::check_text(value)?;
    let mut string = PdfString::literal(Vec::new());
    string.set_text_value(value);
    Ok(Object::String(string))
}

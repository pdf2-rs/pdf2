//! Parse `/PieceInfo` data and resolve indirect objects for clearing one entry.

use pdf2::{MutableDocument, Object, PdfDate};
use wasm_bindgen::prelude::*;

use super::values::{js_to_pdf, optional_text, present_field};
use crate::editing::failure;
use crate::error::failure_with_message;

/// Decode `setPagePiece`'s `data` argument into `lastModified` and `/Private`.
///
/// An object with any of `lastModified`, `private` or `privateType` is treated
/// as the piece descriptor: `lastModified` is a PDF date string, and `private`
/// is converted to a PDF object. Any other value is stored directly as
/// `/Private`, with no `/LastModified`.
pub(crate) fn data_arg(value: &JsValue) -> Result<(Option<PdfDate>, Option<Object>), JsError> {
    if value.is_undefined() || value.is_null() {
        return Ok((None, None));
    }
    let descriptor = value.is_object()
        && !value.is_array()
        && (present_field(value, "lastModified")?.is_some()
            || present_field(value, "private")?.is_some()
            || present_field(value, "privateType")?.is_some());
    if !descriptor {
        return Ok((None, js_to_pdf(value, 0, "piece data")?));
    }
    let path = "piece data";
    let last_modified = match optional_text(value, "lastModified", path)? {
        Some(text) => Some(PdfDate::parse(&text).map_err(|error| {
            let message = format!("{path}: invalid `lastModified`: {error}");
            failure_with_message(error, message)
        })?),
        None => None,
    };
    let private = match present_field(value, "private")? {
        Some(private) => js_to_pdf(&private, 0, "piece data `private`")?,
        None => None,
    };
    Ok((last_modified, private))
}

/// Follow indirect references until a direct object is reached.
pub(super) fn resolve(edit: &MutableDocument, value: &Object) -> Result<Object, JsError> {
    let mut current = value.clone();
    for _ in 0..32 {
        match current {
            Object::Reference(id) => current = edit.get_object(id).map_err(failure)?,
            other => return Ok(other),
        }
    }
    Err(JsError::new("a reference chain is too deep"))
}

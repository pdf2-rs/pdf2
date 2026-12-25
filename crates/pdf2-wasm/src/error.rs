//! Structured JavaScript errors for failures from the core `pdf2` crate.

use wasm_bindgen::prelude::*;

fn set(target: &JsValue, key: &str, value: JsValue) {
    let _ = js_sys::Reflect::set(target, &JsValue::from_str(key), &value);
}

/// Convert a core error without changing its human-readable message.
///
/// The returned value is still a JavaScript `Error`, so existing callers that
/// only read `message` are unaffected. Stable machine-readable fields are
/// added beside it; fields that do not apply to a variant are omitted.
pub(crate) fn failure(error: pdf2::Error) -> JsError {
    let message = error.to_string();
    failure_with_message(error, message)
}

/// Convert a core error while retaining context added by a wasm binding.
pub(crate) fn failure_with_message(error: pdf2::Error, message: String) -> JsError {
    let (code, what, offset, limit) = match &error {
        pdf2::Error::UnexpectedEof { what } => ("unexpected-eof", Some(*what), None, None),
        pdf2::Error::UnexpectedByte { offset, what, .. } => {
            ("unexpected-byte", Some(*what), Some(*offset), None)
        }
        pdf2::Error::InvalidNumber { .. } => ("invalid-number", None, None, None),
        pdf2::Error::Malformed { what, offset } => ("malformed", Some(*what), *offset, None),
        pdf2::Error::Io { .. } => ("io", None, None, None),
        pdf2::Error::Unsupported { what } => ("unsupported", Some(*what), None, None),
        pdf2::Error::Limit { what, limit } => ("limit", Some(*what), None, Some(*limit)),
        pdf2::Error::TooMany { what, limit } => ("too-many", Some(*what), None, Some(*limit)),
        pdf2::Error::Form { .. } => ("form", None, None, None),
        _ => ("malformed", None, None, None),
    };

    let js_error = JsError::new(&message);
    // `JsError` is a reference-counted handle. Converting a clone exposes the
    // same JavaScript Error object, so these fields are visible when the
    // original handle is returned through wasm-bindgen.
    let value = JsValue::from(js_error.clone());
    set(&value, "code", JsValue::from_str(code));
    if let Some(what) = what {
        set(&value, "what", JsValue::from_str(what));
    }
    if let Some(offset) = offset {
        set(&value, "offset", JsValue::from_f64(offset as f64));
    }
    if let Some(limit) = limit {
        set(&value, "limit", JsValue::from_f64(limit as f64));
    }
    js_error
}

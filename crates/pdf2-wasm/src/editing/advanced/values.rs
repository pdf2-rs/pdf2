//! Small JavaScript value readers shared by the advanced authoring bindings.

use pdf2::{Object, PdfString};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

/// Most entries accepted from one JavaScript array, matching the library's
/// authoring ceilings for `/Requirements`, choice values and geospatial
/// arrays.
pub(crate) const MAX_ARRAY_ENTRIES: usize = 4096;

/// Most keys accepted from one JavaScript object, matching the library's
/// dictionary ceilings.
const MAX_OBJECT_ENTRIES: usize = 4096;

/// Most values accepted in one converted object tree, matching the library's
/// outline and name-tree node ceilings.
const MAX_VALUE_NODES: usize = 65_536;

/// Deepest JavaScript value tree converted to PDF objects.
const MAX_VALUE_DEPTH: usize = 64;

/// Read a JavaScript array's length, refusing an oversized or sparse array
/// before anything is allocated for its entries.
pub(crate) fn array_len(array: &js_sys::Array, path: &str, limit: usize) -> Result<usize, JsError> {
    let length = array.length() as usize;
    if length > limit {
        return Err(JsError::new(&format!(
            "{path}: too many entries ({length}, limit {limit})"
        )));
    }
    Ok(length)
}

/// Read a property without rejecting a missing one.
pub(super) fn field(value: &JsValue, key: &str) -> Result<JsValue, JsError> {
    js_sys::Reflect::get(value, &JsValue::from_str(key))
        .map_err(|_| JsError::new(&format!("reading `{key}`")))
}

/// Read an own property that is present and not `undefined`.
pub(super) fn present_field(value: &JsValue, key: &str) -> Result<Option<JsValue>, JsError> {
    let field = field(value, key)?;
    if field.is_undefined() {
        Ok(None)
    } else {
        Ok(Some(field))
    }
}

/// Whether `value` is a non-null, non-array object.
pub(super) fn require_object(value: &JsValue, path: &str) -> Result<(), JsError> {
    if !value.is_object() || value.is_array() {
        return Err(JsError::new(&format!("{path} must be an object")));
    }
    Ok(())
}

/// A required string field.
pub(super) fn required_text(value: &JsValue, key: &str, path: &str) -> Result<String, JsError> {
    let field = field(value, key)?;
    if field.is_undefined() {
        return Err(JsError::new(&format!("{path}: missing `{key}`")));
    }
    field
        .as_string()
        .ok_or_else(|| JsError::new(&format!("{path}: `{key}` must be a string")))
}

/// An optional string field; absent, `undefined` and `null` read as `None`.
pub(super) fn optional_text(
    value: &JsValue,
    key: &str,
    path: &str,
) -> Result<Option<String>, JsError> {
    let field = field(value, key)?;
    if field.is_undefined() || field.is_null() {
        return Ok(None);
    }
    field
        .as_string()
        .map(Some)
        .ok_or_else(|| JsError::new(&format!("{path}: `{key}` must be a string or null")))
}

/// An optional boolean field, defaulting to `false`.
pub(super) fn optional_bool(value: &JsValue, key: &str, path: &str) -> Result<bool, JsError> {
    let field = field(value, key)?;
    if field.is_undefined() {
        return Ok(false);
    }
    field
        .as_bool()
        .ok_or_else(|| JsError::new(&format!("{path}: `{key}` must be true or false")))
}

/// Read an optional array of finite numbers; absent and `null` are empty.
pub(super) fn numbers_field(value: &JsValue, key: &str, path: &str) -> Result<Vec<f64>, JsError> {
    let field = field(value, key)?;
    if field.is_undefined() || field.is_null() {
        return Ok(Vec::new());
    }
    numbers_array(&field, &format!("{path}: `{key}`"))
}

/// Read an array of finite numbers.
pub(super) fn numbers_array(value: &JsValue, path: &str) -> Result<Vec<f64>, JsError> {
    let array: js_sys::Array = value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new(&format!("{path} must be an array of numbers")))?;
    let length = array_len(&array, path, MAX_ARRAY_ENTRIES)?;
    let mut out = Vec::with_capacity(length);
    for index in 0..length {
        let number = array
            .get(index as u32)
            .as_f64()
            .filter(|value| value.is_finite())
            .ok_or_else(|| JsError::new(&format!("{path}[{index}] must be a finite number")))?;
        out.push(number);
    }
    Ok(out)
}

/// Read an optional array of strings; absent and `null` are empty.
pub(super) fn strings_field(
    value: &JsValue,
    key: &str,
    path: &str,
) -> Result<Vec<String>, JsError> {
    let field = field(value, key)?;
    if field.is_undefined() || field.is_null() {
        return Ok(Vec::new());
    }
    let path = format!("{path}: `{key}`");
    let array: js_sys::Array = field
        .dyn_into()
        .map_err(|_| JsError::new(&format!("{path} must be an array of strings")))?;
    let length = array_len(&array, &path, MAX_ARRAY_ENTRIES)?;
    let mut out = Vec::with_capacity(length);
    for index in 0..length {
        let text = array
            .get(index as u32)
            .as_string()
            .ok_or_else(|| JsError::new(&format!("{path}[{index}] must be a string")))?;
        out.push(text);
    }
    Ok(out)
}

/// Convert a JSON-compatible JavaScript value (or `Uint8Array`) to a PDF object.
///
/// `undefined` becomes `None`; arrays become PDF arrays, objects PDF
/// dictionaries, strings text strings, and byte arrays streams. Numbers must
/// be finite; integral values become PDF integers, other reals.
pub(super) fn js_to_pdf(
    value: &JsValue,
    depth: usize,
    path: &str,
) -> Result<Option<Object>, JsError> {
    let mut nodes = 0usize;
    js_to_pdf_bounded(value, depth, path, &mut nodes)
}

fn js_to_pdf_bounded(
    value: &JsValue,
    depth: usize,
    path: &str,
    nodes: &mut usize,
) -> Result<Option<Object>, JsError> {
    if depth > MAX_VALUE_DEPTH {
        return Err(JsError::new(&format!(
            "{path} is nested deeper than {MAX_VALUE_DEPTH} levels"
        )));
    }
    *nodes += 1;
    if *nodes > MAX_VALUE_NODES {
        return Err(JsError::new(&format!(
            "{path}: value tree exceeds {MAX_VALUE_NODES} entries"
        )));
    }
    if value.is_undefined() {
        return Ok(None);
    }
    if value.is_null() {
        return Ok(Some(Object::Null));
    }
    if let Some(flag) = value.as_bool() {
        return Ok(Some(Object::Boolean(flag)));
    }
    if let Some(number) = value.as_f64() {
        if !number.is_finite() {
            return Err(JsError::new(&format!("{path} must be a finite number")));
        }
        let object =
            if number.fract() == 0.0 && number >= i64::MIN as f64 && number < i64::MAX as f64 {
                Object::Integer(number as i64)
            } else {
                Object::Real(number)
            };
        return Ok(Some(object));
    }
    if let Some(text) = value.as_string() {
        let mut string = PdfString::literal(Vec::new());
        string.set_text_value(&text);
        return Ok(Some(Object::String(string)));
    }
    if let Ok(bytes) = value.clone().dyn_into::<js_sys::Uint8Array>() {
        return Ok(Some(Object::Stream(pdf2::Stream::new(
            pdf2::Dictionary::new(),
            bytes.to_vec(),
        ))));
    }
    if value.is_array() {
        let array: js_sys::Array = value
            .clone()
            .dyn_into()
            .map_err(|_| JsError::new(&format!("{path} must be an array")))?;
        let length = array_len(&array, path, MAX_ARRAY_ENTRIES)?;
        let mut items = Vec::with_capacity(length);
        for index in 0..length {
            let item = js_to_pdf_bounded(
                &array.get(index as u32),
                depth + 1,
                &format!("{path}[{index}]"),
                nodes,
            )?;
            items.push(item.unwrap_or(Object::Null));
        }
        return Ok(Some(Object::Array(items)));
    }
    if value.is_object() {
        let object: js_sys::Object = value
            .clone()
            .dyn_into()
            .map_err(|_| JsError::new(&format!("{path} must be an object")))?;
        let keys = js_sys::Object::keys(&object);
        let length = array_len(&keys, path, MAX_OBJECT_ENTRIES)?;
        let mut dict = pdf2::Dictionary::new();
        for index in 0..length {
            let key = keys
                .get(index as u32)
                .as_string()
                .ok_or_else(|| JsError::new(&format!("{path}: keys must be strings")))?;
            if key.as_bytes().contains(&0) {
                return Err(JsError::new(&format!(
                    "{path}: a dictionary key cannot contain NUL"
                )));
            }
            let item = field(value, &key)?;
            if let Some(converted) =
                js_to_pdf_bounded(&item, depth + 1, &format!("{path}.{key}"), nodes)?
            {
                dict.insert(key.into_bytes(), converted);
            }
        }
        return Ok(Some(Object::Dictionary(dict)));
    }
    Err(JsError::new(&format!(
        "{path} must be a JSON-compatible value or Uint8Array"
    )))
}

//! JS typed-array copies through bulk `copy_from` (memcpy).

use js_sys::Uint8ClampedArray;
use wasm_bindgen::prelude::JsError;

/// Copy bytes into a new JS `Uint8Array` through `set()` (a memcpy).
///
/// `Uint8Array::from(&[u8])` constructs from a wasm memory view, which copies
/// element by element and is an order of magnitude slower for large buffers.
pub(crate) fn u8_array(bytes: &[u8]) -> Result<js_sys::Uint8Array, JsError> {
    let length = u32::try_from(bytes.len()).map_err(|_| JsError::new("array too large"))?;
    let out = js_sys::Uint8Array::new_with_length(length);
    out.copy_from(bytes);
    Ok(out)
}

/// [`u8_array`] for clamped RGBA pixel buffers.
pub(crate) fn u8_clamped_array(bytes: &[u8]) -> Result<Uint8ClampedArray, JsError> {
    let length = u32::try_from(bytes.len()).map_err(|_| JsError::new("array too large"))?;
    let out = Uint8ClampedArray::new_with_length(length);
    out.copy_from(bytes);
    Ok(out)
}

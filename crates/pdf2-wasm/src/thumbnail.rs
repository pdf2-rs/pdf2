//! Page `/Thumb` thumbnail readers and editing bindings.

use pdf2::MAX_THUMBNAIL_DIMENSION;
use wasm_bindgen::prelude::*;

use crate::editing::failure;
use crate::{PdfDocument, set_optional};

/// Validate a JavaScript number as a thumbnail sample dimension.
pub(crate) fn dimension(value: f64, name: &str) -> Result<u32, JsError> {
    if !value.is_finite()
        || value.fract() != 0.0
        || value < 1.0
        || value > f64::from(MAX_THUMBNAIL_DIMENSION)
    {
        return Err(JsError::new(&format!(
            "thumbnail {name} must be an integer between 1 and {MAX_THUMBNAIL_DIMENSION}"
        )));
    }
    Ok(value as u32)
}

fn thumbnail_value(thumbnail: &pdf2::PageThumbnail) -> JsValue {
    let object = js_sys::Object::new();
    let width = JsValue::from_f64(f64::from(thumbnail.width));
    let height = JsValue::from_f64(f64::from(thumbnail.height));
    let bits = thumbnail
        .bits_per_component
        .map_or(JsValue::NULL, |value| JsValue::from_f64(f64::from(value)));
    let bytes = JsValue::from_f64(thumbnail.data.len() as f64);
    for (key, value) in [
        ("width", width),
        ("height", height),
        ("bitsPerComponent", bits),
        ("bytes", bytes),
    ] {
        let _ = js_sys::Reflect::set(&object, &JsValue::from_str(key), &value);
    }
    set_optional(&object, "colorSpace", thumbnail.color_space.as_deref());
    let filters = js_sys::Array::new();
    for filter in &thumbnail.filters {
        filters.push(&JsValue::from_str(filter));
    }
    let _ = js_sys::Reflect::set(&object, &JsValue::from_str("filters"), &filters);
    object.into()
}

#[wasm_bindgen]
impl PdfDocument {
    /// Page `index`'s `/Thumb` thumbnail metadata as `{width, height,
    /// bitsPerComponent, colorSpace, filters, bytes}`, or `null` when absent.
    ///
    /// `bitsPerComponent` and `colorSpace` are numbers/strings or `null`.
    /// Malformed or non-image thumbnail streams throw a structured error.
    #[wasm_bindgen(js_name = pageThumbnail)]
    pub fn page_thumbnail(&self, index: usize) -> Result<JsValue, JsError> {
        match self.document.page_thumbnail(index).map_err(failure)? {
            Some(thumbnail) => Ok(thumbnail_value(&thumbnail)),
            None => Ok(JsValue::NULL),
        }
    }

    /// Page `index`'s `/Thumb` payload as a `Uint8Array`, or `null`.
    ///
    /// Non-image filters are decoded and the terminal image codec (`DCTDecode`,
    /// `JPXDecode`, `JBIG2Decode` or `CCITTFaxDecode`) is left in place.
    #[wasm_bindgen(js_name = pageThumbnailData)]
    pub fn page_thumbnail_data(&self, index: usize) -> Result<JsValue, JsError> {
        match self.document.page_thumbnail(index).map_err(failure)? {
            Some(thumbnail) => Ok(crate::u8_array(&thumbnail.data)?.into()),
            None => Ok(JsValue::NULL),
        }
    }

    /// Attach or replace page `index`'s `/Thumb` from raw RGB8 samples and
    /// return the incrementally updated PDF bytes.
    ///
    /// `width` and `height` are positive integers up to 65535 and `rgb` must
    /// hold exactly `width × height × 3` bytes. The image is stored
    /// Flate-compressed as `/DeviceRGB` with 8 bits per component. Invalid
    /// dimensions or a mismatched length throw and leave the receiver
    /// untouched.
    #[wasm_bindgen(js_name = setPageThumbnail)]
    pub fn set_page_thumbnail(
        &self,
        index: usize,
        width: f64,
        height: f64,
        rgb: &[u8],
    ) -> Result<js_sys::Uint8Array, JsError> {
        let width = dimension(width, "width")?;
        let height = dimension(height, "height")?;
        let mut edit = self.editable()?;
        edit.set_page_thumbnail(index, width, height, rgb)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove page `index`'s `/Thumb` entry and return the updated bytes.
    #[wasm_bindgen(js_name = clearPageThumbnail)]
    pub fn clear_page_thumbnail(&self, index: usize) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_page_thumbnail(index).map_err(failure)?;
        Self::saved(&edit)
    }
}

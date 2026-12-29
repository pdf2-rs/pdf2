//! Structured page image and font inventory bindings.

use wasm_bindgen::prelude::*;

use crate::error::failure;
use crate::{PdfDocument, set_optional};

fn object_value(id: Option<pdf2::ObjectId>) -> JsValue {
    id.map_or(JsValue::NULL, |id| {
        JsValue::from_str(&format!("{} {}", id.number, id.generation))
    })
}

fn optional_int(value: Option<i64>) -> JsValue {
    value.map_or(JsValue::NULL, |value| JsValue::from_f64(value as f64))
}

fn optional_count(value: Option<u64>) -> JsValue {
    value.map_or(JsValue::NULL, |value| JsValue::from_f64(value as f64))
}

fn image_value(image: &pdf2::PageImage) -> JsValue {
    let object = js_sys::Object::new();
    set_optional(&object, "name", image.name.as_deref());
    let _ = js_sys::Reflect::set(
        &object,
        &JsValue::from_str("object"),
        &object_value(image.object),
    );
    for (key, value) in [
        ("inline", JsValue::from_bool(image.inline)),
        ("width", optional_int(image.width)),
        ("height", optional_int(image.height)),
        ("bitsPerComponent", optional_int(image.bits_per_component)),
        ("predictor", optional_int(image.predictor)),
        ("interpolate", JsValue::from_bool(image.interpolate)),
    ] {
        let _ = js_sys::Reflect::set(&object, &JsValue::from_str(key), &value);
    }
    set_optional(&object, "colorSpace", image.color_space.as_deref());
    set_optional(&object, "mask", image.mask.as_deref());
    let filters = js_sys::Array::new();
    for filter in &image.filters {
        filters.push(&JsValue::from_str(filter));
    }
    let _ = js_sys::Reflect::set(&object, &JsValue::from_str("filters"), &filters);
    object.into()
}

fn descendant_value(descendant: &pdf2::FontDescendant) -> JsValue {
    let object = js_sys::Object::new();
    let _ = js_sys::Reflect::set(
        &object,
        &JsValue::from_str("object"),
        &object_value(descendant.object),
    );
    set_optional(&object, "subtype", descendant.subtype.as_deref());
    set_optional(&object, "baseFont", descendant.base_font.as_deref());
    set_optional(&object, "embedded", descendant.embedded.as_deref());
    for (key, value) in [
        ("widths", optional_count(descendant.widths)),
        ("defaultWidth", optional_int(descendant.default_width)),
    ] {
        let _ = js_sys::Reflect::set(&object, &JsValue::from_str(key), &value);
    }
    object.into()
}

fn font_value(font: &pdf2::PageFont) -> JsValue {
    let object = js_sys::Object::new();
    set_optional(&object, "name", Some(&font.name));
    let _ = js_sys::Reflect::set(
        &object,
        &JsValue::from_str("object"),
        &object_value(font.object),
    );
    set_optional(&object, "subtype", font.subtype.as_deref());
    set_optional(&object, "baseFont", font.base_font.as_deref());
    set_optional(&object, "encoding", font.encoding.as_deref());
    set_optional(&object, "embedded", font.embedded.as_deref());
    for (key, value) in [
        ("toUnicode", JsValue::from_bool(font.to_unicode)),
        ("widths", optional_count(font.widths)),
        ("defaultWidth", optional_int(font.default_width)),
        ("firstChar", optional_int(font.first_char)),
        ("lastChar", optional_int(font.last_char)),
    ] {
        let _ = js_sys::Reflect::set(&object, &JsValue::from_str(key), &value);
    }
    let descendants = js_sys::Array::new();
    for descendant in &font.descendants {
        descendants.push(&descendant_value(descendant));
    }
    let _ = js_sys::Reflect::set(&object, &JsValue::from_str("descendants"), &descendants);
    object.into()
}

#[wasm_bindgen]
impl PdfDocument {
    /// Image XObjects and inline images used by a page, as objects with
    /// `name`, `object`, `inline`, `width`, `height`, `bitsPerComponent`,
    /// `colorSpace`, `filters`, `mask`, `predictor` and `interpolate`.
    ///
    /// Resource images appear first, in `/Resources /XObject` order, followed
    /// by inline images in content-stream order. Malformed or over-cap
    /// resources throw a structured JavaScript error.
    #[wasm_bindgen(js_name = pageImages)]
    pub fn page_images(&self, index: usize) -> Result<js_sys::Array, JsError> {
        let images = self.document.page_images(index).map_err(failure)?;
        let array = js_sys::Array::new();
        for image in &images {
            array.push(&image_value(image));
        }
        Ok(array)
    }

    /// One page image's bytes, indexed in the same order as `pageImages`.
    ///
    /// Generic filters and predictors are decoded; a terminal `/DCTDecode`,
    /// `/JPXDecode`, `/JBIG2Decode` or `/CCITTFaxDecode` codec payload is
    /// returned still encoded (the corresponding `pageImages` entry names the
    /// filter). Inline images are decoded from their payload range in the page
    /// content stream. An out-of-range page or image index and an over-cap
    /// decode throw a structured JavaScript error.
    #[wasm_bindgen(js_name = pageImageData)]
    pub fn page_image_data(
        &self,
        index: usize,
        image_index: usize,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let data = self
            .document
            .page_image_data(index, image_index)
            .map_err(failure)?;
        crate::u8_array(&data.bytes)
    }

    /// Font resources used by a page, as objects with `name`, `object`,
    /// `subtype`, `baseFont`, `encoding`, `embedded`, `toUnicode`, `widths`,
    /// `defaultWidth`, `firstChar`, `lastChar` and `descendants` (each with
    /// `object`, `subtype`, `baseFont`, `embedded`, `widths` and
    /// `defaultWidth`).
    ///
    /// Malformed or over-cap resources throw a structured JavaScript error.
    #[wasm_bindgen(js_name = pageFonts)]
    pub fn page_fonts(&self, index: usize) -> Result<js_sys::Array, JsError> {
        let fonts = self.document.page_fonts(index).map_err(failure)?;
        let array = js_sys::Array::new();
        for font in &fonts {
            array.push(&font_value(font));
        }
        Ok(array)
    }

    /// Decoded embedded `/FontFile`/`/FontFile2`/`/FontFile3` bytes for one
    /// page font resource (simple or composite descendant), as a `Uint8Array`,
    /// or `null` when the name is absent or the font has no embedded program.
    ///
    /// `name` is the `/Resources /Font` resource name without the leading
    /// slash. Decoding is bounded by the document's decoded limit; malformed
    /// or over-cap resources and decode failures throw a structured JavaScript
    /// error.
    #[wasm_bindgen(js_name = pageFontProgram)]
    pub fn page_font_program(&self, index: usize, name: &str) -> Result<JsValue, JsError> {
        match self
            .document
            .page_font_program(index, name)
            .map_err(failure)?
        {
            Some(bytes) => Ok(crate::u8_array(bytes.as_slice())?.into()),
            None => Ok(JsValue::NULL),
        }
    }

    /// One page's image and font inventory as `{images, fonts}` objects.
    ///
    /// Equivalent to calling `pageImages(index)` and `pageFonts(index)`, with
    /// the same absence and refusal rules.
    #[wasm_bindgen(js_name = pageInventory)]
    pub fn page_inventory(&self, index: usize) -> Result<JsValue, JsError> {
        let inventory = self.document.page_inventory(index).map_err(failure)?;
        let object = js_sys::Object::new();
        let images = js_sys::Array::new();
        for image in &inventory.images {
            images.push(&image_value(image));
        }
        let fonts = js_sys::Array::new();
        for font in &inventory.fonts {
            fonts.push(&font_value(font));
        }
        let _ = js_sys::Reflect::set(&object, &JsValue::from_str("images"), &images);
        let _ = js_sys::Reflect::set(&object, &JsValue::from_str("fonts"), &fonts);
        Ok(object.into())
    }
}

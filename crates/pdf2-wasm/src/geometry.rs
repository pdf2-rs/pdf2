//! Object-based text geometry, additive to the flat-array accessors.

use wasm_bindgen::prelude::*;

use crate::{PdfDocument, failure, rect_value};

fn set(object: &js_sys::Object, key: &str, value: JsValue) {
    let _ = js_sys::Reflect::set(object, &JsValue::from_str(key), &value);
}

fn text(object: &js_sys::Object, value: &str) {
    set(object, "text", JsValue::from_str(value));
}

fn page(object: &js_sys::Object, value: usize) {
    set(object, "page", JsValue::from_f64(value as f64));
}

#[wasm_bindgen]
impl PdfDocument {
    /// Line spans as `{text, bounds, page}` objects in reading order.
    /// `bounds` is `[x0, y0, x1, y1]`; `page` is zero-based.
    #[wasm_bindgen(js_name = spanDetails)]
    pub fn span_details(&self, index: usize) -> Result<JsValue, JsError> {
        let array = js_sys::Array::new();
        for span in self.spans_of(index)?.iter() {
            let object = js_sys::Object::new();
            text(&object, &span.text);
            set(&object, "bounds", rect_value(span.bounds));
            page(&object, index);
            array.push(&object);
        }
        Ok(array.into())
    }

    /// Painted glyphs as `{text, x, y, advance, size, page}` objects.
    /// Coordinates and metrics are the existing renderer geometry in page space.
    #[wasm_bindgen(js_name = glyphDetails)]
    pub fn glyph_details(&self, index: usize) -> Result<JsValue, JsError> {
        let glyphs = self.glyphs_of(index)?;
        let array = js_sys::Array::new();
        for (numbers, text_value) in glyphs.numbers.as_chunks::<4>().0.iter().zip(&glyphs.texts) {
            let object = js_sys::Object::new();
            text(&object, text_value);
            for (key, value) in [
                ("x", numbers[0]),
                ("y", numbers[1]),
                ("advance", numbers[2]),
                ("size", numbers[3]),
            ] {
                set(&object, key, JsValue::from_f64(value));
            }
            page(&object, index);
            array.push(&object);
        }
        Ok(array.into())
    }

    /// Search matches as `{text, page, line, bounds, start, end}` objects.
    /// `line` and `bounds` are `[x0, y0, x1, y1]`; offsets are character
    /// indices into the line, with `end` exclusive. Pages are zero-based.
    #[wasm_bindgen(js_name = searchMatchDetails)]
    pub fn search_match_details(&self, needle: &str) -> Result<JsValue, JsError> {
        let pages = self.document.search_matches(needle).map_err(failure)?;
        let array = js_sys::Array::new();
        for page_matches in pages {
            for hit in page_matches.matches {
                let object = js_sys::Object::new();
                text(&object, &hit.text);
                page(&object, page_matches.page);
                set(&object, "line", rect_value(hit.line));
                set(&object, "bounds", rect_value(hit.bounds));
                set(&object, "start", JsValue::from_f64(hit.start as f64));
                set(&object, "end", JsValue::from_f64(hit.end as f64));
                array.push(&object);
            }
        }
        Ok(array.into())
    }
}

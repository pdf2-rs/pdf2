//! One-pass canvas rendering that also returns the painted glyphs, so a text
//! layer does not need a second traced paint of the same page.

use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

use pdf2_render::{RenderOptions, render_page_number_traced_cached};

use crate::PdfDocument;
use crate::error::failure;
use crate::layers::paint_canvas;

fn set(object: &js_sys::Object, key: &str, value: JsValue) {
    let _ = js_sys::Reflect::set(object, &JsValue::from_str(key), &value);
}

#[wasm_bindgen]
impl PdfDocument {
    /// Render a page straight onto a canvas and return the report and painted
    /// glyphs from that same traced render.
    ///
    /// The result is an object `{report, glyphs, glyphTexts}`: `report` is the
    /// JSON string `renderPageToCanvas` returns, `glyphs` is a `Float64Array`
    /// of four page-space numbers per glyph in painting order
    /// (`[x, y, advance, size, …]`), and `glyphTexts` is the parallel array of
    /// characters, empty for a code the font's encoding cannot name. Building
    /// the text layer from these avoids the second traced render `glyphs` and
    /// `glyphTexts` perform, and decoded images are reused through the
    /// document's cache as in `renderPageToCanvas`.
    #[wasm_bindgen(js_name = renderPageToCanvasWithGlyphs)]
    pub fn render_page_to_canvas_with_glyphs(
        &self,
        index: usize,
        scale: f64,
        canvas: HtmlCanvasElement,
    ) -> Result<JsValue, JsError> {
        let traced = render_page_number_traced_cached(
            &self.document,
            index,
            &RenderOptions {
                scale,
                ..RenderOptions::default()
            },
            &self.cache,
        )
        .map_err(failure)?;
        let report = paint_canvas(&canvas, &traced.page)?;
        let mut numbers = Vec::with_capacity(traced.glyphs.len() * 4);
        let glyph_texts = js_sys::Array::new();
        for glyph in traced.glyphs {
            numbers.push(glyph.x);
            numbers.push(glyph.y);
            numbers.push(glyph.advance);
            numbers.push(glyph.size);
            glyph_texts.push(&JsValue::from_str(&glyph.text));
        }
        let length = u32::try_from(numbers.len()).map_err(|_| JsError::new("array too large"))?;
        let glyphs = js_sys::Float64Array::new_with_length(length);
        glyphs.copy_from(&numbers);
        let result = js_sys::Object::new();
        set(&result, "report", JsValue::from_str(&report));
        set(&result, "glyphs", glyphs.into());
        set(&result, "glyphTexts", glyph_texts.into());
        Ok(result.into())
    }
}

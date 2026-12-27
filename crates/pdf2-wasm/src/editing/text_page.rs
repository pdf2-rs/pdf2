//! Appending Unicode text pages to an opened document.

use pdf2::Rect;
use wasm_bindgen::prelude::*;

use crate::PdfDocument;
use crate::builder::{DEFAULT_PAGE_HEIGHT, DEFAULT_PAGE_WIDTH, page_dimension, parse_text_lines};
use crate::editing::failure;

#[wasm_bindgen]
impl PdfDocument {
    /// Append a Unicode text page and return the incrementally updated PDF
    /// bytes.
    ///
    /// `width` and `height` default to US Letter (612 × 792) and must be finite,
    /// positive and at most 14400 points. `items` is an array of
    /// `{ text, x, y, size }` objects with `x`/`y` in points (`y` on the
    /// baseline) and `size` in points. WinAnsi-only lines use the built-in
    /// Helvetica face; other lines use generated Type 3 glyph fonts from the
    /// bundled GNU Unifont table with `/ToUnicode` and `/ActualText`, so
    /// Cyrillic, Chinese, Japanese, Arabic, Hindi, emoji and other scripts draw
    /// and extract without a caller-supplied font. The page is appended to the
    /// existing page tree; the original pages and catalog are preserved.
    ///
    /// Throws a JavaScript error for malformed items, non-finite coordinates,
    /// non-positive sizes or over-limit text, and leaves the receiver untouched.
    #[wasm_bindgen(js_name = addTextPage)]
    pub fn add_text_page(
        &self,
        width: Option<f64>,
        height: Option<f64>,
        items: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let width = page_dimension(width, DEFAULT_PAGE_WIDTH, "width")?;
        let height = page_dimension(height, DEFAULT_PAGE_HEIGHT, "height")?;
        let lines = parse_text_lines(items)?;
        let mut edit = self.editable()?;
        edit.add_text_page(Rect::new(0.0, 0.0, width, height), &lines)
            .map_err(failure)?;
        Self::saved(&edit)
    }
}

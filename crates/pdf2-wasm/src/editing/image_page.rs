//! `PdfDocument.addImagePage`: image pages appended to opened documents.

use pdf2::Rect;
use wasm_bindgen::prelude::*;

use crate::PdfDocument;
use crate::builder::{DEFAULT_PAGE_HEIGHT, DEFAULT_PAGE_WIDTH, page_dimension};
use crate::editing::failure;

#[wasm_bindgen]
impl PdfDocument {
    /// Append a page carrying one image and return the incrementally updated
    /// PDF bytes.
    ///
    /// `format` is `'rgb'`, `'gray'` or `'jpeg'`; `width` and `height` are the
    /// image's sample dimensions and are required for every format (including
    /// JPEG). `data` is a `Uint8Array` of RGB8 pixels, Gray8 samples or an
    /// encoded JPEG file. `pageWidth` and `pageHeight` are the page box in
    /// points and default to US Letter (`612 × 792`), each finite, positive
    /// and at most `14400` points. `placement` is `[x0, y0, x1, y1]` in page
    /// user space, or `null`/`undefined` to fill the page box. The page is
    /// appended to the existing page tree; the original pages and catalog are
    /// preserved.
    ///
    /// Throws a JavaScript error for an unknown format, non-integer or
    /// out-of-range dimensions, a mismatched RGB8/Gray8 length, empty JPEG
    /// bytes, non-finite placement or page box, or a page ceiling, and leaves
    /// the receiver untouched.
    #[wasm_bindgen(js_name = addImagePage)]
    #[allow(clippy::too_many_arguments)]
    pub fn add_image_page(
        &self,
        format: &str,
        width: f64,
        height: f64,
        data: JsValue,
        page_width: Option<f64>,
        page_height: Option<f64>,
        placement: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let page_width = page_dimension(page_width, DEFAULT_PAGE_WIDTH, "width")?;
        let page_height = page_dimension(page_height, DEFAULT_PAGE_HEIGHT, "height")?;
        let parsed = crate::image_page::parse(format, width, height, &data, &placement)?;
        let mut edit = self.editable()?;
        edit.add_image_page(Rect::new(0.0, 0.0, page_width, page_height), &parsed.page())
            .map_err(failure)?;
        Self::saved(&edit)
    }
}

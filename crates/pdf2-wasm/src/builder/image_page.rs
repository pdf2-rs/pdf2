//! `PdfBuilder.addImagePage`: image pages on new documents.

use pdf2::Rect;
use wasm_bindgen::prelude::*;

use super::{DEFAULT_PAGE_HEIGHT, DEFAULT_PAGE_WIDTH, PdfBuilder, page_dimension};
use crate::editing::failure;

#[wasm_bindgen]
impl PdfBuilder {
    /// Append a page carrying one image.
    ///
    /// `format` is `'rgb'`, `'gray'` or `'jpeg'`; `width` and `height` are the
    /// image's sample dimensions and are required for every format (including
    /// JPEG). `data` is a `Uint8Array` of RGB8 pixels, Gray8 samples or an
    /// encoded JPEG file. `pageWidth` and `pageHeight` are the page box in
    /// points and default to US Letter (`612 × 792`), each finite, positive
    /// and at most `14400` points. `placement` is `[x0, y0, x1, y1]` in page
    /// user space, or `null`/`undefined` to fill the page box.
    ///
    /// RGB8 and Gray8 data must contain exactly `width × height × 3` or
    /// `width × height` bytes; JPEG data must not be empty. Any refusal throws
    /// a JavaScript error and leaves the builder unchanged.
    #[wasm_bindgen(js_name = addImagePage)]
    #[allow(clippy::too_many_arguments)]
    pub fn add_image_page(
        &mut self,
        format: &str,
        width: f64,
        height: f64,
        data: JsValue,
        page_width: Option<f64>,
        page_height: Option<f64>,
        placement: JsValue,
    ) -> Result<(), JsError> {
        let page_width = page_dimension(page_width, DEFAULT_PAGE_WIDTH, "width")?;
        let page_height = page_dimension(page_height, DEFAULT_PAGE_HEIGHT, "height")?;
        let parsed = crate::image_page::parse(format, width, height, &data, &placement)?;
        self.builder
            .add_image_page(Rect::new(0.0, 0.0, page_width, page_height), &parsed.page())
            .map_err(failure)?;
        Ok(())
    }
}

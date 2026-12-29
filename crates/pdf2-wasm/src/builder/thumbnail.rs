//! `PdfBuilder.setPageThumbnail` and `clearPageThumbnail`.

use wasm_bindgen::prelude::*;

use super::PdfBuilder;
use crate::editing::failure;

#[wasm_bindgen]
impl PdfBuilder {
    /// Attach or replace zero-based page `index`'s `/Thumb` from raw RGB8
    /// samples.
    ///
    /// `width` and `height` are positive integers up to 65535 and `rgb` must
    /// hold exactly `width × height × 3` bytes. Invalid arguments throw and
    /// leave the builder unchanged.
    #[wasm_bindgen(js_name = setPageThumbnail)]
    pub fn set_page_thumbnail(
        &mut self,
        index: usize,
        width: f64,
        height: f64,
        rgb: &[u8],
    ) -> Result<(), JsError> {
        let width = crate::thumbnail::dimension(width, "width")?;
        let height = crate::thumbnail::dimension(height, "height")?;
        self.builder
            .set_page_thumbnail(index, width, height, rgb)
            .map_err(failure)
    }

    /// Remove zero-based page `index`'s `/Thumb` entry, if present.
    #[wasm_bindgen(js_name = clearPageThumbnail)]
    pub fn clear_page_thumbnail(&mut self, index: usize) -> Result<(), JsError> {
        self.builder.clear_page_thumbnail(index).map_err(failure)
    }
}

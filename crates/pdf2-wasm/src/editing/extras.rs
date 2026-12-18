use super::failure;
use crate::PdfDocument;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
impl PdfDocument {
    /// Reorder a page within its parent's `/Kids` array and return the bytes.
    #[wasm_bindgen(js_name = movePage)]
    pub fn move_page(&self, from: usize, to: usize) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.move_page(from, to).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Duplicate the zero-based page `index` and return the updated PDF bytes.
    #[wasm_bindgen(js_name = duplicatePage)]
    pub fn duplicate_page(&self, index: usize) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.duplicate_page(index).map_err(failure)?;
        Self::saved(&edit)
    }
}

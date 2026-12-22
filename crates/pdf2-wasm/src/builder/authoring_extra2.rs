//! Builder bindings for `/MarkInfo`, page XMP metadata and clearing a page's
//! `/PieceInfo`.

use wasm_bindgen::prelude::*;

use super::PdfBuilder;
use crate::editing::args::mark_info;
use crate::editing::failure;

#[wasm_bindgen]
impl PdfBuilder {
    /// Write the catalog's `/MarkInfo` flags: `{marked?, suspects?,
    /// userProperties?}`; omitted flags are false and all-false removes the
    /// dictionary. Unknown fields and non-boolean values throw unchanged.
    #[wasm_bindgen(js_name = setMarkInfo)]
    pub fn set_mark_info(&mut self, info: JsValue) -> Result<(), JsError> {
        let parsed = mark_info(&info)?;
        self.builder.set_mark_info(&parsed).map_err(failure)
    }

    /// Remove the catalog's `/MarkInfo` dictionary, if present.
    #[wasm_bindgen(js_name = clearMarkInfo)]
    pub fn clear_mark_info(&mut self) -> Result<(), JsError> {
        self.builder.clear_mark_info().map_err(failure)
    }

    /// Attach an XMP metadata packet to zero-based page `index` (§14.3.2).
    ///
    /// Packets over 1 MiB and out-of-range pages throw without changing the
    /// builder.
    #[wasm_bindgen(js_name = setPageMetadata)]
    pub fn set_page_metadata(&mut self, index: usize, xmp: &[u8]) -> Result<(), JsError> {
        self.builder
            .set_page_metadata(index, xmp.to_vec())
            .map_err(failure)
    }

    /// Remove page `index`'s `/Metadata` entry, if present.
    #[wasm_bindgen(js_name = clearPageMetadata)]
    pub fn clear_page_metadata(&mut self, index: usize) -> Result<(), JsError> {
        self.builder.clear_page_metadata(index).map_err(failure)
    }

    /// Remove all `/PieceInfo` application entries from page `index`.
    #[wasm_bindgen(js_name = clearPagePieceInfo)]
    pub fn clear_page_piece_info(&mut self, index: usize) -> Result<(), JsError> {
        self.builder.clear_page_piece_info(index).map_err(failure)
    }
}

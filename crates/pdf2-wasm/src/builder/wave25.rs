//! Wave 25 builder bindings: assembling a new PDF from existing pages.

use wasm_bindgen::prelude::*;

use super::PdfBuilder;
use crate::editing::failure;
use crate::editing::wave25::{open_source, page_indices};

#[wasm_bindgen]
impl PdfBuilder {
    /// Append a copy of page `index` (zero-based) from `source` to the new
    /// document, with an optional `password` for an encrypted source.
    ///
    /// The page keeps its content, resources, annotations and referenced
    /// objects. Throws on an out-of-range or direct source page, leaving the
    /// builder unchanged.
    #[wasm_bindgen(js_name = importPage)]
    pub fn import_page(
        &mut self,
        source: &[u8],
        index: usize,
        password: Option<String>,
    ) -> Result<(), JsError> {
        let source = open_source(source, password)?;
        self.builder.import_page(&source, index).map_err(failure)?;
        Ok(())
    }

    /// Append copies of the selected source `pages` (zero-based indexes, in
    /// order) to the new document, with an optional `password` for an
    /// encrypted source.
    ///
    /// One object map is shared across the call. Throws on a repeated or
    /// out-of-range page, a non-array `pages` or a non-integer entry, leaving
    /// the builder unchanged.
    #[wasm_bindgen(js_name = importPages)]
    pub fn import_pages(
        &mut self,
        source: &[u8],
        pages: JsValue,
        password: Option<String>,
    ) -> Result<(), JsError> {
        let indices = page_indices(&pages, "pages")?;
        let source = open_source(source, password)?;
        self.builder
            .import_pages(&source, &indices)
            .map_err(failure)?;
        Ok(())
    }
}

//! Wave 25 editing bindings: importing selected pages or a whole document into
//! an opened PDF, and extracting selected pages into a new PDF.

use pdf2::{Document as Pdf2Document, DocumentBuilder};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

use super::failure;
use crate::PdfDocument;

/// Most pages one JavaScript selection may name, matching the reader's default
/// page limit.
const MAX_PAGE_SELECTION: usize = 1 << 17;

/// Parse a JavaScript array of zero-based page indexes.
pub(crate) fn page_indices(value: &JsValue, name: &str) -> Result<Vec<usize>, JsError> {
    let array: js_sys::Array = value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new(&format!("`{name}` must be an array of page indexes")))?;
    if array.length() as usize > MAX_PAGE_SELECTION {
        return Err(JsError::new("page selection exceeds the page limit"));
    }
    let mut out = Vec::with_capacity(array.length() as usize);
    for index in 0..array.length() {
        let number = array
            .get(index)
            .as_f64()
            .ok_or_else(|| JsError::new(&format!("`{name}` entries must be page numbers")))?;
        if !number.is_finite() || number < 0.0 || number.fract() != 0.0 || number > u32::MAX as f64
        {
            return Err(JsError::new(&format!(
                "`{name}` entries must be non-negative integers"
            )));
        }
        out.push(number as usize);
    }
    Ok(out)
}

/// Open PDF bytes with an optional password.
pub(crate) fn open_source(
    source: &[u8],
    password: Option<String>,
) -> Result<Pdf2Document, JsError> {
    let password = password.unwrap_or_default();
    Pdf2Document::open_with_password(source.to_vec(), password.as_bytes()).map_err(failure)
}

#[wasm_bindgen]
impl PdfDocument {
    /// Insert a copy of page `index` (zero-based) from `source` at position
    /// `at` (zero-based; equal to `pageCount()` appends) and return the
    /// incrementally updated PDF bytes.
    ///
    /// The imported page keeps its content, resources, annotations and the
    /// object graph they reach; a `password` opens an encrypted source. The
    /// call throws on an out-of-range position or page and leaves the receiver
    /// unchanged.
    #[wasm_bindgen(js_name = importPageAt)]
    pub fn import_page_at(
        &self,
        source: &[u8],
        index: usize,
        at: usize,
        password: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let source = open_source(source, password)?;
        let mut edit = self.editable()?;
        edit.import_page_at(at, &source, index).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Append copies of the selected source `pages` (zero-based indexes, in
    /// order) and return the incrementally updated PDF bytes.
    ///
    /// One object map is shared across the call, so resources named by several
    /// pages are copied once. Throws on a repeated or out-of-range page, a
    /// non-array `pages` or a non-integer entry, and leaves the receiver
    /// unchanged.
    #[wasm_bindgen(js_name = importPages)]
    pub fn import_pages(
        &self,
        source: &[u8],
        pages: JsValue,
        password: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let indices = page_indices(&pages, "pages")?;
        let source = open_source(source, password)?;
        let mut edit = self.editable()?;
        edit.import_pages(&source, &indices).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Append every page of `source` and return the incrementally updated PDF
    /// bytes.
    ///
    /// A `password` opens an encrypted source; the receiver is unchanged when
    /// the import is refused.
    #[wasm_bindgen(js_name = mergeDocument)]
    pub fn merge_document(
        &self,
        source: &[u8],
        password: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let source = open_source(source, password)?;
        let mut edit = self.editable()?;
        edit.merge_document(&source).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Build a new PDF 2.0 document containing only the selected `pages`
    /// (zero-based indexes, in output order) of this document and return its
    /// bytes.
    ///
    /// The result is a clean document without the source catalog's bookmarks,
    /// destinations or page labels; each page's content, resources and
    /// annotations are copied. Throws on an empty, repeated or out-of-range
    /// selection.
    #[wasm_bindgen(js_name = extractPages)]
    pub fn extract_pages(&self, pages: JsValue) -> Result<js_sys::Uint8Array, JsError> {
        let indices = page_indices(&pages, "pages")?;
        let builder = DocumentBuilder::extract_pages(&self.document, &indices).map_err(failure)?;
        let bytes = builder.save().map_err(failure)?;
        crate::u8_array(&bytes)
    }
}

//! Borrow cached pages for the document accessors instead of cloning them.

use pdf2::{Document, Error, Page};
use wasm_bindgen::prelude::*;

use crate::error::failure;

/// Run `f` over the page at `index`, borrowed from the document's cached page
/// tree. Lookup failures keep the messages [`Document::page`] reports.
pub(crate) fn with_page<R>(
    document: &Document,
    index: usize,
    f: impl FnOnce(&Page) -> Result<R, JsError>,
) -> Result<R, JsError> {
    document
        .with_pages(|pages| {
            let Some(page) = pages.get(index) else {
                let what = if index == 0 && pages.is_empty() {
                    "page tree has no pages"
                } else {
                    "page index is past the last page"
                };
                return Err(failure(Error::malformed(what)));
            };
            f(page)
        })
        .map_err(failure)?
}

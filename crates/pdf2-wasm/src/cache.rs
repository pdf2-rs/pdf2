//! Read-only accessor caches for the wasm bindings.
//!
//! A `PdfDocument` is immutable for its life: the authoring methods re-open the
//! original bytes and return new ones, so a read-only accessor's result cannot
//! change. The demo reads the same facts repeatedly — the outline panel, the
//! field list, a page's annotations — and each accessor walks the document
//! (and often decodes streams) to build a JavaScript value. Caching that value
//! lets a repeated call return a handle instead of re-walking.
//!
//! A `JsValue` is a handle, so a hit clones the handle rather than copying the
//! object. Only successful results are stored; an error is never cached, so a
//! later call retries. The caches are cleared when a budget setter could change
//! what an accessor returns.

use std::cell::RefCell;
use std::collections::BTreeMap;

use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

use crate::PdfDocument;
use crate::error::failure;
use crate::page_access::with_page;

/// Read-only accessor results, keyed by accessor name and, for per-page
/// accessors, the page index.
#[derive(Default)]
pub(crate) struct AccessorCache {
    document: RefCell<BTreeMap<&'static str, JsValue>>,
    page: RefCell<BTreeMap<(&'static str, usize), JsValue>>,
    numbers: RefCell<BTreeMap<(&'static str, usize), f64>>,
    field: RefCell<BTreeMap<String, JsValue>>,
    metadata: RefCell<Option<Option<String>>>,
}

impl AccessorCache {
    /// A document-level accessor that can fail.
    pub(crate) fn document(
        &self,
        key: &'static str,
        compute: impl FnOnce() -> Result<JsValue, JsError>,
    ) -> Result<JsValue, JsError> {
        if let Some(value) = self.document.borrow().get(key) {
            return Ok(value.clone());
        }
        let value = compute()?;
        self.document.borrow_mut().insert(key, value.clone());
        Ok(value)
    }

    /// A document-level accessor that cannot fail.
    pub(crate) fn document_value(
        &self,
        key: &'static str,
        compute: impl FnOnce() -> JsValue,
    ) -> JsValue {
        if let Some(value) = self.document.borrow().get(key) {
            return value.clone();
        }
        let value = compute();
        self.document.borrow_mut().insert(key, value.clone());
        value
    }

    /// A per-page accessor that can fail.
    pub(crate) fn page(
        &self,
        key: &'static str,
        index: usize,
        compute: impl FnOnce() -> Result<JsValue, JsError>,
    ) -> Result<JsValue, JsError> {
        let slot = (key, index);
        if let Some(value) = self.page.borrow().get(&slot) {
            return Ok(value.clone());
        }
        let value = compute()?;
        self.page.borrow_mut().insert(slot, value.clone());
        Ok(value)
    }

    /// A per-page accessor returning a number.
    pub(crate) fn page_number(
        &self,
        key: &'static str,
        index: usize,
        compute: impl FnOnce() -> Result<f64, JsError>,
    ) -> Result<f64, JsError> {
        let slot = (key, index);
        if let Some(value) = self.numbers.borrow().get(&slot) {
            return Ok(*value);
        }
        let value = compute()?;
        self.numbers.borrow_mut().insert(slot, value);
        Ok(value)
    }

    /// A named field accessor that can fail.
    pub(crate) fn field(
        &self,
        name: &str,
        compute: impl FnOnce() -> Result<JsValue, JsError>,
    ) -> Result<JsValue, JsError> {
        if let Some(value) = self.field.borrow().get(name) {
            return Ok(value.clone());
        }
        let value = compute()?;
        self.field
            .borrow_mut()
            .insert(name.to_owned(), value.clone());
        Ok(value)
    }

    /// The XMP metadata packet. `None` (no packet) is a successful result and
    /// is cached; the accessor never errors.
    pub(crate) fn metadata(&self, compute: impl FnOnce() -> Option<String>) -> Option<String> {
        if let Some(cached) = self.metadata.borrow().as_ref() {
            return cached.clone();
        }
        let value = compute();
        *self.metadata.borrow_mut() = Some(value.clone());
        value
    }

    /// Drop every cached result. Called when a budget setter could change what
    /// a read-only accessor returns.
    pub(crate) fn clear(&self) {
        self.document.borrow_mut().clear();
        self.page.borrow_mut().clear();
        self.numbers.borrow_mut().clear();
        self.field.borrow_mut().clear();
        *self.metadata.borrow_mut() = None;
    }
}

#[wasm_bindgen]
impl PdfDocument {
    /// Page content streams as `{object, length}` entries in paint order.
    ///
    /// The length is the decoded stream length, so a repeated call would
    /// re-inflate every content stream; the result is cached per page.
    #[wasm_bindgen(js_name = pageContentStreams)]
    pub fn page_content_streams(&self, index: usize) -> Result<js_sys::Array, JsError> {
        let value = self.accessors.page("pageContentStreams", index, || {
            with_page(&self.document, index, |page| {
                let streams = js_sys::Array::new();
                for id in &page.contents {
                    let bytes = self.document.stream_data(*id).map_err(failure)?;
                    let entry = js_sys::Object::new();
                    for (key, value) in [
                        (
                            "object",
                            JsValue::from_str(&format!("{} {}", id.number, id.generation)),
                        ),
                        ("length", JsValue::from_f64(bytes.len() as f64)),
                    ] {
                        let _ = js_sys::Reflect::set(&entry, &JsValue::from_str(key), &value);
                    }
                    streams.push(&entry);
                }
                Ok(JsValue::from(streams))
            })
        })?;
        Ok(value.unchecked_into::<js_sys::Array>())
    }
}

//! WebAssembly bindings for the `pdf2` crate: document facts (pages, text,
//! metadata), pixel/canvas rendering, and JavaScript exceptions for errors.

use core::fmt::Write as _;
use std::cell::RefCell;
mod glyph_cache;

use std::collections::BTreeMap;
use std::rc::Rc;

use bytes::{u8_array, u8_clamped_array};
use js_sys::Uint8ClampedArray;
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

use pdf2::Document as Pdf2Document;
use pdf2::{Action, ActionDetail};
use pdf2_render::{
    IMAGE_CACHE_BUDGET_BYTES, ImageCache, ImageInterpolation, RenderOptions, SharedImageCache,
    render_page_number_cached, render_page_number_cached_with_interpolation,
    render_page_number_traced_cached,
};
mod action_value;
mod annotation_details;
mod attachment_info;
mod builder;
mod bytes;
mod cache;
mod canvas_glyphs;
mod catalog_permissions;
mod editing;
mod error;
mod extras_authoring;
mod extras_wave9;
mod form_fields;
mod form_metadata;
mod geometry;
mod image_page;
mod info_extras;
mod inspection;
mod inventory;
mod layers;
mod link_values;
mod outlines;
mod page_access;
mod page_prepress;
mod readers;
mod readers_more;
mod thumbnail;
pub(crate) use error::failure;
pub(crate) fn rect_value(rect: pdf2::Rect) -> JsValue {
    let array = js_sys::Array::new();
    for value in [rect.x0, rect.y0, rect.x1, rect.y1] {
        array.push(&JsValue::from_f64(value));
    }
    array.into()
}
fn struct_node_value(node: &pdf2::StructNode) -> JsValue {
    let object = js_sys::Object::new();
    let id = node.id.map_or(JsValue::NULL, |id| {
        JsValue::from_str(&format!("{} {}", id.number, id.generation))
    });
    let _ = js_sys::Reflect::set(&object, &JsValue::from_str("id"), &id);
    set_optional(&object, "kind", node.kind.as_deref());
    set_optional(&object, "actualText", node.actual_text.as_deref());
    set_optional(&object, "altText", node.alt_text.as_deref());
    set_optional(&object, "language", node.language.as_deref());
    let children = js_sys::Array::new();
    for child in &node.children {
        let entry = js_sys::Object::new();
        match child {
            pdf2::StructChild::Element(element) => {
                let value = struct_node_value(element);
                let _ = js_sys::Reflect::set(&entry, &JsValue::from_str("element"), &value);
            }
            pdf2::StructChild::Content(index) => {
                let value = JsValue::from_f64(*index as f64);
                let _ = js_sys::Reflect::set(&entry, &JsValue::from_str("content"), &value);
            }
            pdf2::StructChild::Marked(name) => {
                let value = JsValue::from_str(name);
                let _ = js_sys::Reflect::set(&entry, &JsValue::from_str("marked"), &value);
            }
        }
        children.push(&entry);
    }
    let _ = js_sys::Reflect::set(&object, &JsValue::from_str("children"), &children);
    object.into()
}
pub(crate) fn set_optional(object: &js_sys::Object, key: &str, value: Option<&str>) {
    let value = value.map_or(JsValue::NULL, JsValue::from_str);
    let _ = js_sys::Reflect::set(object, &JsValue::from_str(key), &value);
}
/// The renderer's report as a JSON object of `"reason": count`.
fn report_json(report: &pdf2_render::Report) -> String {
    let capacity = 2 + report
        .unsupported
        .keys()
        .map(|reason| reason.len() + 12)
        .sum::<usize>();
    let mut json = String::with_capacity(capacity);
    json.push('{');
    for (index, (reason, count)) in report.unsupported.iter().enumerate() {
        if index > 0 {
            json.push(',');
        }
        json.push('"');
        // A reason is a PDF content-stream operator, and an operator may carry
        // any regular byte, including control characters: escape them or the
        // report is not valid JSON. The CLI's `json.rs` is the reference
        // escaper; U+007F is escaped too, though JSON permits it raw.
        for character in reason.chars() {
            match character {
                '\\' => json.push_str("\\\\"),
                '"' => json.push_str("\\\""),
                '\n' => json.push_str("\\n"),
                '\r' => json.push_str("\\r"),
                '\t' => json.push_str("\\t"),
                '\u{08}' => json.push_str("\\b"),
                '\u{0c}' => json.push_str("\\f"),
                character if (character as u32) < 0x20 || character as u32 == 0x7f => {
                    let _ = write!(json, "\\u{:04x}", character as u32);
                }
                character => json.push(character),
            }
        }
        json.push_str("\":");
        let _ = write!(json, "{count}");
    }
    json.push('}');
    json
}

/// An open PDF document.
#[wasm_bindgen]
pub struct PdfDocument {
    document: Pdf2Document,
    /// Decoded images, kept for the life of the document: the demo re-renders
    /// the same page on every zoom and scroll, and a scanned page's cost is
    /// inflating its images. Capped by [`IMAGE_CACHE_BUDGET_BYTES`].
    cache: SharedImageCache,
    /// Glyph boxes already extracted per page, shared by `glyphs` and
    /// `glyphTexts`: both are called back to back for the text layer, and a
    /// traced render paints the page to place the glyphs. Cached with the
    /// image cache, the second call and the second accessor are free. Bounded
    /// by `crate::glyph_cache::MAX_GLYPH_CACHE_PAGES`.
    glyphs: RefCell<BTreeMap<usize, Rc<PageGlyphs>>>,
    /// The last page whose text was extracted: the demo asks for a page's
    /// text after every render, and extracting re-runs the text interpreter.
    text: RefCell<Option<(usize, Rc<String>)>>,
    /// The last page whose spans were extracted, shared by `spans`,
    /// `spanTexts` and `spanDetails`: extracting re-runs the text interpreter
    /// over the page, and the accessors are called back to back.
    spans: RefCell<Option<(usize, Rc<Vec<pdf2::TextSpan>>)>>,
    /// The last search's hits, shared by `search` and `searchTexts`: the
    /// accessors are called back to back with the same needle, and searching
    /// re-runs the text interpreter over every page.
    search: RefCell<Option<(String, Rc<Vec<pdf2::PageHits>>)>>,
    /// The last `searchMatches` result, shared by `searchMatches` and
    /// `searchMatchDetails`, which are likewise called back to back.
    search_matches: RefCell<Option<(String, Rc<Vec<pdf2::PageMatches>>)>>,
    /// Read-only accessor results, shared by the accessors that walk the
    /// document or a page to build a JavaScript value: the demo reads the same
    /// facts repeatedly, and a cached handle is far cheaper than re-walking.
    /// Cleared by the budget setters, which can change what an accessor sees.
    accessors: crate::cache::AccessorCache,
    /// The document's page labels, shared by `pageLabels` and
    /// `pageIndexForLabel`: computing them formats a label for every page.
    /// Failures are not cached.
    page_labels: RefCell<Option<Rc<Vec<String>>>>,
    password: Vec<u8>,
}

/// One page's painted glyphs, in the parallel arrays the accessors hand out.
struct PageGlyphs {
    /// `[x, y, advance, size]` per glyph, in painting order.
    numbers: Vec<f64>,
    /// The character of each glyph, parallel to `numbers`.
    texts: Vec<String>,
}

/// Open a PDF from bytes, with an optional password.
///
/// ```js
/// import init, { open } from "./pdf2_wasm.js";
/// await init();
/// const doc = open(bytes, null);
/// ```
#[wasm_bindgen(js_name = open)]
pub fn open(bytes: Vec<u8>, password: Option<String>) -> Result<PdfDocument, JsError> {
    PdfDocument::from_bytes(bytes, password)
}

#[wasm_bindgen]
impl PdfDocument {
    /// The cached page labels, computing them on first use. An error is not
    /// stored, so a later call retries.
    fn cached_page_labels(&self) -> Result<Rc<Vec<String>>, JsError> {
        if let Some(labels) = self.page_labels.borrow().as_ref() {
            return Ok(Rc::clone(labels));
        }
        let labels = Rc::new(self.document.page_labels().map_err(failure)?);
        *self.page_labels.borrow_mut() = Some(Rc::clone(&labels));
        Ok(labels)
    }

    /// Open a PDF from bytes; `new PdfDocument(bytes)` and
    /// `new PdfDocument(bytes, password)` both work.
    #[wasm_bindgen(constructor)]
    pub fn from_bytes(bytes: Vec<u8>, password: Option<String>) -> Result<PdfDocument, JsError> {
        let password = password.map_or_else(Vec::new, String::into_bytes);
        Pdf2Document::open_with_password(bytes, &password)
            .map(|document| Self {
                document,
                cache: Rc::new(RefCell::new(ImageCache::new(IMAGE_CACHE_BUDGET_BYTES))),
                glyphs: RefCell::new(BTreeMap::new()),
                text: RefCell::new(None),
                spans: RefCell::new(None),
                search: RefCell::new(None),
                search_matches: RefCell::new(None),
                accessors: crate::cache::AccessorCache::default(),
                page_labels: RefCell::new(None),
                password,
            })
            .map_err(failure)
    }

    /// The version from the header, e.g. `"2.0"`.
    #[wasm_bindgen(js_name = version)]
    pub fn version(&self) -> String {
        self.document.version().to_owned()
    }

    /// The trailer's `/Size` entry, when it is a direct integer.
    #[wasm_bindgen(js_name = trailerSize)]
    pub fn trailer_size(&self) -> Option<f64> {
        self.document
            .trailer()
            .get(b"Size")
            .and_then(pdf2::Object::as_integer)
            .map(|value| value as f64)
    }

    /// Whether the document was opened with a security handler.
    #[wasm_bindgen(js_name = isEncrypted)]
    pub fn is_encrypted(&self) -> bool {
        self.document.is_encrypted()
    }

    /// Non-secret security-handler details, or `null` when unencrypted.
    #[wasm_bindgen(js_name = encryptionInfo)]
    pub fn encryption_info(&self) -> Result<JsValue, JsError> {
        let Some(info) = self.document.encryption_info().map_err(failure)? else {
            return Ok(JsValue::NULL);
        };
        let object = js_sys::Object::new();
        let set = |key: &str, value: JsValue| {
            let _ = js_sys::Reflect::set(&object, &JsValue::from_str(key), &value);
        };
        set("version", JsValue::from_f64(info.version as f64));
        set("revision", JsValue::from_f64(info.revision as f64));
        set("keyLength", JsValue::from_f64(info.key_length as f64));
        set("encryptMetadata", JsValue::from_bool(info.encrypt_metadata));
        set("stringCipher", JsValue::from_str(&info.string_cipher));
        set("streamCipher", JsValue::from_str(&info.stream_cipher));
        set("embeddedCipher", JsValue::from_str(&info.embedded_cipher));
        let filters = js_sys::Object::new();
        for (name, cipher) in &info.crypt_filters {
            let _ = js_sys::Reflect::set(
                &filters,
                &JsValue::from_str(name),
                &JsValue::from_str(cipher),
            );
        }
        set("cryptFilters", filters.into());
        Ok(object.into())
    }

    /// Whether the first object carries a `/Linearized` dictionary.
    #[wasm_bindgen(js_name = isLinearized)]
    pub fn is_linearized(&self) -> Result<bool, JsError> {
        self.document
            .linearization()
            .map(|value| value.is_some())
            .map_err(failure)
    }

    /// Whether opening had to rebuild a damaged cross-reference table.
    #[wasm_bindgen(js_name = repaired)]
    pub fn repaired(&self) -> bool {
        self.document.repaired()
    }

    /// Number of entries in the document's cross-reference table.
    #[wasm_bindgen(js_name = xrefCount)]
    pub fn xref_count(&self) -> usize {
        self.document.xref().len()
    }

    /// The current decoded-stream budget in bytes.
    #[wasm_bindgen(js_name = decodedLimit)]
    pub fn decoded_limit(&self) -> usize {
        self.document.decoded_limit()
    }

    /// Set the decoded-stream byte budget.
    #[wasm_bindgen(js_name = setDecodedLimit)]
    pub fn set_decoded_limit(&self, bytes: usize) {
        self.document.set_decoded_limit(bytes);
        self.accessors.clear();
    }

    /// The current object-count budget.
    #[wasm_bindgen(js_name = objectLimit)]
    pub fn object_limit(&self) -> usize {
        self.document.object_limit()
    }

    /// Set the object-count budget.
    #[wasm_bindgen(js_name = setObjectLimit)]
    pub fn set_object_limit(&self, objects: usize) {
        self.document.set_object_limit(objects);
        self.accessors.clear();
    }

    /// The current page-count budget.
    #[wasm_bindgen(js_name = pageLimit)]
    pub fn page_limit(&self) -> usize {
        self.document.page_limit()
    }

    /// Set the page-count budget.
    #[wasm_bindgen(js_name = setPageLimit)]
    pub fn set_page_limit(&self, pages: usize) {
        self.document.set_page_limit(pages);
        self.accessors.clear();
    }

    /// Whether an object number exists in the cross-reference table.
    #[wasm_bindgen(js_name = containsObject)]
    pub fn contains_object(&self, number: u32) -> bool {
        self.document.contains_object(number)
    }

    /// Size in bytes of the document's original file bytes.
    #[wasm_bindgen(js_name = fileSize)]
    pub fn file_size(&self) -> usize {
        self.document.base_bytes().len()
    }

    /// The declared `/Pages /Count` integer.
    #[wasm_bindgen(js_name = declaredPageCount)]
    pub fn declared_page_count(&self) -> Result<f64, JsError> {
        self.document
            .declared_page_count()
            .map(|count| count as f64)
            .map_err(failure)
    }

    /// Number of pages.
    #[wasm_bindgen(js_name = pageCount)]
    pub fn page_count(&self) -> Result<usize, JsError> {
        self.document.page_count().map_err(failure)
    }

    /// `[width, height]` of a page in PDF points, counting from 0.
    #[wasm_bindgen(js_name = pageSize)]
    pub fn page_size(&self, index: usize) -> Result<js_sys::Float64Array, JsError> {
        page_access::with_page(&self.document, index, |page| {
            let rect = page
                .media_box
                .ok_or_else(|| JsError::new("page has no media box"))?;
            let out = js_sys::Float64Array::new_with_length(2);
            out.copy_from(&[rect.width(), rect.height()]);
            Ok(out)
        })
    }

    /// The zero-based page index carrying a label, or -1 when no page does.
    #[wasm_bindgen(js_name = pageIndexForLabel)]
    pub fn page_index_for_label(&self, label: &str) -> Result<i32, JsError> {
        let labels = self.cached_page_labels()?;
        Ok(labels
            .iter()
            .position(|candidate| candidate == label)
            .map_or(-1, |index| index as i32))
    }

    /// Decoded content stream bytes of a page as a Uint8Array.
    #[wasm_bindgen(js_name = pageContent)]
    pub fn page_content(&self, index: usize) -> Result<JsValue, JsError> {
        let array = page_access::with_page(&self.document, index, |page| {
            self.document
                .with_page_content(page, |content| Ok(u8_array(content)))
                .map_err(failure)?
        })?;
        Ok(array.into())
    }

    /// Number of content streams attached to a page, in painting order.
    #[wasm_bindgen(js_name = pageContentCount)]
    pub fn page_content_count(&self, index: usize) -> Result<usize, JsError> {
        page_access::with_page(&self.document, index, |page| Ok(page.contents.len()))
    }

    /// Zero-based indexes of pages whose media box contains a point.
    #[wasm_bindgen(js_name = pagesAt)]
    pub fn pages_at(&self, x: f64, y: f64) -> Result<Vec<u32>, JsError> {
        self.document
            .with_pages(|pages| {
                pages
                    .iter()
                    .enumerate()
                    .filter(|(_, page)| page.contains(x, y))
                    .map(|(index, _)| index as u32)
                    .collect::<Vec<u32>>()
            })
            .map_err(failure)
    }

    /// Effective page boxes as `{mediaBox, cropBox, trimBox, bleedBox, artBox}`,
    /// each a four-number array or null.
    #[wasm_bindgen(js_name = pageBoxes)]
    pub fn page_boxes(&self, index: usize) -> Result<JsValue, JsError> {
        self.accessors.page("pageBoxes", index, || {
            let boxes = page_access::with_page(&self.document, index, |page| {
                self.document.page_boxes(page).map_err(failure)
            })?;
            let object = js_sys::Object::new();
            for (key, rect) in [
                ("mediaBox", boxes.media_box),
                ("cropBox", boxes.crop_box),
                ("trimBox", boxes.trim_box),
                ("bleedBox", boxes.bleed_box),
                ("artBox", boxes.art_box),
            ] {
                let value = rect.map_or(JsValue::NULL, rect_value);
                let _ = js_sys::Reflect::set(&object, &JsValue::from_str(key), &value);
            }
            Ok(object.into())
        })
    }

    /// The page's effective `/UserUnit`, defaulting to `1.0`.
    #[wasm_bindgen(js_name = pageUserUnit)]
    pub fn page_user_unit(&self, index: usize) -> Result<f64, JsError> {
        self.accessors.page_number("pageUserUnit", index, || {
            page_access::with_page(&self.document, index, |page| {
                self.document.page_user_unit(page).map_err(failure)
            })
        })
    }

    /// The page's effective `/Rotate`, in degrees clockwise (0, 90, 180 or 270).
    #[wasm_bindgen(js_name = pageRotation)]
    pub fn page_rotation(&self, index: usize) -> Result<f64, JsError> {
        self.accessors.page_number("pageRotation", index, || {
            page_access::with_page(&self.document, index, |page| Ok(page.rotate as f64))
        })
    }

    /// The file offset of a stream object's payload, when all bytes are in the file.
    #[wasm_bindgen(js_name = streamPayloadOffset)]
    pub fn stream_payload_offset(&self, number: u32) -> Result<Option<f64>, JsError> {
        self.document
            .get_object(pdf2::ObjectId::new(number, 0))
            .map_err(failure)?;
        Ok(self
            .document
            .stream_payload_offset(number)
            .map(|offset| offset as f64))
    }

    /// The document's page labels, one string per page; empty when the
    /// document has no `/PageLabels` tree.
    #[wasm_bindgen(js_name = pageLabels)]
    pub fn page_labels(&self) -> Result<Vec<String>, JsError> {
        self.cached_page_labels()
            .map(|labels| labels.as_ref().clone())
    }

    /// The page label of one page, or undefined when the page has none.
    #[wasm_bindgen(js_name = pageLabel)]
    pub fn page_label(&self, index: usize) -> Result<Option<String>, JsError> {
        self.document.page_label(index).map_err(failure)
    }

    /// Extracted text of a page.
    #[wasm_bindgen(js_name = text)]
    pub fn text(&self, index: usize) -> Result<String, JsError> {
        if let Some((cached, text)) = self.text.borrow().as_ref()
            && *cached == index
        {
            return Ok((**text).clone());
        }
        let text = page_access::with_page(&self.document, index, |page| {
            self.document.extract_text(page).map_err(failure)
        })?;
        *self.text.borrow_mut() = Some((index, Rc::new(text.clone())));
        Ok(text)
    }

    /// The page's lines as page-space boxes, four numbers per span in reading
    /// order: `[x0, y0, x1, y1, …]`.
    ///
    /// A `Float64Array` rather than a JavaScript type of its own: the text layer
    /// over the canvas wants numbers, and the engine costs kilobytes in the wasm
    /// bundle. `spanTexts(index)` returns the parallel strings.
    #[wasm_bindgen(js_name = spans)]
    pub fn spans(&self, index: usize) -> Result<Vec<f64>, JsError> {
        let spans = self.spans_of(index)?;
        let mut out = Vec::with_capacity(spans.len() * 4);
        for span in spans.iter() {
            let bounds = span.bounds;
            out.push(bounds.x0);
            out.push(bounds.y0);
            out.push(bounds.x1);
            out.push(bounds.y1);
        }
        Ok(out)
    }

    /// The page's span texts, parallel to `spans(index)`.
    #[wasm_bindgen(js_name = spanTexts)]
    pub fn span_texts(&self, index: usize) -> Result<Vec<String>, JsError> {
        Ok(self
            .spans_of(index)?
            .iter()
            .map(|span| span.text.clone())
            .collect())
    }

    /// The page's painted glyphs as page-space numbers, four per glyph in
    /// painting order: `[x, y, advance, size, …]`.
    ///
    /// The text layer over the canvas is built from these: the renderer paints
    /// the page, so only it knows where each glyph landed and how far the pen
    /// moved -- the extractor falls back to 500/1000 em when a font states no
    /// `/Widths`, which is a quarter too narrow on exactly the base-14 pages.
    /// `glyphTexts(index)` returns the parallel characters, empty for a code the
    /// font's encoding cannot name.
    #[wasm_bindgen(js_name = glyphs)]
    pub fn glyphs(&self, index: usize) -> Result<js_sys::Float64Array, JsError> {
        let glyphs = self.glyphs_of(index)?;
        let length =
            u32::try_from(glyphs.numbers.len()).map_err(|_| JsError::new("array too large"))?;
        let out = js_sys::Float64Array::new_with_length(length);
        out.copy_from(&glyphs.numbers);
        Ok(out)
    }

    /// The page's glyph characters, parallel to `glyphs(index)`.
    #[wasm_bindgen(js_name = glyphTexts)]
    pub fn glyph_texts(&self, index: usize) -> Result<Vec<String>, JsError> {
        Ok(self.glyphs_of(index)?.texts.clone())
    }

    /// Every match's own rectangle and character offsets: `[x0, y0, x1, y1,
    /// start, end, …]`, six numbers per match, in the same order as `search`.
    ///
    /// `search` gives each hit's *line*; this gives the rectangle of the matched
    /// characters, which is what a mark wants when the document's advances are the
    /// ones on the page. The offsets are character indices into the line's text.
    #[wasm_bindgen(js_name = searchMatches)]
    pub fn search_matches(&self, needle: &str) -> Result<Vec<f64>, JsError> {
        let pages = self.search_matches_of(needle)?;
        let total: usize = pages.iter().map(|page| page.matches.len()).sum();
        let mut out = Vec::with_capacity(total * 6);
        for page in pages.iter() {
            for hit in &page.matches {
                out.push(hit.bounds.x0);
                out.push(hit.bounds.y0);
                out.push(hit.bounds.x1);
                out.push(hit.bounds.y1);
                out.push(hit.start as f64);
                out.push(hit.end as f64);
            }
        }
        Ok(out)
    }

    /// Every search hit in the document as `[page, x0, y0, x1, y1, …]`, four box
    /// numbers after each page index, case-insensitively.
    ///
    /// `searchTexts(needle)` returns the matched strings in the same order.
    #[wasm_bindgen(js_name = search)]
    pub fn search(&self, needle: &str) -> Result<Vec<f64>, JsError> {
        let pages = self.search_of(needle)?;
        let total: usize = pages.iter().map(|page| page.hits.len()).sum();
        let mut out = Vec::with_capacity(total * 5);
        for hits in pages.iter() {
            let page = hits.page as f64;
            for hit in &hits.hits {
                out.push(page);
                out.push(hit.bounds.x0);
                out.push(hit.bounds.y0);
                out.push(hit.bounds.x1);
                out.push(hit.bounds.y1);
            }
        }
        Ok(out)
    }

    /// The matched strings, parallel to `search(needle)`.
    #[wasm_bindgen(js_name = searchTexts)]
    pub fn search_texts(&self, needle: &str) -> Result<Vec<String>, JsError> {
        let pages = self.search_of(needle)?;
        let total: usize = pages.iter().map(|page| page.hits.len()).sum();
        let mut out = Vec::with_capacity(total);
        for hits in pages.iter() {
            for hit in &hits.hits {
                out.push(hit.text.clone());
            }
        }
        Ok(out)
    }

    fn search_of(&self, needle: &str) -> Result<Rc<Vec<pdf2::PageHits>>, JsError> {
        if let Some((cached, pages)) = self.search.borrow().as_ref()
            && cached == needle
        {
            return Ok(Rc::clone(pages));
        }
        let pages = Rc::new(self.document.search(needle).map_err(failure)?);
        *self.search.borrow_mut() = Some((needle.to_owned(), Rc::clone(&pages)));
        Ok(pages)
    }

    pub(crate) fn search_matches_of(
        &self,
        needle: &str,
    ) -> Result<Rc<Vec<pdf2::PageMatches>>, JsError> {
        if let Some((cached, pages)) = self.search_matches.borrow().as_ref()
            && cached == needle
        {
            return Ok(Rc::clone(pages));
        }
        let pages = Rc::new(self.document.search_matches(needle).map_err(failure)?);
        *self.search_matches.borrow_mut() = Some((needle.to_owned(), Rc::clone(&pages)));
        Ok(pages)
    }

    /// The painted glyphs of one page, at the render scale of `1.0` points,
    /// extracted once and reused by both accessors.
    ///
    /// The trace goes through the image cache: the demo paints the page and
    /// then asks for the glyphs, and tracing page 150 of the CUDA guide was
    /// 875 ms with no cache — the same image inflation as painting it.
    fn glyphs_of(&self, index: usize) -> Result<Rc<PageGlyphs>, JsError> {
        if let Some(cached) = self.glyphs.borrow().get(&index) {
            return Ok(Rc::clone(cached));
        }
        let traced = render_page_number_traced_cached(
            &self.document,
            index,
            &RenderOptions::default(),
            &self.cache,
        )
        .map_err(failure)?;
        let mut numbers = Vec::with_capacity(traced.glyphs.len() * 4);
        let mut texts = Vec::with_capacity(traced.glyphs.len());
        for glyph in traced.glyphs {
            numbers.push(glyph.x);
            numbers.push(glyph.y);
            numbers.push(glyph.advance);
            numbers.push(glyph.size);
            texts.push(glyph.text);
        }
        let entry = Rc::new(PageGlyphs { numbers, texts });
        crate::glyph_cache::retain(&mut self.glyphs.borrow_mut(), index, Rc::clone(&entry));
        Ok(entry)
    }

    fn spans_of(&self, index: usize) -> Result<Rc<Vec<pdf2::TextSpan>>, JsError> {
        if let Some((cached, spans)) = self.spans.borrow().as_ref()
            && *cached == index
        {
            return Ok(Rc::clone(spans));
        }
        let spans = Rc::new(page_access::with_page(&self.document, index, |page| {
            self.document.spans(page).map_err(failure)
        })?);
        *self.spans.borrow_mut() = Some((index, Rc::clone(&spans)));
        Ok(spans)
    }

    /// Resolve a URI fragment destination as `{page, kind}` or `null`.
    #[wasm_bindgen(js_name = fragmentDestination)]
    pub fn fragment_destination(&self, uri: &str) -> Result<JsValue, JsError> {
        let destination = self.document.fragment_destination(uri).map_err(failure)?;
        let Some(destination) = destination else {
            return Ok(JsValue::NULL);
        };
        let object = js_sys::Object::new();
        let page = destination
            .page
            .map_or(JsValue::NULL, |index| JsValue::from_f64((index + 1) as f64));
        let _ = js_sys::Reflect::set(&object, &JsValue::from_str("page"), &page);
        let kind = match destination.kind {
            pdf2::DestinationKind::Fit => "fit",
            pdf2::DestinationKind::FitHorizontally => "fitHorizontally",
            pdf2::DestinationKind::FitVertically => "fitVertically",
            pdf2::DestinationKind::FitRectangle => "fitRectangle",
            pdf2::DestinationKind::Xyz => "xyz",
            pdf2::DestinationKind::Unknown => "unknown",
        };
        set_optional(&object, "kind", Some(kind));
        Ok(object.into())
    }

    /// The first object's linearization dictionary as an object, or `null`.
    #[wasm_bindgen(js_name = linearization)]
    pub fn linearization(&self) -> Result<JsValue, JsError> {
        let linearization = self.document.linearization().map_err(failure)?;
        let Some(info) = linearization else {
            return Ok(JsValue::NULL);
        };
        let object = js_sys::Object::new();
        let number = |value: Option<u64>| {
            value.map_or(JsValue::NULL, |value| JsValue::from_f64(value as f64))
        };
        let _ = js_sys::Reflect::set(
            &object,
            &JsValue::from_str("version"),
            &JsValue::from_f64(info.version as f64),
        );
        for (key, value) in [
            ("fileLength", number(info.file_length)),
            (
                "firstPageObject",
                number(info.first_page_object.map(u64::from)),
            ),
            ("firstPageEnd", number(info.first_page_end)),
            ("pageCount", number(info.page_count.map(u64::from))),
            ("mainXrefOffset", number(info.main_xref_offset)),
        ] {
            let _ = js_sys::Reflect::set(&object, &JsValue::from_str(key), &value);
        }
        Ok(object.into())
    }

    /// The `/Opt` options of a named form field as `{export, display}` objects,
    /// or `null` when no field has that name.
    #[wasm_bindgen(js_name = fieldChoices)]
    pub fn field_choices(&self, name: &str) -> Result<JsValue, JsError> {
        self.accessors.field(name, || {
            let Some(field) = pdf2::field(&self.document, name).map_err(failure)? else {
                return Ok(JsValue::NULL);
            };
            let choices = field.choices(&self.document).map_err(failure)?;
            let array = js_sys::Array::new();
            for choice in choices {
                let object = js_sys::Object::new();
                set_optional(&object, "export", Some(&choice.export));
                set_optional(&object, "display", Some(&choice.display));
                array.push(&object);
            }
            Ok(array.into())
        })
    }

    /// Every AcroForm field as an object with name, kind, value, default,
    /// flags and widget rectangles. Choice fields also carry `values`, an array
    /// of every selected option (multi-select included). Button fields carry
    /// `states`, the `/AP /N` state names (empty for a push button).
    #[wasm_bindgen(js_name = formFields)]
    pub fn form_fields(&self) -> Result<JsValue, JsError> {
        self.accessors
            .document("formFields", || form_fields::fields(&self.document))
    }

    /// Whether the document has at least one AcroForm field.
    #[wasm_bindgen(js_name = hasForms)]
    pub fn has_forms(&self) -> Result<bool, JsError> {
        self.document.has_form_fields().map_err(failure)
    }

    /// The measurement dictionaries on a page and its annotations.
    #[wasm_bindgen(js_name = measurements)]
    pub fn measurements(&self, index: usize) -> Result<JsValue, JsError> {
        self.accessors.page("measurements", index, || {
            let entries = self.document.measurements(index).map_err(failure)?;
            let array = js_sys::Array::new();
            for entry in entries {
                array.push(&crate::editing::annotation_measure::measurement_value(
                    &entry,
                ));
            }
            Ok(array.into())
        })
    }

    /// One page's `/PieceInfo` application entries as objects.
    #[wasm_bindgen(js_name = pagePieceInfo)]
    pub fn page_piece_info(&self, index: usize) -> Result<JsValue, JsError> {
        self.accessors.page("pagePieceInfo", index, || {
            let entries = self.document.page_piece_info(index).map_err(failure)?;
            let array = js_sys::Array::new();
            for piece in entries {
                let object = js_sys::Object::new();
                set_optional(&object, "application", Some(&piece.application));
                let modified = piece
                    .last_modified
                    .as_ref()
                    .map(|date| date.format())
                    .unwrap_or_default();
                set_optional(
                    &object,
                    "lastModified",
                    if modified.is_empty() {
                        None
                    } else {
                        Some(&modified)
                    },
                );
                set_optional(&object, "privateType", piece.private_type.as_deref());
                array.push(&object);
            }
            Ok(array.into())
        })
    }

    /// Whether the document has any annotations.
    #[wasm_bindgen(js_name = hasAnnotations)]
    pub fn has_annotations(&self) -> Result<bool, JsError> {
        self.document
            .annotations()
            .map(|annotations| !annotations.is_empty())
            .map_err(failure)
    }

    /// The page's annotations as objects with subtype, rect, contents and flags.
    #[wasm_bindgen(js_name = annotations)]
    pub fn annotations(&self, index: usize) -> Result<JsValue, JsError> {
        self.accessors.page("annotations", index, || {
            let annotations = page_access::with_page(&self.document, index, |page| {
                self.document.annotations_on(page).map_err(failure)
            })?;
            let array = js_sys::Array::new();
            for annotation in annotations {
                let object = js_sys::Object::new();
                set_optional(&object, "subtype", Some(&annotation.subtype));
                let rect = js_sys::Array::new();
                for value in [
                    annotation.rect.x0,
                    annotation.rect.y0,
                    annotation.rect.x1,
                    annotation.rect.y1,
                ] {
                    rect.push(&JsValue::from_f64(value));
                }
                let _ = js_sys::Reflect::set(&object, &JsValue::from_str("rect"), &rect);
                set_optional(&object, "contents", annotation.contents.as_deref());
                let flags = JsValue::from_f64(annotation.flags as f64);
                let _ = js_sys::Reflect::set(&object, &JsValue::from_str("flags"), &flags);
                array.push(&object);
            }
            Ok(array.into())
        })
    }

    /// Whether the catalog carries an XMP `/Metadata` stream.
    #[wasm_bindgen(js_name = hasMetadata)]
    pub fn has_metadata(&self) -> Result<bool, JsError> {
        self.document.has_metadata().map_err(failure)
    }

    /// The XMP metadata packet as text, when the document has one.
    #[wasm_bindgen(js_name = metadata)]
    pub fn metadata(&self) -> Option<String> {
        self.accessors.metadata(|| {
            self.document
                .metadata()
                .ok()
                .flatten()
                .map(|bytes| match String::from_utf8(bytes) {
                    Ok(text) => text,
                    Err(error) => String::from_utf8_lossy(error.as_bytes()).into_owned(),
                })
        })
    }

    /// Whether the document has any named destinations.
    #[wasm_bindgen(js_name = hasNamedDestinations)]
    pub fn has_named_destinations(&self) -> Result<bool, JsError> {
        self.document.has_named_destinations().map_err(failure)
    }

    /// The document's named destinations as objects with name, page, kind and view.
    #[wasm_bindgen(js_name = namedDestinations)]
    pub fn named_destinations(&self) -> Result<JsValue, JsError> {
        self.accessors.document("namedDestinations", || {
            let entries = self.document.named_destinations_detail().map_err(failure)?;
            let array = js_sys::Array::new();
            for entry in entries {
                let object = js_sys::Object::new();
                set_optional(&object, "name", Some(&entry.name));
                let page = entry
                    .destination
                    .page
                    .map_or(JsValue::NULL, |page| JsValue::from_f64((page + 1) as f64));
                let _ = js_sys::Reflect::set(&object, &JsValue::from_str("page"), &page);
                let kind = match entry.destination.kind {
                    pdf2::DestinationKind::Fit => "fit",
                    pdf2::DestinationKind::FitHorizontally => "fitHorizontally",
                    pdf2::DestinationKind::FitVertically => "fitVertically",
                    pdf2::DestinationKind::FitRectangle => "fitRectangle",
                    pdf2::DestinationKind::Xyz => "xyz",
                    pdf2::DestinationKind::Unknown => "unknown",
                };
                let _ = js_sys::Reflect::set(
                    &object,
                    &JsValue::from_str("kind"),
                    &JsValue::from_str(kind),
                );
                action_value::set_view_field(&object, Some(&entry.view));
                array.push(&object);
            }
            Ok(array.into())
        })
    }

    /// The catalog `/Requirements` entries as objects.
    #[wasm_bindgen(js_name = requirements)]
    pub fn requirements(&self) -> Result<JsValue, JsError> {
        self.accessors.document("requirements", || {
            let entries = self.document.requirements().map_err(failure)?;
            let array = js_sys::Array::new();
            for entry in entries {
                let object = js_sys::Object::new();
                set_optional(
                    &object,
                    "requirementType",
                    entry.requirement_type.as_deref(),
                );
                set_optional(&object, "subtype", Some(&entry.subtype));
                set_optional(&object, "version", entry.version.as_deref());
                set_optional(&object, "info", entry.info.as_deref());
                array.push(&object);
            }
            Ok(array.into())
        })
    }

    /// The trailer `/Info` fields as an object, or `null` when absent.
    #[wasm_bindgen(js_name = infoFields)]
    pub fn info_fields(&self) -> Result<JsValue, JsError> {
        self.accessors.document("infoFields", || {
            let fields = self.document.info_fields().map_err(failure)?;
            let Some(fields) = fields else {
                return Ok(JsValue::NULL);
            };
            let extras = self.document.info_extras().map_err(failure)?;
            let object = js_sys::Object::new();
            for (key, value) in [
                ("title", fields.title.as_deref()),
                ("author", fields.author.as_deref()),
                ("subject", fields.subject.as_deref()),
                ("keywords", fields.keywords.as_deref()),
                ("creator", fields.creator.as_deref()),
                ("producer", fields.producer.as_deref()),
                ("creationDate", fields.creation_date.as_deref()),
                ("modificationDate", fields.modification_date.as_deref()),
            ] {
                set_optional(&object, key, value);
            }
            crate::info_extras::set_info_extras(&object, extras.as_ref());
            Ok(object.into())
        })
    }

    /// Whether the document has at least one embedded file.
    #[wasm_bindgen(js_name = hasAttachments)]
    pub fn has_attachments(&self) -> Result<bool, JsError> {
        self.document.has_attachments().map_err(failure)
    }

    /// The document's embedded files as objects with name, filename and description.
    #[wasm_bindgen(js_name = attachments)]
    pub fn attachments(&self) -> Result<JsValue, JsError> {
        self.accessors.document("attachments", || {
            let files = self.document.embedded_files().map_err(failure)?;
            let array = js_sys::Array::new();
            for file in files {
                let object = js_sys::Object::new();
                set_optional(&object, "name", Some(&file.name));
                set_optional(&object, "filename", file.filename.as_deref());
                set_optional(&object, "description", file.description.as_deref());
                let id = format!("{} {}", file.id.number, file.id.generation);
                set_optional(&object, "id", Some(&id));
                array.push(&object);
            }
            Ok(array.into())
        })
    }

    /// Decoded bytes of a named embedded file as a Uint8Array.
    #[wasm_bindgen(js_name = attachmentData)]
    pub fn attachment_data(&self, name: &str) -> Result<JsValue, JsError> {
        let files = self.document.embedded_files().map_err(failure)?;
        let Some(file) = files.iter().find(|file| file.name == name) else {
            return Err(JsError::new(&format!("no attachment named `{name}`")));
        };
        let data = self.document.embedded_file_data(file).map_err(failure)?;
        Ok(u8_array(data.as_slice())?.into())
    }

    /// Whether the document declares any associated files.
    #[wasm_bindgen(js_name = hasAssociatedFiles)]
    pub fn has_associated_files(&self) -> Result<bool, JsError> {
        self.document
            .associated_files()
            .map(|files| !files.is_empty())
            .map_err(failure)
    }

    /// Associated files from catalog and page `/AF` arrays as objects.
    #[wasm_bindgen(js_name = associatedFiles)]
    pub fn associated_files(&self) -> Result<JsValue, JsError> {
        self.accessors.document("associatedFiles", || {
            let files = self.document.associated_files().map_err(failure)?;
            let array = js_sys::Array::new();
            for (page, file) in files {
                let object = js_sys::Object::new();
                let page =
                    page.map_or(JsValue::NULL, |index| JsValue::from_f64((index + 1) as f64));
                let _ = js_sys::Reflect::set(&object, &JsValue::from_str("page"), &page);
                set_optional(&object, "filename", file.filename.as_deref());
                set_optional(&object, "description", file.description.as_deref());
                set_optional(&object, "relationship", file.relationship.as_deref());
                let stream = file.stream.map_or(JsValue::NULL, |id| {
                    JsValue::from_str(&format!("{} {}", id.number, id.generation))
                });
                let _ = js_sys::Reflect::set(&object, &JsValue::from_str("stream"), &stream);
                array.push(&object);
            }
            Ok(array.into())
        })
    }

    /// Decoded bytes of one associated file as a Uint8Array.
    #[wasm_bindgen(js_name = associatedFileData)]
    pub fn associated_file_data(&self, index: usize) -> Result<JsValue, JsError> {
        let files = self.document.associated_files().map_err(failure)?;
        let Some((_, file)) = files.get(index) else {
            return Err(JsError::new(&format!(
                "no associated file at index {index}"
            )));
        };
        let data = self.document.associated_file_data(file).map_err(failure)?;
        Ok(u8_array(data.as_slice())?.into())
    }

    /// The document outline (bookmark tree) as an array of objects.
    #[wasm_bindgen(js_name = outlines)]
    pub fn outlines(&self) -> Result<JsValue, JsError> {
        self.accessors.document("outlines", || {
            outlines::outline_tree(&self.document).map_err(failure)
        })
    }

    /// Whether the document has at least one top-level outline item.
    #[wasm_bindgen(js_name = hasOutlines)]
    pub fn has_outlines(&self) -> Result<bool, JsError> {
        self.document.has_outlines().map_err(failure)
    }

    /// Whether the document has any link annotations.
    #[wasm_bindgen(js_name = hasLinks)]
    pub fn has_links(&self) -> Result<bool, JsError> {
        self.document.has_links().map_err(failure)
    }

    /// The link annotations on a page as objects.
    ///
    /// Each object has `rect`, `contents`, and an action described by
    /// `action` plus `target`: `"uri"` (target the URI), `"goto"` (1-based
    /// `page` and `kind`), `"gotor"` (`file`, 1-based `page` or `name`, `kind`,
    /// `newWindow`), `"launch"` (`file`), `"thread"` (`file`, `thread`),
    /// `"hide"` (`fields`, `hidden`), `"named"` (`name`) or `"other"` (the
    /// reason). See the README's actions section for the exact fields.
    #[wasm_bindgen(js_name = links)]
    pub fn links(&self, index: usize) -> Result<JsValue, JsError> {
        self.accessors.page("links", index, || {
            let links = page_access::with_page(&self.document, index, |page| {
                self.document
                    .link_details_with_views_on(page)
                    .map_err(failure)
            })?;
            Ok(crate::link_values::links_value(links))
        })
    }

    /// The page's `/GEO` measure dictionary as an object, or `null`.
    #[wasm_bindgen(js_name = geospatial)]
    pub fn geospatial(&self, index: usize) -> Result<JsValue, JsError> {
        self.accessors.page("geospatial", index, || {
            let geo = self.document.geospatial(index).map_err(failure)?;
            Ok(geo.as_ref().map_or(
                JsValue::NULL,
                crate::editing::annotation_measure::geospatial_value,
            ))
        })
    }

    /// The catalog `/OpenAction` as an object, or `null` when absent.
    ///
    /// Uses the same `action`/`target` shape as `links(index)`, including
    /// `"gotor"`, `"launch"`, `"thread"`, `"hide"` and `"named"` actions with
    /// the structured fields documented on `links(index)`.
    #[wasm_bindgen(js_name = openAction)]
    pub fn open_action(&self) -> Result<JsValue, JsError> {
        self.accessors.document("openAction", || {
            let action = self.document.open_action_with_next().map_err(failure)?;
            let Some(action) = action else {
                return Ok(JsValue::NULL);
            };
            let view = match &action.action {
                ActionDetail::Action(Action::GoTo(_)) => self
                    .document
                    .open_action_destination_detail()
                    .map_err(failure)?
                    .map(|detail| detail.view),
                ActionDetail::Action(Action::GoToR { .. }) => self
                    .document
                    .open_action_remote_destination_detail()
                    .map_err(failure)?
                    .and_then(|detail| detail.view),
                _ => None,
            };
            let object = js_sys::Object::new();
            action_value::set_action_step_fields(&object, &action);
            action_value::set_view_field(&object, view.as_ref());
            Ok(object.into())
        })
    }

    /// The trailer `/ID` pair as `{ permanent, changing }` hex strings, or `null`.
    #[wasm_bindgen(js_name = documentId)]
    pub fn document_id(&self) -> JsValue {
        self.accessors.document_value("documentId", || {
            let Some(id) = self.document.identifier() else {
                return JsValue::NULL;
            };
            let hex = |bytes: &[u8]| {
                let mut out = String::with_capacity(bytes.len() * 2);
                for byte in bytes {
                    let _ = write!(out, "{byte:02x}");
                }
                out
            };
            let object = js_sys::Object::new();
            let _ = js_sys::Reflect::set(
                &object,
                &JsValue::from_str("permanent"),
                &JsValue::from_str(&hex(&id.permanent)),
            );
            let _ = js_sys::Reflect::set(
                &object,
                &JsValue::from_str("changing"),
                &JsValue::from_str(&hex(&id.changing)),
            );
            object.into()
        })
    }

    /// The `/P` access permissions as an object, or `null` when unencrypted.
    #[wasm_bindgen(js_name = permissions)]
    pub fn permissions(&self) -> JsValue {
        self.accessors.document_value("permissions", || {
            let Some(value) = self.document.permissions() else {
                return JsValue::NULL;
            };
            let object = js_sys::Object::new();
            for (key, mask) in [
                ("print", 4_i64),
                ("modify", 8),
                ("copy", 16),
                ("annotate", 32),
                ("fillForms", 256),
                ("accessibility", 512),
                ("assemble", 1024),
                ("highQualityPrint", 2048),
            ] {
                let allowed = value & mask != 0;
                let _ = js_sys::Reflect::set(
                    &object,
                    &JsValue::from_str(key),
                    &JsValue::from_bool(allowed),
                );
            }
            object.into()
        })
    }

    /// Whether a page requests transparency, per the Annex Q determination.
    #[wasm_bindgen(js_name = pageUsesTransparency)]
    pub fn page_uses_transparency(&self, index: usize) -> Result<bool, JsError> {
        self.document.page_uses_transparency(index).map_err(failure)
    }

    /// Whether the catalog declares any developer extensions.
    #[wasm_bindgen(js_name = hasExtensions)]
    pub fn has_extensions(&self) -> Result<bool, JsError> {
        self.document
            .extensions()
            .map(|entries| !entries.is_empty())
            .map_err(failure)
    }

    /// Catalog `/Extensions` developer entries as objects.
    #[wasm_bindgen(js_name = extensions)]
    pub fn extensions(&self) -> Result<JsValue, JsError> {
        self.accessors.document("extensions", || {
            let entries = self.document.extensions().map_err(failure)?;
            let array = js_sys::Array::new();
            for entry in entries {
                let object = js_sys::Object::new();
                set_optional(&object, "developer", Some(&entry.developer));
                set_optional(&object, "baseVersion", entry.base_version.as_deref());
                let level = entry
                    .extension_level
                    .map_or(JsValue::NULL, |value| JsValue::from_f64(value as f64));
                let _ = js_sys::Reflect::set(&object, &JsValue::from_str("extensionLevel"), &level);
                array.push(&object);
            }
            Ok(array.into())
        })
    }

    /// Decoded `/DestOutputProfile` bytes of an output intent, or `null`.
    #[wasm_bindgen(js_name = outputIntentProfile)]
    pub fn output_intent_profile(&self, index: usize) -> Result<JsValue, JsError> {
        let intents = self.document.output_intents().map_err(failure)?;
        let Some(intent) = intents.get(index) else {
            return Ok(JsValue::NULL);
        };
        let Some(data) = self
            .document
            .output_intent_profile(intent)
            .map_err(failure)?
        else {
            return Ok(JsValue::NULL);
        };
        Ok(u8_array(data.as_slice())?.into())
    }

    /// Whether the catalog declares any output intents.
    #[wasm_bindgen(js_name = hasOutputIntents)]
    pub fn has_output_intents(&self) -> Result<bool, JsError> {
        self.document
            .output_intents()
            .map(|intents| !intents.is_empty())
            .map_err(failure)
    }

    /// The catalog's output intents as objects, empty when absent.
    #[wasm_bindgen(js_name = outputIntents)]
    pub fn output_intents(&self) -> Result<JsValue, JsError> {
        self.accessors.document("outputIntents", || {
            let intents = self.document.output_intents().map_err(failure)?;
            let array = js_sys::Array::new();
            for intent in intents {
                let object = js_sys::Object::new();
                set_optional(&object, "subtype", Some(&intent.subtype));
                set_optional(
                    &object,
                    "outputConditionIdentifier",
                    intent.output_condition_identifier.as_deref(),
                );
                set_optional(
                    &object,
                    "outputCondition",
                    intent.output_condition.as_deref(),
                );
                set_optional(&object, "registryName", intent.registry_name.as_deref());
                set_optional(&object, "info", intent.info.as_deref());
                array.push(&object);
            }
            Ok(array.into())
        })
    }

    /// Whether `/MarkInfo /Marked` declares the document tagged.
    #[wasm_bindgen(js_name = isTagged)]
    pub fn is_tagged(&self) -> Result<bool, JsError> {
        self.document.is_tagged().map_err(failure)
    }

    /// Whether the document carries a tagged structure tree.
    #[wasm_bindgen(js_name = hasStructureTree)]
    pub fn has_structure_tree(&self) -> Result<bool, JsError> {
        self.document
            .structure_tree()
            .map(|tree| tree.is_some())
            .map_err(failure)
    }

    /// The tagged structure tree as nested objects, or `null` if untagged.
    #[wasm_bindgen(js_name = structureTree)]
    pub fn structure_tree(&self) -> Result<JsValue, JsError> {
        self.accessors.document("structureTree", || {
            let tree = self.document.structure_tree().map_err(failure)?;
            Ok(tree.as_ref().map_or(JsValue::NULL, struct_node_value))
        })
    }

    /// Whether the document declares any PDF 2.0 document parts.
    #[wasm_bindgen(js_name = hasDocumentParts)]
    pub fn has_document_parts(&self) -> Result<bool, JsError> {
        self.document
            .document_parts()
            .map(|parts| !parts.is_empty())
            .map_err(failure)
    }

    /// PDF 2.0 document parts as objects with id, parent and children.
    #[wasm_bindgen(js_name = documentParts)]
    pub fn document_parts(&self) -> Result<JsValue, JsError> {
        self.accessors.document("documentParts", || {
            let parts = self.document.document_parts().map_err(failure)?;
            let array = js_sys::Array::new();
            for part in parts {
                let object = js_sys::Object::new();
                let id = part.id.map_or(JsValue::NULL, |id| {
                    JsValue::from_str(&format!("{} {}", id.number, id.generation))
                });
                let parent = part.parent.map_or(JsValue::NULL, |id| {
                    JsValue::from_str(&format!("{} {}", id.number, id.generation))
                });
                let _ = js_sys::Reflect::set(&object, &JsValue::from_str("id"), &id);
                let _ = js_sys::Reflect::set(&object, &JsValue::from_str("parent"), &parent);
                let children = js_sys::Array::new();
                for child in part.children {
                    children.push(&JsValue::from_str(&format!(
                        "{} {}",
                        child.number, child.generation
                    )));
                }
                let _ = js_sys::Reflect::set(&object, &JsValue::from_str("children"), &children);
                array.push(&object);
            }
            Ok(array.into())
        })
    }

    /// Whether the catalog carries a `/ViewerPreferences` dictionary.
    #[wasm_bindgen(js_name = hasViewerPreferences)]
    pub fn has_viewer_preferences(&self) -> Result<bool, JsError> {
        self.document
            .viewer_preferences()
            .map(|preferences| preferences.is_some())
            .map_err(failure)
    }

    /// The catalog's viewer preferences as an object, or `null` when absent.
    #[wasm_bindgen(js_name = viewerPreferences)]
    pub fn viewer_preferences(&self) -> Result<JsValue, JsError> {
        self.accessors.document("viewerPreferences", || {
            let preferences = self.document.viewer_preferences().map_err(failure)?;
            let Some(preferences) = preferences else {
                return Ok(JsValue::NULL);
            };
            let print = self
                .document
                .viewer_print_preferences()
                .map_err(failure)?
                .unwrap_or_default();
            let object = js_sys::Object::new();
            for (key, value) in [
                ("hideToolbar", preferences.hide_toolbar),
                ("hideMenubar", preferences.hide_menubar),
                ("hideWindowUI", preferences.hide_window_ui),
                ("fitWindow", preferences.fit_window),
                ("centerWindow", preferences.center_window),
                ("displayDocTitle", preferences.display_doc_title),
                ("directionRightToLeft", preferences.direction_right_to_left),
                ("printScalingNone", preferences.print_scaling_none),
                ("pickTrayByPdfSize", preferences.pick_tray_by_pdf_size),
            ] {
                let _ = js_sys::Reflect::set(
                    &object,
                    &JsValue::from_str(key),
                    &JsValue::from_bool(value),
                );
            }
            set_optional(
                &object,
                "nonFullScreenPageMode",
                preferences.non_full_screen_page_mode.as_deref(),
            );
            set_optional(&object, "duplex", preferences.duplex.as_deref());
            let ranges = js_sys::Array::new();
            for (first, last) in &print.print_page_range {
                let pair = js_sys::Array::new();
                pair.push(&JsValue::from_f64(*first as f64));
                pair.push(&JsValue::from_f64(*last as f64));
                ranges.push(&pair);
            }
            let _ = js_sys::Reflect::set(&object, &JsValue::from_str("printPageRange"), &ranges);
            let copies = print
                .num_copies
                .map_or(JsValue::NULL, |copies| JsValue::from_f64(copies as f64));
            let _ = js_sys::Reflect::set(&object, &JsValue::from_str("numCopies"), &copies);
            let enforce = js_sys::Array::new();
            for key in &print.enforce {
                enforce.push(&JsValue::from_str(key));
            }
            let _ = js_sys::Reflect::set(&object, &JsValue::from_str("enforce"), &enforce);
            let boundaries = self
                .document
                .viewer_boundary_preferences()
                .map_err(failure)?
                .unwrap_or_default();
            set_optional(&object, "viewArea", boundaries.view_area.as_deref());
            set_optional(&object, "viewClip", boundaries.view_clip.as_deref());
            set_optional(&object, "printArea", boundaries.print_area.as_deref());
            set_optional(&object, "printClip", boundaries.print_clip.as_deref());
            Ok(object.into())
        })
    }

    /// Render a page to RGBA8 pixels at `scale` device pixels per point.
    ///
    /// The result is a `Uint8ClampedArray` of `width * height * 4` bytes, ready
    /// for `ImageData` or a manual canvas `putImageData`.
    #[wasm_bindgen(js_name = renderPage)]
    pub fn render_page(&self, index: usize, scale: f64) -> Result<Uint8ClampedArray, JsError> {
        let rendered = self.render(index, scale)?;
        u8_clamped_array(rendered.canvas.pixels())
    }

    /// Render a page to RGBA8 pixels with opt-in Catmull-Rom image magnification.
    ///
    /// Existing `renderPage` behavior is unchanged; this separate entry point
    /// leaves its JavaScript signature untouched.
    #[wasm_bindgen(js_name = renderPageBicubic)]
    pub fn render_page_bicubic(
        &self,
        index: usize,
        scale: f64,
    ) -> Result<Uint8ClampedArray, JsError> {
        let rendered = self.render_with_interpolation(index, scale, ImageInterpolation::Bicubic)?;
        u8_clamped_array(rendered.canvas.pixels())
    }

    /// Render a page straight onto a canvas, resizing it to the page.
    ///
    /// Returns the report of what this renderer could not draw, as JSON: an
    /// object of `"reason": count`, empty when everything was drawn. A page
    /// that is blank because its font is unsupported says so here instead of
    /// looking broken.
    #[wasm_bindgen(js_name = renderPageToCanvas)]
    pub fn render_page_to_canvas(
        &self,
        index: usize,
        scale: f64,
        canvas: HtmlCanvasElement,
    ) -> Result<String, JsError> {
        let rendered = self.render(index, scale)?;
        layers::paint_canvas(&canvas, &rendered)
    }

    fn render(&self, index: usize, scale: f64) -> Result<pdf2_render::RenderedPage, JsError> {
        render_page_number_cached(
            &self.document,
            index,
            &RenderOptions {
                scale,
                ..RenderOptions::default()
            },
            &self.cache,
        )
        .map_err(failure)
    }

    fn render_with_interpolation(
        &self,
        index: usize,
        scale: f64,
        image_interpolation: ImageInterpolation,
    ) -> Result<pdf2_render::RenderedPage, JsError> {
        render_page_number_cached_with_interpolation(
            &self.document,
            index,
            &RenderOptions {
                scale,
                ..RenderOptions::default()
            },
            &self.cache,
            image_interpolation,
        )
        .map_err(failure)
    }
}

#[cfg(test)]
mod tests {
    use super::report_json;
    use std::collections::BTreeMap;

    #[test]
    fn report_json_escapes_control_characters() {
        let mut unsupported = BTreeMap::new();
        unsupported.insert(
            "\u{1}\u{2}\u{8}\u{b}\u{c}\u{e}\u{1f}\u{7f} \"\\\n\r\t".to_string(),
            2,
        );
        unsupported.insert("plain".to_string(), 1);
        let report = pdf2_render::Report {
            unsupported,
            painted: 0,
        };
        assert_eq!(
            report_json(&report),
            r#"{"\u0001\u0002\b\u000b\f\u000e\u001f\u007f \"\\\n\r\t":2,"plain":1}"#
        );
    }

    #[test]
    fn report_json_empty_report_is_an_empty_object() {
        assert_eq!(report_json(&pdf2_render::Report::default()), "{}");
    }
}

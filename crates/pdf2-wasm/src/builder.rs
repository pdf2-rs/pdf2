//! Creating new PDF 2.0 documents from the browser.
//!
//! [`PdfBuilder`] wraps [`pdf2::DocumentBuilder`]: pages are appended with
//! [`PdfBuilder::add_page`], Info and XMP metadata are collected on the
//! builder, and [`PdfBuilder::save`] or [`PdfBuilder::save_linearized`] return
//! the complete PDF 2.0 file as a `Uint8Array`. Open those bytes with
//! [`PdfDocument`](crate::PdfDocument) to render, inspect or edit the result.

use pdf2::{DocumentBuilder, DocumentInfo, PdfDate, Rect, TextLine};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

use crate::editing::{authoring::content_bytes, failure, info_field};
use crate::error::failure_with_message;

mod authoring;
pub(crate) mod authoring_extra;
mod authoring_extra2;
mod authoring_pdf2;
mod authoring_wave9;
mod encryption;
mod image_page;
mod info_extras;
mod thumbnail;
mod wave11;
mod wave25;

/// Default page width in points (US Letter, 8.5 in at 72 points per inch).
pub(crate) const DEFAULT_PAGE_WIDTH: f64 = 612.0;
/// Default page height in points (US Letter, 11 in at 72 points per inch).
pub(crate) const DEFAULT_PAGE_HEIGHT: f64 = 792.0;
/// PDF 2.0's maximum page side: 14 400 units, or 200 inches.
const MAX_PAGE_POINTS: f64 = 14_400.0;
/// The largest XMP packet accepted, matching the reader's limit.
const MAX_XMP_BYTES: usize = 1 << 20;

/// The valid keys of [`PdfBuilder::set_info_fields`].
const INFO_KEYS: [&str; 9] = [
    "title",
    "author",
    "subject",
    "keywords",
    "creator",
    "producer",
    "creationDate",
    "modDate",
    "modificationDate",
];

/// Builds a new PDF 2.0 document in memory.
///
/// ```js
/// import init, { PdfBuilder, open } from "./pdf2_wasm.js";
/// await init();
/// const builder = new PdfBuilder();
/// builder.addPage(612, 792, "BT /F1 24 Tf 72 700 Td (Hello) Tj ET");
/// builder.setTitle("Hello");
/// const doc = open(builder.save());
/// ```
#[wasm_bindgen]
pub struct PdfBuilder {
    builder: DocumentBuilder,
    info: DocumentInfo,
    metadata: Option<Vec<u8>>,
}

/// Measure `text` in points at `size` using the Unicode authoring glyph
/// advances (the same metrics `PdfBuilder.addTextPage` uses for non-WinAnsi
/// text). Non-finite or non-positive sizes throw.
#[wasm_bindgen(js_name = unicodeTextWidth)]
pub fn unicode_text_width(text: &str, size: f64) -> Result<f64, JsError> {
    if !size.is_finite() || size <= 0.0 {
        return Err(JsError::new("text size must be a finite positive number"));
    }
    Ok(pdf2::unicode_text_width(text, size))
}

pub(crate) fn page_dimension(value: Option<f64>, default: f64, name: &str) -> Result<f64, JsError> {
    let value = value.unwrap_or(default);
    if !value.is_finite() || value <= 0.0 {
        return Err(JsError::new(&format!(
            "page {name} must be a finite positive number of points"
        )));
    }
    if value > MAX_PAGE_POINTS {
        return Err(JsError::new(&format!(
            "page {name} {value} exceeds the {MAX_PAGE_POINTS}-point PDF limit"
        )));
    }
    Ok(value)
}

/// Parse a JavaScript array of `{text, x, y, size}` text lines.
pub(crate) fn parse_text_lines(items: JsValue) -> Result<Vec<TextLine>, JsError> {
    let array = items
        .dyn_into::<js_sys::Array>()
        .map_err(|_| JsError::new("text page items must be an array"))?;
    if array.length() > 10_000 {
        return Err(JsError::new("text page has more than 10000 lines"));
    }
    let mut lines = Vec::with_capacity(array.length() as usize);
    for item in array.iter() {
        let object = item
            .dyn_into::<js_sys::Object>()
            .map_err(|_| JsError::new("each text line must be an object"))?;
        let text = js_sys::Reflect::get(&object, &JsValue::from_str("text"))
            .ok()
            .and_then(|value| value.as_string())
            .ok_or_else(|| JsError::new("text line `text` must be a string"))?;
        let number = |name: &str| -> Result<f64, JsError> {
            js_sys::Reflect::get(&object, &JsValue::from_str(name))
                .ok()
                .and_then(|value| value.as_f64())
                .filter(|value| value.is_finite())
                .ok_or_else(|| JsError::new(&format!("text line `{name}` must be a finite number")))
        };
        lines.push(TextLine {
            text,
            x: number("x")?,
            y: number("y")?,
            font_size: number("size")?,
        });
    }
    Ok(lines)
}

fn checked_date(slot: Option<String>, name: &str) -> Result<Option<String>, JsError> {
    if let Some(text) = slot.as_deref() {
        PdfDate::parse(text).map_err(|error| {
            let message = format!("info field `{name}`: {error}");
            failure_with_message(error, message)
        })?;
    }
    Ok(slot)
}

fn metadata_error(bytes: usize) -> JsError {
    JsError::new(&format!(
        "XMP metadata is {bytes} bytes, over the {MAX_XMP_BYTES}-byte limit"
    ))
}

fn overlaid_builder(builder: &PdfBuilder) -> Result<DocumentBuilder, JsError> {
    let mut overlaid = builder.builder.clone();
    if let Some(metadata) = &builder.metadata {
        overlaid.set_metadata(metadata.clone());
    }
    if builder.info != DocumentInfo::default() {
        overlaid.set_info_fields(&builder.info).map_err(failure)?;
    }
    Ok(overlaid)
}

fn metadata_bytes(value: &JsValue) -> Result<Vec<u8>, JsError> {
    if let Some(text) = value.as_string() {
        if text.len() > MAX_XMP_BYTES {
            return Err(metadata_error(text.len()));
        }
        return Ok(text.into_bytes());
    }
    if let Ok(array) = value.clone().dyn_into::<js_sys::Uint8Array>() {
        let length = usize::try_from(array.length()).unwrap_or(usize::MAX);
        if length > MAX_XMP_BYTES {
            return Err(metadata_error(length));
        }
        return Ok(array.to_vec());
    }
    if value.is_undefined() || value.is_null() {
        return Ok(Vec::new());
    }
    Err(JsError::new("metadata must be a string or a Uint8Array"))
}

#[wasm_bindgen]
impl PdfBuilder {
    /// Start a new, empty PDF 2.0 document.
    ///
    /// The catalog's XMP metadata stream carries the crate's default packet
    /// until [`PdfBuilder::set_metadata`] replaces it.
    #[wasm_bindgen(constructor)]
    pub fn new() -> PdfBuilder {
        PdfBuilder {
            builder: DocumentBuilder::new(),
            info: DocumentInfo::default(),
            metadata: None,
        }
    }

    /// Append a page with the given size in points and optional content stream.
    ///
    /// `width` and `height` default to `612` and `792` (US Letter) when
    /// omitted or `null`; both must be finite, positive and at most `14400`
    /// points (PDF 2.0's 200-inch page limit). `content` is a page content
    /// stream as either a UTF-8 string or a `Uint8Array`; omitted, `null` or
    /// empty content leaves a blank page. Every page uses the shared built-in
    /// `/F1` Helvetica font (a standard Type 1 font with `/WinAnsiEncoding`),
    /// so content streams can draw text without declaring their own font.
    ///
    /// Throws a JavaScript error on an invalid dimension or content type, and
    /// leaves the builder unchanged.
    #[wasm_bindgen(js_name = addPage)]
    pub fn add_page(
        &mut self,
        width: Option<f64>,
        height: Option<f64>,
        content: JsValue,
    ) -> Result<(), JsError> {
        let width = page_dimension(width, DEFAULT_PAGE_WIDTH, "width")?;
        let height = page_dimension(height, DEFAULT_PAGE_HEIGHT, "height")?;
        let bytes = if content.is_undefined() || content.is_null() {
            Vec::new()
        } else {
            content_bytes(&content)?
        };
        self.builder
            .add_page(Rect::new(0.0, 0.0, width, height), bytes);
        Ok(())
    }

    /// Append a page carrying Unicode text lines.
    ///
    /// `items` is an array of `{ text, x, y, size }` objects: `text` is a
    /// UTF-8 string, `x` and `y` are points from the lower-left corner with
    /// `y` on the baseline, and `size` is the em size in points. The page uses
    /// generated Type 3 glyph fonts covering the BMP and supplementary planes
    /// (bundled GNU Unifont), so Cyrillic, Chinese, Arabic, Hindi, emoji and
    /// other scripts draw and extract without a caller-supplied font. Every
    /// line is tagged with `/ActualText` to keep extraction in logical order.
    ///
    /// Throws a JavaScript error for a malformed item, non-finite coordinate,
    /// non-positive size, or text over the reader's limit, leaving the
    /// builder unchanged.
    #[wasm_bindgen(js_name = addTextPage)]
    pub fn add_text_page(
        &mut self,
        width: Option<f64>,
        height: Option<f64>,
        items: JsValue,
    ) -> Result<(), JsError> {
        let width = page_dimension(width, DEFAULT_PAGE_WIDTH, "width")?;
        let height = page_dimension(height, DEFAULT_PAGE_HEIGHT, "height")?;
        let lines = parse_text_lines(items)?;
        self.builder
            .add_text_page(Rect::new(0.0, 0.0, width, height), &lines)
            .map_err(failure)?;
        Ok(())
    }

    /// The number of pages appended so far.
    #[wasm_bindgen(js_name = pageCount)]
    pub fn page_count(&self) -> usize {
        self.builder.page_count()
    }

    /// Set or clear several `/Info` dictionary fields in one call.
    ///
    /// `fields` is a plain object whose keys are any of `title`, `author`,
    /// `subject`, `keywords`, `creator`, `producer`, `creationDate` and
    /// `modDate` (`modificationDate` is accepted as an alias). A string sets
    /// the field, `null` clears it and an omitted key keeps its current value.
    /// Dates must be valid PDF date strings (§7.9.4), with or without the
    /// `D:` prefix. Unknown keys, non-string values and invalid dates throw a
    /// JavaScript error and leave the builder unchanged.
    ///
    /// The fields are written to the trailer's `/Info` dictionary when
    /// [`PdfBuilder::save`] runs. PDF 2.0 prefers XMP metadata; use
    /// [`PdfBuilder::set_metadata`] for that.
    #[wasm_bindgen(js_name = setInfoFields)]
    pub fn set_info_fields(&mut self, fields: JsValue) -> Result<(), JsError> {
        let object = fields
            .clone()
            .dyn_into::<js_sys::Object>()
            .map_err(|_| JsError::new("info fields must be an object"))?;
        for key in js_sys::Object::keys(&object).iter() {
            let name = key.as_string().unwrap_or_default();
            if !INFO_KEYS.contains(&name.as_str()) {
                return Err(JsError::new(&format!("unknown info field `{name}`")));
            }
        }
        let mut info = self.info.clone();
        for (key, slot) in [
            ("title", &mut info.title),
            ("author", &mut info.author),
            ("subject", &mut info.subject),
            ("keywords", &mut info.keywords),
            ("creator", &mut info.creator),
            ("producer", &mut info.producer),
        ] {
            if let Some(value) = info_field(&fields, key)? {
                *slot = value;
            }
        }
        if let Some(value) = info_field(&fields, "creationDate")? {
            info.creation_date = checked_date(value, "creationDate")?;
        }
        let mod_date = info_field(&fields, "modDate")?;
        if mod_date.is_none() {
            if let Some(value) = info_field(&fields, "modificationDate")? {
                info.modification_date = checked_date(value, "modificationDate")?;
            }
        } else {
            info.modification_date = checked_date(mod_date.flatten(), "modDate")?;
        }
        self.info = info;
        Ok(())
    }

    /// Set or clear `/Title` in the Info dictionary.
    #[wasm_bindgen(js_name = setTitle)]
    pub fn set_title(&mut self, title: Option<String>) -> Result<(), JsError> {
        self.info.title = title;
        Ok(())
    }

    /// Set or clear `/Author` in the Info dictionary.
    #[wasm_bindgen(js_name = setAuthor)]
    pub fn set_author(&mut self, author: Option<String>) -> Result<(), JsError> {
        self.info.author = author;
        Ok(())
    }

    /// Set or clear `/Subject` in the Info dictionary.
    #[wasm_bindgen(js_name = setSubject)]
    pub fn set_subject(&mut self, subject: Option<String>) -> Result<(), JsError> {
        self.info.subject = subject;
        Ok(())
    }

    /// Set or clear `/Keywords` in the Info dictionary.
    #[wasm_bindgen(js_name = setKeywords)]
    pub fn set_keywords(&mut self, keywords: Option<String>) -> Result<(), JsError> {
        self.info.keywords = keywords;
        Ok(())
    }

    /// Set or clear `/Creator` in the Info dictionary.
    #[wasm_bindgen(js_name = setCreator)]
    pub fn set_creator(&mut self, creator: Option<String>) -> Result<(), JsError> {
        self.info.creator = creator;
        Ok(())
    }

    /// Set or clear `/Producer` in the Info dictionary.
    #[wasm_bindgen(js_name = setProducer)]
    pub fn set_producer(&mut self, producer: Option<String>) -> Result<(), JsError> {
        self.info.producer = producer;
        Ok(())
    }

    /// Set or clear `/CreationDate` from a PDF date string (`D:YYYYMMDDHHmmSSOHH'mm'`).
    ///
    /// Throws a JavaScript error when `date` is not a valid PDF date.
    #[wasm_bindgen(js_name = setCreationDate)]
    pub fn set_creation_date(&mut self, date: Option<String>) -> Result<(), JsError> {
        self.info.creation_date = checked_date(date, "creationDate")?;
        Ok(())
    }

    /// Set or clear `/ModDate` from a PDF date string (`D:YYYYMMDDHHmmSSOHH'mm'`).
    ///
    /// Throws a JavaScript error when `date` is not a valid PDF date.
    #[wasm_bindgen(js_name = setModDate)]
    pub fn set_mod_date(&mut self, date: Option<String>) -> Result<(), JsError> {
        self.info.modification_date = checked_date(date, "modDate")?;
        Ok(())
    }

    /// Replace the catalog's XMP metadata packet with `xmp`.
    ///
    /// `xmp` is a complete XMP packet as a string or `Uint8Array`; it must be
    /// at most 1 MiB. Passing `null` or `undefined` clears the custom packet
    /// so [`PdfBuilder::save`] writes the crate's default XMP packet instead.
    /// Any other value throws a JavaScript error.
    #[wasm_bindgen(js_name = setMetadata)]
    pub fn set_metadata(&mut self, xmp: JsValue) -> Result<(), JsError> {
        if xmp.is_null() || xmp.is_undefined() {
            self.metadata = None;
            return Ok(());
        }
        self.metadata = Some(metadata_bytes(&xmp)?);
        Ok(())
    }

    /// Restore the default XMP metadata packet written into the catalog.
    #[wasm_bindgen(js_name = clearMetadata)]
    pub fn clear_metadata(&mut self) {
        self.metadata = None;
    }

    /// Serialize the document as a PDF 2.0 file.
    ///
    /// Returns the complete file as a `Uint8Array`; the builder stays usable,
    /// so `save()` can be called again or more pages added afterwards. Info
    /// fields, when any are set, are written to the trailer's `/Info`
    /// dictionary.
    #[wasm_bindgen(js_name = save)]
    pub fn save(&self) -> Result<js_sys::Uint8Array, JsError> {
        let builder = overlaid_builder(self)?;
        let bytes = builder.save().map_err(failure)?;
        crate::u8_array(bytes.as_slice())
    }

    /// Serialize the document as a linearized (Annex F) PDF 2.0 file.
    ///
    /// Returns the complete file as a `Uint8Array`, applying the same XMP
    /// metadata and `/Info` overlay as [`PdfBuilder::save`] before writing.
    /// The builder stays usable, so `saveLinearized()` can be called again or
    /// more pages added afterwards.
    ///
    /// Only single-page documents, or multi-page documents whose page-owned
    /// object graphs are fully private, are written. Cross-page shared
    /// objects, document information, outlines, forms, attachments, page
    /// labels, named destinations and other features requiring conditional
    /// hint tables throw a JavaScript error and leave the builder unchanged.
    #[wasm_bindgen(js_name = saveLinearized)]
    pub fn save_linearized(&self) -> Result<js_sys::Uint8Array, JsError> {
        let builder = overlaid_builder(self)?;
        let bytes = builder.save_linearized().map_err(failure)?;
        crate::u8_array(bytes.as_slice())
    }
}

impl Default for PdfBuilder {
    fn default() -> Self {
        Self::new()
    }
}

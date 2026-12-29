//! Editing bindings for [`PdfDocument`](crate::PdfDocument).
//!
//! Each operation re-opens the original bytes, applies one
//! [`pdf2::MutableDocument`] change, and returns the complete incrementally
//! updated PDF as a `Uint8Array`; the receiver stays immutable so an edit
//! cannot corrupt a document another view is still reading. Open the returned
//! bytes in a new `PdfDocument` to chain edits or render the result.

use pdf2::{Document as Pdf2Document, MutableDocument, Rect};
use wasm_bindgen::prelude::*;

use crate::PdfDocument;

use advanced::values::{MAX_ARRAY_ENTRIES, array_len};

pub(crate) use crate::error::failure;

pub(crate) fn info_field(value: &JsValue, key: &str) -> Result<Option<Option<String>>, JsError> {
    let field = js_sys::Reflect::get(value, &JsValue::from_str(key))
        .map_err(|_| JsError::new(&format!("reading info field `{key}`")))?;
    if field.is_undefined() {
        return Ok(None);
    }
    if field.is_null() {
        return Ok(Some(None));
    }
    let text = field
        .as_string()
        .ok_or_else(|| JsError::new(&format!("info field `{key}` must be a string or null")))?;
    Ok(Some(Some(text)))
}

fn rect_arg(rect: &js_sys::Array) -> Result<Rect, JsError> {
    if rect.length() != 4 {
        return Err(JsError::new("rect needs exactly four numbers"));
    }
    let mut values = [0.0; 4];
    for (index, slot) in values.iter_mut().enumerate() {
        *slot = rect
            .get(index as u32)
            .as_f64()
            .filter(|value| value.is_finite())
            .ok_or_else(|| JsError::new("rect needs four finite numbers"))?;
    }
    Ok(Rect::new(values[0], values[1], values[2], values[3]))
}

impl PdfDocument {
    /// Re-open the original bytes and return a mutable overlay to edit.
    pub(crate) fn editable(&self) -> Result<MutableDocument, JsError> {
        let base = Pdf2Document::open_with_password(self.document.base_bytes(), &self.password)
            .map_err(failure)?;
        Ok(MutableDocument::new(base))
    }

    /// Update one `/Info` field while preserving the others.
    fn update_info(
        &self,
        update: impl FnOnce(&mut pdf2::DocumentInfo),
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        let mut info = edit
            .base()
            .info_fields()
            .map_err(failure)?
            .unwrap_or_default();
        update(&mut info);
        edit.set_info_fields(&info).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Save an overlay and copy the appended bytes across the boundary.
    pub(crate) fn saved(edit: &MutableDocument) -> Result<js_sys::Uint8Array, JsError> {
        let bytes = edit.save_incremental().map_err(failure)?;
        crate::u8_array(bytes.as_slice())
    }
}

#[wasm_bindgen]
impl PdfDocument {
    /// Remove a page's /Dur duration and return the updated bytes.
    #[wasm_bindgen(js_name = clearPageDuration)]
    pub fn clear_page_duration(&self, index: usize) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_page_duration(index).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove a page's /Trans dictionary and return the updated bytes.
    #[wasm_bindgen(js_name = clearPageTransition)]
    pub fn clear_page_transition(&self, index: usize) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_page_transition(index).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Point /OpenAction at an existing named destination and return the bytes.
    #[wasm_bindgen(js_name = setOpenActionDestination)]
    pub fn set_open_action_destination(&self, name: String) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_open_action_destination(&name).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove the catalog's /Lang entry and return the updated bytes.
    #[wasm_bindgen(js_name = clearDocumentLanguage)]
    pub fn clear_document_language(&self) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_document_language().map_err(failure)?;
        Self::saved(&edit)
    }

    /// Add a link annotation with a URI action and return the updated bytes.
    #[wasm_bindgen(js_name = addUriLinkAnnotation)]
    pub fn add_uri_link_annotation(
        &self,
        index: usize,
        rect: js_sys::Array,
        uri: String,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.add_uri_link_annotation(index, rect_arg(&rect)?, &uri)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Add a link annotation to a named destination and return the bytes.
    ///
    /// `name` is written as the link's `/Dest` string and must be non-empty;
    /// the destination may be authored before or after the link.
    #[wasm_bindgen(js_name = addNamedDestinationLinkAnnotation)]
    pub fn add_named_destination_link_annotation(
        &self,
        index: usize,
        rect: js_sys::Array,
        name: String,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.add_named_destination_link_annotation(index, rect_arg(&rect)?, &name)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Append a page whose content stream is the UTF-8 `content`, and return
    /// the incrementally updated PDF bytes.
    ///
    /// The new page keeps the document's default page size unless the caller
    /// changes it on the returned bytes with `setPageMediaBox`.
    #[wasm_bindgen(js_name = addPage)]
    pub fn add_page(&self, content: Option<String>) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.add_page(content.unwrap_or_default().into_bytes())
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Fill a text or choice field with `value`, optionally forcing or skipping
    /// appearance regeneration with `need_appearances`, and return the bytes.
    #[wasm_bindgen(js_name = fillText)]
    pub fn fill_text(
        &self,
        field: &str,
        value: &str,
        need_appearances: Option<bool>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_text(field, value, need_appearances)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set a page's `/MediaBox` from `[x0, y0, x1, y1]` and return the bytes.
    #[wasm_bindgen(js_name = setPageMediaBox)]
    pub fn set_page_media_box(
        &self,
        index: usize,
        rect: js_sys::Array,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_page_media_box(index, rect_arg(&rect)?)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set a page's `/CropBox` from `[x0, y0, x1, y1]` and return the bytes.
    #[wasm_bindgen(js_name = setPageCropBox)]
    pub fn set_page_crop_box(
        &self,
        index: usize,
        rect: js_sys::Array,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_page_crop_box(index, rect_arg(&rect)?)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set a page's clockwise rotation in degrees and return the updated bytes.
    #[wasm_bindgen(js_name = setPageRotation)]
    pub fn set_page_rotation(
        &self,
        index: usize,
        degrees: i32,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_page_rotation(index, i64::from(degrees))
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Replace the document's XMP metadata with `xmp` and return the bytes.
    #[wasm_bindgen(js_name = setMetadata)]
    pub fn set_metadata(&self, xmp: &[u8]) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_metadata(xmp).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set a page's `/TrimBox` from `[x0, y0, x1, y1]` and return the bytes.
    #[wasm_bindgen(js_name = setPageTrimBox)]
    pub fn set_page_trim_box(
        &self,
        index: usize,
        rect: js_sys::Array,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_page_trim_box(index, rect_arg(&rect)?)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set a page's `/BleedBox` from `[x0, y0, x1, y1]` and return the bytes.
    #[wasm_bindgen(js_name = setPageBleedBox)]
    pub fn set_page_bleed_box(
        &self,
        index: usize,
        rect: js_sys::Array,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_page_bleed_box(index, rect_arg(&rect)?)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear `/Title` in the document info dictionary and return the bytes.
    #[wasm_bindgen(js_name = setTitle)]
    pub fn set_title(&self, title: Option<String>) -> Result<js_sys::Uint8Array, JsError> {
        self.update_info(|info| info.title = title)
    }

    /// Set or clear `/Author` in the document info dictionary and return the bytes.
    #[wasm_bindgen(js_name = setAuthor)]
    pub fn set_author(&self, author: Option<String>) -> Result<js_sys::Uint8Array, JsError> {
        self.update_info(|info| info.author = author)
    }

    /// Set or clear `/Subject` in the document info dictionary and return the bytes.
    #[wasm_bindgen(js_name = setSubject)]
    pub fn set_subject(&self, subject: Option<String>) -> Result<js_sys::Uint8Array, JsError> {
        self.update_info(|info| info.subject = subject)
    }

    /// Set or clear `/Keywords` in the document info dictionary and return the bytes.
    #[wasm_bindgen(js_name = setKeywords)]
    pub fn set_keywords(&self, keywords: Option<String>) -> Result<js_sys::Uint8Array, JsError> {
        self.update_info(|info| info.keywords = keywords)
    }

    /// Set or clear `/Creator` in the document info dictionary and return the bytes.
    #[wasm_bindgen(js_name = setCreator)]
    pub fn set_creator(&self, creator: Option<String>) -> Result<js_sys::Uint8Array, JsError> {
        self.update_info(|info| info.creator = creator)
    }

    /// Set or clear `/Producer` in the document info dictionary and return the bytes.
    #[wasm_bindgen(js_name = setProducer)]
    pub fn set_producer(&self, producer: Option<String>) -> Result<js_sys::Uint8Array, JsError> {
        self.update_info(|info| info.producer = producer)
    }

    /// Set or clear `/CreationDate` in the document info dictionary and return the bytes.
    #[wasm_bindgen(js_name = setCreationDate)]
    pub fn set_creation_date(&self, date: Option<String>) -> Result<js_sys::Uint8Array, JsError> {
        self.update_info(|info| info.creation_date = date)
    }

    /// Set or clear `/ModDate` in the document info dictionary and return the bytes.
    #[wasm_bindgen(js_name = setModDate)]
    pub fn set_mod_date(&self, date: Option<String>) -> Result<js_sys::Uint8Array, JsError> {
        self.update_info(|info| info.modification_date = date)
    }

    /// Set a page's `/ArtBox` from `[x0, y0, x1, y1]` and return the bytes.
    #[wasm_bindgen(js_name = setPageArtBox)]
    pub fn set_page_art_box(
        &self,
        index: usize,
        rect: js_sys::Array,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_page_art_box(index, rect_arg(&rect)?)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Replace the page-label ranges and return the updated PDF bytes.
    #[wasm_bindgen(js_name = setPageLabels)]
    pub fn set_page_labels(&self, ranges: js_sys::Array) -> Result<js_sys::Uint8Array, JsError> {
        let length = array_len(&ranges, "page label ranges", MAX_ARRAY_ENTRIES)?;
        let mut parsed = Vec::with_capacity(length);
        for index in 0..length {
            parsed.push(args::page_label_range(&ranges.get(index as u32))?);
        }
        let mut edit = self.editable()?;
        edit.set_page_labels(&parsed).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear a named form-field flag and return the updated PDF bytes.
    #[wasm_bindgen(js_name = setFieldFlag)]
    pub fn set_field_flag(
        &self,
        field: &str,
        flag: &str,
        on: bool,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        match flag {
            "read-only" | "readOnly" => edit.set_field_read_only(field, on),
            "required" => edit.set_field_required(field, on),
            "no-export" | "noExport" => edit.set_field_no_export(field, on),
            "multiline" => edit.set_field_multiline(field, on),
            "comb" => edit.set_field_comb(field, on),
            "file-select" | "fileSelect" => edit.set_field_file_select(field, on),
            "do-not-spell-check" | "doNotSpellCheck" => {
                edit.set_field_do_not_spell_check(field, on)
            }
            "do-not-scroll" | "doNotScroll" => edit.set_field_do_not_scroll(field, on),
            _ => return Err(JsError::new(&format!("unknown field flag `{flag}`"))),
        }
        .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set the default value of a form field and return the updated PDF bytes.
    #[wasm_bindgen(js_name = setDefault)]
    pub fn set_default(&self, field: &str, value: &str) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_default(field, value).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Choose the state of a button field and return the updated PDF bytes.
    #[wasm_bindgen(js_name = setButton)]
    pub fn set_button(&self, field: &str, state: &str) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_button(field, state).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Insert a page before zero-based `index` and return the updated PDF bytes.
    #[wasm_bindgen(js_name = insertPage)]
    pub fn insert_page(
        &self,
        index: usize,
        content: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.insert_page(index, content.unwrap_or_default().into_bytes())
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear `/AcroForm /NeedAppearances` and return the updated PDF bytes.
    #[wasm_bindgen(js_name = setFormNeedAppearances)]
    pub fn set_form_need_appearances(&self, on: bool) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_form_need_appearances(on).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set the catalog's `/Lang` and return the updated PDF bytes.
    #[wasm_bindgen(js_name = setDocumentLanguage)]
    pub fn set_document_language(&self, language: &str) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_document_language(language).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set a page's `/UserUnit` and return the updated PDF bytes.
    #[wasm_bindgen(js_name = setPageUserUnit)]
    pub fn set_page_user_unit(
        &self,
        index: usize,
        unit: f64,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_page_user_unit(index, unit).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear a page's `/LastModified` date and return the updated bytes.
    #[wasm_bindgen(js_name = setPageLastModified)]
    pub fn set_page_last_modified(
        &self,
        index: usize,
        date: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_page_last_modified(index, date.as_deref())
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove a page's `/UserUnit`, restoring the default 1.0.
    #[wasm_bindgen(js_name = clearPageUserUnit)]
    pub fn clear_page_user_unit(&self, index: usize) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_page_user_unit(index).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Update any supplied `/Info` fields in one incremental save and return the
    /// updated PDF bytes. Missing keys keep their current values; null clears.
    #[wasm_bindgen(js_name = setInfoFields)]
    pub fn set_info_fields(&self, fields: JsValue) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        let mut info = edit
            .base()
            .info_fields()
            .map_err(failure)?
            .unwrap_or_default();
        for (key, slot) in [
            ("title", &mut info.title),
            ("author", &mut info.author),
            ("subject", &mut info.subject),
            ("keywords", &mut info.keywords),
            ("creator", &mut info.creator),
            ("producer", &mut info.producer),
            ("creationDate", &mut info.creation_date),
            ("modDate", &mut info.modification_date),
        ] {
            if let Some(value) = info_field(&fields, key)? {
                *slot = value;
            }
        }
        edit.set_info_fields(&info).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Attach an embedded file and return the updated PDF bytes.
    #[wasm_bindgen(js_name = attachFile)]
    pub fn attach_file(
        &self,
        name: &str,
        data: &[u8],
        description: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.attach_file(name, data, description.as_deref())
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove the zero-based page `index` and return the updated PDF bytes.
    #[wasm_bindgen(js_name = removePage)]
    pub fn remove_page(&self, index: usize) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.remove_page(index).map_err(failure)?;
        Self::saved(&edit)
    }
}

pub(crate) mod action_detail_args;
pub(crate) mod advanced;
pub(crate) mod annotation_measure;
mod annotation_props;
pub(crate) mod args;
pub(crate) mod authoring;
mod extras;
mod image_page;
mod text_page;
mod text_state;
pub(crate) mod wave11;
mod wave11_args;
pub(crate) mod wave12;
mod wave12_args;
pub(crate) mod wave13;
mod wave13_args;
pub(crate) mod wave16;
mod wave17;
mod wave17_args;
pub(crate) mod wave18;
pub(crate) mod wave19;
mod wave20;
pub(crate) mod wave21;
mod wave22;
mod wave22_args;
mod wave24;
pub(crate) mod wave25;

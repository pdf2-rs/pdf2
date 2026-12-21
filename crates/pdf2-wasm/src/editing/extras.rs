use super::{authoring::content_bytes, failure, rect_arg};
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

    /// Remove the attachment named `name` and return the updated PDF bytes.
    #[wasm_bindgen(js_name = removeAttachment)]
    pub fn remove_attachment(&self, name: &str) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.remove_attachment(name).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear a page's `/Tabs` order and return the updated PDF bytes.
    #[wasm_bindgen(js_name = setPageTabOrder)]
    pub fn set_page_tab_order(
        &self,
        index: usize,
        order: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_page_tab_order(index, order.as_deref())
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear a page's `/Dur` duration and return the updated PDF bytes.
    #[wasm_bindgen(js_name = setPageDuration)]
    pub fn set_page_duration(
        &self,
        index: usize,
        seconds: Option<f64>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_page_duration(index, seconds).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set catalog `/ViewerPreferences` fields and return the updated bytes.
    #[wasm_bindgen(js_name = setViewerPreferences)]
    pub fn set_viewer_preferences(
        &self,
        preferences: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let get = |key: &str| {
            js_sys::Reflect::get(&preferences, &JsValue::from_str(key))
                .unwrap_or(JsValue::UNDEFINED)
        };
        let flag = |key: &str| get(key).as_bool().unwrap_or(false);
        let text = |key: &str| get(key).as_string().filter(|value| !value.is_empty());
        let parsed = pdf2::viewer::ViewerPreferences {
            hide_toolbar: flag("hideToolbar"),
            hide_menubar: flag("hideMenubar"),
            hide_window_ui: flag("hideWindowUI"),
            fit_window: flag("fitWindow"),
            center_window: flag("centerWindow"),
            display_doc_title: flag("displayDocTitle"),
            direction_right_to_left: flag("directionRightToLeft"),
            print_scaling_none: flag("printScalingNone"),
            non_full_screen_page_mode: text("nonFullScreenPageMode"),
            duplex: text("duplex"),
            pick_tray_by_pdf_size: flag("pickTrayByPDFSize"),
        };
        let mut edit = self.editable()?;
        edit.set_viewer_preferences(&parsed).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear the catalog's `/PageMode` and return the updated bytes.
    #[wasm_bindgen(js_name = setDocumentPageMode)]
    pub fn set_document_page_mode(
        &self,
        mode: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_document_page_mode(mode.as_deref())
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear the catalog's `/PageLayout` and return the updated bytes.
    #[wasm_bindgen(js_name = setDocumentPageLayout)]
    pub fn set_document_page_layout(
        &self,
        layout: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_document_page_layout(layout.as_deref())
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove the document's XMP metadata and return the updated PDF bytes.
    #[wasm_bindgen(js_name = clearMetadata)]
    pub fn clear_metadata(&self) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_metadata().map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear the catalog's `/MarkInfo /Marked` flag and return the bytes.
    #[wasm_bindgen(js_name = setMarked)]
    pub fn set_marked(&self, marked: bool) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_marked(marked).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear a field's read-only flag and return the updated bytes.
    #[wasm_bindgen(js_name = setFieldReadOnly)]
    pub fn set_field_read_only(
        &self,
        field: &str,
        on: bool,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_field_read_only(field, on).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear a field's required flag and return the updated bytes.
    #[wasm_bindgen(js_name = setFieldRequired)]
    pub fn set_field_required(&self, field: &str, on: bool) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_field_required(field, on).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear a field's no-export flag and return the updated bytes.
    #[wasm_bindgen(js_name = setFieldNoExport)]
    pub fn set_field_no_export(
        &self,
        field: &str,
        on: bool,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_field_no_export(field, on).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear a field's multiline flag and return the updated bytes.
    #[wasm_bindgen(js_name = setFieldMultiline)]
    pub fn set_field_multiline(
        &self,
        field: &str,
        on: bool,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_field_multiline(field, on).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear a field's comb flag and return the updated bytes.
    #[wasm_bindgen(js_name = setFieldComb)]
    pub fn set_field_comb(&self, field: &str, on: bool) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_field_comb(field, on).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear a field's password flag and return the updated bytes.
    #[wasm_bindgen(js_name = setFieldPassword)]
    pub fn set_field_password(&self, field: &str, on: bool) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_field_password(field, on).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear a choice field's editable flag and return the updated bytes.
    #[wasm_bindgen(js_name = setFieldEditable)]
    pub fn set_field_editable(&self, field: &str, on: bool) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_field_editable(field, on).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear a choice field's multi-select flag and return the bytes.
    #[wasm_bindgen(js_name = setFieldMultiSelect)]
    pub fn set_field_multi_select(
        &self,
        field: &str,
        on: bool,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_field_multi_select(field, on).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear a form field's `/MaxLen` limit and return the bytes.
    #[wasm_bindgen(js_name = setFieldMaxLength)]
    pub fn set_field_max_length(
        &self,
        field: &str,
        max_length: Option<i32>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_field_max_length(field, max_length.map(i64::from))
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear a field's `/Q` quadding and return the updated bytes.
    #[wasm_bindgen(js_name = setFieldQuadding)]
    pub fn set_field_quadding(
        &self,
        field: &str,
        quadding: Option<i32>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_field_quadding(field, quadding).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear a field's `/DA` default appearance and return the bytes.
    #[wasm_bindgen(js_name = setFieldDefaultAppearance)]
    pub fn set_field_default_appearance(
        &self,
        field: &str,
        appearance: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_field_default_appearance(field, appearance.as_deref())
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear a page's transition style and return the updated bytes.
    #[wasm_bindgen(js_name = setPageTransition)]
    pub fn set_page_transition(
        &self,
        index: usize,
        style: Option<String>,
        duration: Option<f64>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_page_transition(index, style.as_deref(), duration)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set the catalog's `/OpenAction` to a page `/Fit` and return the bytes.
    #[wasm_bindgen(js_name = setOpenActionPage)]
    pub fn set_open_action_page(&self, index: usize) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_open_action_page(index).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Replace page `index` content (string or `Uint8Array`) and return bytes.
    #[wasm_bindgen(js_name = replacePageContent)]
    pub fn replace_page_content(
        &self,
        index: usize,
        content: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.replace_page_content(index, content_bytes(&content)?)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Append page `index` content (string or `Uint8Array`) and return bytes.
    #[wasm_bindgen(js_name = appendPageContent)]
    pub fn append_page_content(
        &self,
        index: usize,
        content: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.append_page_content(index, content_bytes(&content)?)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Prepend page `index` content (string or `Uint8Array`) and return bytes.
    #[wasm_bindgen(js_name = prependPageContent)]
    pub fn prepend_page_content(
        &self,
        index: usize,
        content: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.prepend_page_content(index, content_bytes(&content)?)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Add a link annotation to page `index` and return the updated bytes.
    #[wasm_bindgen(js_name = addLinkAnnotation)]
    pub fn add_link_annotation(
        &self,
        index: usize,
        rect: js_sys::Array,
        target_page: usize,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.add_link_annotation(index, rect_arg(&rect)?, target_page)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Replace one annotation's /F flag bits and return the updated bytes.
    #[wasm_bindgen(js_name = setPageAnnotationFlags)]
    pub fn set_page_annotation_flags(
        &self,
        index: usize,
        annotation_index: usize,
        flags: i32,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_page_annotation_flags(index, annotation_index, i64::from(flags))
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear one annotation's hidden flag and return the updated bytes.
    #[wasm_bindgen(js_name = setAnnotationHidden)]
    pub fn set_annotation_hidden(
        &self,
        index: usize,
        annotation_index: usize,
        hidden: bool,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_page_annotation_hidden(index, annotation_index, hidden)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear one annotation's /Contents and return the updated bytes.
    #[wasm_bindgen(js_name = setAnnotationContents)]
    pub fn set_annotation_contents(
        &self,
        index: usize,
        annotation_index: usize,
        contents: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_page_annotation_contents(index, annotation_index, contents.as_deref())
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Replace one annotation's rectangle and return the updated PDF bytes.
    #[wasm_bindgen(js_name = setPageAnnotationRect)]
    pub fn set_page_annotation_rect(
        &self,
        index: usize,
        annotation_index: usize,
        rect: js_sys::Array,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_page_annotation_rect(index, annotation_index, rect_arg(&rect)?)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove one annotation from page `index` and return the updated bytes.
    #[wasm_bindgen(js_name = removePageAnnotation)]
    pub fn remove_page_annotation(
        &self,
        index: usize,
        annotation_index: usize,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.remove_page_annotation(index, annotation_index)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove all annotations from page `index` and return the updated bytes.
    #[wasm_bindgen(js_name = clearPageAnnotations)]
    pub fn clear_page_annotations(&self, index: usize) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_page_annotations(index).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove page `index` content and return the updated PDF bytes.
    #[wasm_bindgen(js_name = clearPageContent)]
    pub fn clear_page_content(&self, index: usize) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_page_content(index).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set the catalog's `/OpenAction` to a URI action and return the bytes.
    #[wasm_bindgen(js_name = setOpenActionUri)]
    pub fn set_open_action_uri(&self, uri: &str) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_open_action_uri(uri).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set `/AcroForm /SigFlags` and return the updated PDF bytes.
    #[wasm_bindgen(js_name = setFormSignatureFlags)]
    pub fn set_form_signature_flags(&self, flags: i32) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_form_signature_flags(flags).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Inspect one cross-reference entry, or return null when it is absent.
    #[wasm_bindgen(js_name = xrefEntry)]
    pub fn xref_entry(&self, number: u32) -> JsValue {
        let object = js_sys::Object::new();
        let set = |key: &str, value: JsValue| {
            let _ = js_sys::Reflect::set(&object, &JsValue::from_str(key), &value);
        };
        match self.document.xref().get(&number) {
            Some(pdf2::XrefEntry::InUse { offset, generation }) => {
                set("kind", JsValue::from_str("in-use"));
                set("offset", JsValue::from_f64(*offset as f64));
                set("generation", JsValue::from_f64(f64::from(*generation)));
            }
            Some(pdf2::XrefEntry::Compressed { stream, index }) => {
                set("kind", JsValue::from_str("compressed"));
                set("stream", JsValue::from_f64(f64::from(*stream)));
                set("index", JsValue::from_f64(f64::from(*index)));
            }
            Some(pdf2::XrefEntry::Free { generation }) => {
                set("kind", JsValue::from_str("free"));
                set("generation", JsValue::from_f64(f64::from(*generation)));
            }
            None => return JsValue::NULL,
        }
        object.into()
    }

    /// Return the indirect object id of page `index` as `"N G"`, or null.
    #[wasm_bindgen(js_name = pageObjectId)]
    pub fn page_object_id(&self, index: usize) -> Result<Option<String>, JsError> {
        let page = self
            .document
            .page(index)
            .map_err(|error| JsError::new(&error.to_string()))?;
        Ok(page.id.map(|id| format!("{} {}", id.number, id.generation)))
    }

    /// Return a compact object with a page's geometry and metadata.
    #[wasm_bindgen(js_name = pageSummary)]
    pub fn page_summary(&self, index: usize) -> Result<JsValue, JsError> {
        let page = self
            .document
            .page(index)
            .map_err(|error| JsError::new(&error.to_string()))?;
        let object = js_sys::Object::new();
        let set = |key: &str, value: JsValue| {
            let _ = js_sys::Reflect::set(&object, &JsValue::from_str(key), &value);
        };
        let id = page
            .id
            .map(|id| JsValue::from_str(&format!("{} {}", id.number, id.generation)));
        set("object", id.unwrap_or(JsValue::NULL));
        let (width, height) = page
            .media_box
            .map_or((0.0, 0.0), |rect| (rect.width(), rect.height()));
        set("width", JsValue::from_f64(width));
        set("height", JsValue::from_f64(height));
        set("rotation", JsValue::from_f64(page.rotate as f64));
        set(
            "contentCount",
            JsValue::from_f64(page.contents.len() as f64),
        );
        let unit = self
            .document
            .page_user_unit(&page)
            .map_err(|error| JsError::new(&error.to_string()))?;
        set("userUnit", JsValue::from_f64(unit));
        Ok(object.into())
    }

    /// Render a page and return the unsupported-feature report as JSON.
    #[wasm_bindgen(js_name = renderReport)]
    pub fn render_report(&self, index: usize, scale: f64) -> Result<String, JsError> {
        let rendered = self
            .render(index, scale)
            .map_err(|error| JsError::new(&error))?;
        Ok(crate::report_json(&rendered.report))
    }
}

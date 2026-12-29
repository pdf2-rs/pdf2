//! Wave 11 authoring bindings for [`PdfDocument`]: additional actions,
//! collections, annotation replies and choice-field options.

use pdf2::ReplyKind;
use wasm_bindgen::prelude::*;

use super::failure;
use crate::PdfDocument;

use super::action_detail_args::{catalog_actions_detail_arg, page_actions_detail_arg};
pub(crate) use super::wave11_args::{collection_arg, field_options_arg};

fn set(object: &js_sys::Object, key: &str, value: JsValue) {
    let _ = js_sys::Reflect::set(object, &JsValue::from_str(key), &value);
}

fn reply_kind(value: Option<String>) -> Result<ReplyKind, JsError> {
    match value.as_deref() {
        None | Some("reply") | Some("R") => Ok(ReplyKind::Reply),
        Some("group") | Some("G") => Ok(ReplyKind::Group),
        Some(other) => Err(JsError::new(&format!(
            "annotation reply kind must be `reply` or `group`, got `{other}`"
        ))),
    }
}

#[wasm_bindgen]
impl PdfDocument {
    /// Annotation reply links (`/IRT` and `/RT`) for one page, in `/Annots`
    /// order; entries without a reply are `null`.
    #[wasm_bindgen(js_name = pageAnnotationReplies)]
    pub fn page_annotation_replies(&self, index: usize) -> Result<JsValue, JsError> {
        let replies = self
            .document
            .page_annotation_replies(index)
            .map_err(failure)?;
        let array = js_sys::Array::new();
        for reply in replies {
            let Some(reply) = reply else {
                array.push(&JsValue::NULL);
                continue;
            };
            let object = js_sys::Object::new();
            set(
                &object,
                "target",
                JsValue::from_str(&format!(
                    "{} {}",
                    reply.target.number, reply.target.generation
                )),
            );
            set(
                &object,
                "targetIndex",
                reply
                    .target_index
                    .map_or(JsValue::NULL, |index| JsValue::from_f64(index as f64)),
            );
            set(
                &object,
                "kind",
                JsValue::from_str(match reply.kind {
                    ReplyKind::Reply => "reply",
                    ReplyKind::Group => "group",
                }),
            );
            array.push(&object.into());
        }
        Ok(array.into())
    }

    /// Set one annotation's `/IRT` target and `/RT` relation and return the
    /// incrementally updated bytes.
    #[wasm_bindgen(js_name = setAnnotationReply)]
    pub fn set_annotation_reply(
        &self,
        index: usize,
        annotation_index: usize,
        target_index: usize,
        kind: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let kind = reply_kind(kind)?;
        let mut edit = self.editable()?;
        edit.set_page_annotation_reply(index, annotation_index, target_index, kind)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove one annotation's `/IRT` and `/RT` entries and return the bytes.
    #[wasm_bindgen(js_name = clearAnnotationReply)]
    pub fn clear_annotation_reply(
        &self,
        index: usize,
        annotation_index: usize,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_page_annotation_reply(index, annotation_index)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Replace the catalog `/AA` triggers and return the updated bytes.
    #[wasm_bindgen(js_name = setCatalogAdditionalActions)]
    pub fn set_catalog_additional_actions(
        &self,
        actions: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let parsed = catalog_actions_detail_arg(&actions, "additionalActions")?;
        let mut edit = self.editable()?;
        edit.set_catalog_additional_actions_detail(&parsed)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove the catalog `/AA` dictionary and return the updated bytes.
    #[wasm_bindgen(js_name = clearCatalogAdditionalActions)]
    pub fn clear_catalog_additional_actions(&self) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_catalog_additional_actions().map_err(failure)?;
        Self::saved(&edit)
    }

    /// Write one page's `/AA` triggers and return the updated bytes.
    #[wasm_bindgen(js_name = setPageAdditionalActions)]
    pub fn set_page_additional_actions(
        &self,
        index: usize,
        actions: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let parsed = page_actions_detail_arg(&actions, "pageAdditionalActions")?;
        let mut edit = self.editable()?;
        edit.set_page_additional_actions_detail(index, &parsed)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove one page's `/AA` dictionary and return the updated bytes.
    #[wasm_bindgen(js_name = clearPageAdditionalActions)]
    pub fn clear_page_additional_actions(
        &self,
        index: usize,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_page_additional_actions(index).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Replace the catalog `/Collection` dictionary and return the bytes.
    #[wasm_bindgen(js_name = setCollection)]
    pub fn set_collection(&self, collection: JsValue) -> Result<js_sys::Uint8Array, JsError> {
        let parsed = collection_arg(&collection)?;
        let mut edit = self.editable()?;
        edit.set_collection(&parsed).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove the catalog `/Collection` dictionary and return the bytes.
    #[wasm_bindgen(js_name = clearCollection)]
    pub fn clear_collection(&self) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_collection().map_err(failure)?;
        Self::saved(&edit)
    }

    /// Replace one choice field's `/Opt` options and return the updated bytes.
    #[wasm_bindgen(js_name = setFieldOptions)]
    pub fn set_field_options(
        &self,
        field: String,
        options: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let parsed = field_options_arg(&options)?;
        let mut edit = self.editable()?;
        edit.set_field_options(&field, &parsed).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove one choice field's `/Opt` options and return the updated bytes.
    #[wasm_bindgen(js_name = clearFieldOptions)]
    pub fn clear_field_options(&self, field: String) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_field_options(&field).map_err(failure)?;
        Self::saved(&edit)
    }
}

//! Text annotation `/Name` icon and `/Open` state bindings.

use pdf2::{TEXT_ANNOTATION_ICONS, TextAnnotationState};
use wasm_bindgen::prelude::*;

use super::failure;
use super::wave11_args::{check_keys, optional_bool, optional_text, require_object};
use crate::PdfDocument;

fn set(object: &js_sys::Object, key: &str, value: JsValue) {
    let _ = js_sys::Reflect::set(object, &JsValue::from_str(key), &value);
}

fn state_arg(value: &JsValue) -> Result<TextAnnotationState, JsError> {
    let path = "textState";
    require_object(value, path)?;
    check_keys(value, &["icon", "open"], path)?;
    let icon = optional_text(value, "icon", path)?.unwrap_or_else(|| String::from("Note"));
    if !TEXT_ANNOTATION_ICONS.contains(&icon.as_str()) {
        return Err(JsError::new(&format!(
            "{path}: `icon` must be one of {}",
            TEXT_ANNOTATION_ICONS.join(", ")
        )));
    }
    let open = optional_bool(value, "open", false, path)?;
    Ok(TextAnnotationState { icon, open })
}

#[wasm_bindgen]
impl PdfDocument {
    /// Every annotation's Text icon and open state on one page, in `/Annots`
    /// order; non-Text annotations and malformed entries are `null` or throw.
    #[wasm_bindgen(js_name = pageTextAnnotationStates)]
    pub fn page_text_annotation_states(&self, index: usize) -> Result<js_sys::Array, JsError> {
        let states = self
            .document
            .page_text_annotation_states(index)
            .map_err(failure)?;
        let array = js_sys::Array::new();
        for state in states {
            let Some(state) = state else {
                array.push(&JsValue::NULL);
                continue;
            };
            let object = js_sys::Object::new();
            set(&object, "icon", JsValue::from_str(&state.icon));
            set(&object, "open", JsValue::from_bool(state.open));
            array.push(&object);
        }
        Ok(array)
    }

    /// Set one Text annotation's `/Name` icon and `/Open` state, or clear both
    /// entries when `state` is `null` or `undefined`.
    #[wasm_bindgen(js_name = setTextAnnotationState)]
    pub fn set_text_annotation_state(
        &self,
        index: usize,
        annotation_index: usize,
        state: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let state = if state.is_null() || state.is_undefined() {
            None
        } else {
            Some(state_arg(&state)?)
        };
        let mut edit = self.editable()?;
        edit.set_text_annotation_state(index, annotation_index, state.as_ref())
            .map_err(failure)?;
        Self::saved(&edit)
    }
}

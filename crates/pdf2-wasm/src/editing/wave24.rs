//! Wave 24 authoring and reading bindings: structured `/A` actions on form
//! fields and link annotations.

use wasm_bindgen::prelude::*;

use super::action_detail_args::action_step_arg;
use super::{failure, rect_arg};
use crate::PdfDocument;

#[wasm_bindgen]
impl PdfDocument {
    /// Read a form field's `/A` action object, or null when absent.
    #[wasm_bindgen(js_name = formFieldAction)]
    pub fn form_field_action(&self, name: &str) -> Result<JsValue, JsError> {
        let action = self
            .document
            .field_action_with_next(name)
            .map_err(failure)?;
        Ok(action
            .as_ref()
            .map_or(JsValue::NULL, crate::action_value::action_step_object))
    }

    /// Set a form field's `/A` action and return the updated PDF bytes.
    ///
    /// The action uses the same object shape as `links(index)` and
    /// `openAction()`, including `submitform`, `resetform`, `importdata` and
    /// `setocgstate`.
    #[wasm_bindgen(js_name = setFieldAction)]
    pub fn set_field_action(
        &self,
        name: &str,
        action: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let action = action_step_arg(&action, "action")?;
        let mut edit = self.editable()?;
        edit.set_field_action_with_next(name, &action)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove a form field's `/A` action and return the updated PDF bytes.
    #[wasm_bindgen(js_name = clearFieldAction)]
    pub fn clear_field_action(&self, name: &str) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_field_action(name).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Add a link annotation carrying a structured action and return the bytes.
    #[wasm_bindgen(js_name = addLinkWithAction)]
    pub fn add_link_with_action(
        &self,
        index: usize,
        rect: js_sys::Array,
        action: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let action = action_step_arg(&action, "action")?;
        let mut edit = self.editable()?;
        edit.add_link_annotation_with_next(index, rect_arg(&rect)?, &action)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Replace a link annotation's action and return the updated PDF bytes.
    #[wasm_bindgen(js_name = setLinkAction)]
    pub fn set_link_action(
        &self,
        index: usize,
        annotation_index: usize,
        action: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let action = action_step_arg(&action, "action")?;
        let mut edit = self.editable()?;
        edit.set_link_action_with_next(index, annotation_index, &action)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove a link annotation's action and `/Dest` and return the bytes.
    #[wasm_bindgen(js_name = clearLinkAction)]
    pub fn clear_link_action(
        &self,
        index: usize,
        annotation_index: usize,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_link_action(index, annotation_index)
            .map_err(failure)?;
        Self::saved(&edit)
    }
}

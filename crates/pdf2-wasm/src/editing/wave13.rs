//! Wave 13 authoring bindings: creating and removing interactive form fields.

use wasm_bindgen::prelude::*;

use super::failure;
use super::wave13_args::{checkbox_field_arg, choice_field_arg, radio_group_arg, text_field_arg};
use crate::PdfDocument;

#[wasm_bindgen]
impl PdfDocument {
    /// Add a text field widget on the zero-based page and return the
    /// incrementally updated bytes.
    #[wasm_bindgen(js_name = addTextField)]
    pub fn add_text_field(
        &self,
        index: usize,
        spec: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let (rect, spec) = text_field_arg(&spec, "textField")?;
        let mut edit = self.editable()?;
        edit.add_text_field(index, rect, &spec).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Add a checkbox field widget on the zero-based page and return the
    /// incrementally updated bytes.
    #[wasm_bindgen(js_name = addCheckboxField)]
    pub fn add_checkbox_field(
        &self,
        index: usize,
        spec: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let (rect, spec) = checkbox_field_arg(&spec, "checkboxField")?;
        let mut edit = self.editable()?;
        edit.add_checkbox_field(index, rect, &spec)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Add a choice field widget on the zero-based page and return the
    /// incrementally updated bytes.
    #[wasm_bindgen(js_name = addChoiceField)]
    pub fn add_choice_field(
        &self,
        index: usize,
        spec: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let (rect, spec) = choice_field_arg(&spec, "choiceField")?;
        let mut edit = self.editable()?;
        edit.add_choice_field(index, rect, &spec).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Add a radio button group on the zero-based page and return the
    /// incrementally updated bytes.
    #[wasm_bindgen(js_name = addRadioGroup)]
    pub fn add_radio_group(
        &self,
        index: usize,
        spec: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let spec = radio_group_arg(&spec, "radioGroup")?;
        let mut edit = self.editable()?;
        edit.add_radio_group(index, &spec).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove a form field and its widgets, returning the incrementally
    /// updated bytes.
    #[wasm_bindgen(js_name = removeFormField)]
    pub fn remove_form_field(&self, field: &str) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.remove_form_field(field).map_err(failure)?;
        Self::saved(&edit)
    }
}

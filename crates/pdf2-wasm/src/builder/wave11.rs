//! Builder bindings for additional actions and collections.

use wasm_bindgen::prelude::*;

use super::PdfBuilder;
use crate::editing::action_detail_args::{catalog_actions_detail_arg, page_actions_detail_arg};
use crate::editing::failure;
use crate::editing::wave11::collection_arg;

#[wasm_bindgen]
impl PdfBuilder {
    /// Replace the catalog `/AA` triggers of the saved document.
    #[wasm_bindgen(js_name = setCatalogAdditionalActions)]
    pub fn set_catalog_additional_actions(&mut self, actions: JsValue) -> Result<(), JsError> {
        let parsed = catalog_actions_detail_arg(&actions, "additionalActions")?;
        self.builder
            .set_catalog_additional_actions_detail(&parsed)
            .map_err(failure)
    }

    /// Remove the catalog `/AA` dictionary of the saved document.
    #[wasm_bindgen(js_name = clearCatalogAdditionalActions)]
    pub fn clear_catalog_additional_actions(&mut self) -> Result<(), JsError> {
        self.builder
            .clear_catalog_additional_actions()
            .map_err(failure)
    }

    /// Write one page's `/AA` triggers of the saved document.
    #[wasm_bindgen(js_name = setPageAdditionalActions)]
    pub fn set_page_additional_actions(
        &mut self,
        index: usize,
        actions: JsValue,
    ) -> Result<(), JsError> {
        let parsed = page_actions_detail_arg(&actions, "pageAdditionalActions")?;
        self.builder
            .set_page_additional_actions_detail(index, &parsed)
            .map_err(failure)
    }

    /// Remove one page's `/AA` dictionary of the saved document.
    #[wasm_bindgen(js_name = clearPageAdditionalActions)]
    pub fn clear_page_additional_actions(&mut self, index: usize) -> Result<(), JsError> {
        self.builder
            .clear_page_additional_actions(index)
            .map_err(failure)
    }

    /// Replace the catalog `/Collection` dictionary of the saved document.
    #[wasm_bindgen(js_name = setCollection)]
    pub fn set_collection(&mut self, collection: JsValue) -> Result<(), JsError> {
        let parsed = collection_arg(&collection)?;
        self.builder.set_collection(&parsed).map_err(failure)
    }

    /// Remove the catalog `/Collection` dictionary of the saved document.
    #[wasm_bindgen(js_name = clearCollection)]
    pub fn clear_collection(&mut self) -> Result<(), JsError> {
        self.builder.clear_collection().map_err(failure)
    }
}

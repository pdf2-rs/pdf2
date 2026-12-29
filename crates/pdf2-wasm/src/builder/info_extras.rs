//! Wasm builder authoring for `/Info` `/Trapped` and custom string entries.

use wasm_bindgen::prelude::*;

use super::PdfBuilder;
use crate::failure;

#[wasm_bindgen]
impl PdfBuilder {
    /// Set or clear `/Trapped` (`True`, `False`, `Unknown` or `null`).
    ///
    /// Standard Info fields and custom entries are preserved; invalid values
    /// throw and leave the builder unchanged.
    #[wasm_bindgen(js_name = setInfoTrapped)]
    pub fn set_info_trapped(&mut self, trapped: Option<String>) -> Result<(), JsError> {
        let trapped = crate::info_extras::parse_trapped(trapped)?;
        self.builder.set_info_trapped(trapped).map_err(failure)
    }

    /// Set (`string`) or remove (`null`) one custom `/Info` string entry.
    ///
    /// Standard fields and other entries are preserved; invalid names or
    /// values throw and leave the builder unchanged.
    #[wasm_bindgen(js_name = setInfoEntry)]
    pub fn set_info_entry(&mut self, name: String, value: Option<String>) -> Result<(), JsError> {
        self.builder
            .set_info_entry(&name, value.as_deref())
            .map_err(failure)
    }

    /// Remove one custom `/Info` string entry.
    #[wasm_bindgen(js_name = removeInfoEntry)]
    pub fn remove_info_entry(&mut self, name: String) -> Result<(), JsError> {
        self.builder.remove_info_entry(&name).map_err(failure)
    }
}

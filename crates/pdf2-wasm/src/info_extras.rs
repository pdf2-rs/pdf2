//! Wasm parity for `/Info` `/Trapped` and custom string entries (§14.3.3).

use pdf2::{InfoExtras, InfoTrapped};
use wasm_bindgen::prelude::*;

use crate::PdfDocument;
use crate::editing::failure;

/// Parse an optional `/Trapped` string argument (`null` clears).
pub(crate) fn parse_trapped(value: Option<String>) -> Result<Option<InfoTrapped>, JsError> {
    match value {
        None => Ok(None),
        Some(text) => InfoTrapped::from_name(&text).map(Some).ok_or_else(|| {
            JsError::new(&format!(
                "trapped must be True, False or Unknown, not `{text}`"
            ))
        }),
    }
}

/// Add `trapped` and custom `entries` properties to an Info object.
pub(crate) fn set_info_extras(object: &js_sys::Object, extras: Option<&InfoExtras>) {
    let trapped = match extras.and_then(|extras| extras.trapped) {
        Some(trapped) => JsValue::from_str(trapped.as_str()),
        None => JsValue::NULL,
    };
    let _ = js_sys::Reflect::set(object, &JsValue::from_str("trapped"), &trapped);
    let entries = js_sys::Object::new();
    if let Some(extras) = extras {
        for (key, value) in &extras.entries {
            let _ =
                js_sys::Reflect::set(&entries, &JsValue::from_str(key), &JsValue::from_str(value));
        }
    }
    let _ = js_sys::Reflect::set(object, &JsValue::from_str("entries"), &entries);
}

#[wasm_bindgen]
impl PdfDocument {
    /// The `/Info` `/Trapped` and custom string entries as `{trapped, entries}`,
    /// or `null` when `/Info` is absent.
    #[wasm_bindgen(js_name = infoExtras)]
    pub fn info_extras(&self) -> Result<JsValue, JsError> {
        let extras = self.document.info_extras().map_err(failure)?;
        let Some(extras) = extras else {
            return Ok(JsValue::NULL);
        };
        let object = js_sys::Object::new();
        set_info_extras(&object, Some(&extras));
        Ok(object.into())
    }

    /// Set or clear `/Trapped` (`True`, `False`, `Unknown` or `null`) and return
    /// the incrementally updated PDF bytes.
    #[wasm_bindgen(js_name = setInfoTrapped)]
    pub fn set_info_trapped(&self, trapped: Option<String>) -> Result<js_sys::Uint8Array, JsError> {
        let trapped = parse_trapped(trapped)?;
        let mut edit = self.editable()?;
        edit.set_info_trapped(trapped).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set (string) or remove (`null`) one custom `/Info` string entry and
    /// return the incrementally updated PDF bytes.
    #[wasm_bindgen(js_name = setInfoEntry)]
    pub fn set_info_entry(
        &self,
        name: String,
        value: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_info_entry(&name, value.as_deref())
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove one custom `/Info` string entry and return the incrementally
    /// updated PDF bytes.
    #[wasm_bindgen(js_name = removeInfoEntry)]
    pub fn remove_info_entry(&self, name: String) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.remove_info_entry(&name).map_err(failure)?;
        Self::saved(&edit)
    }
}

//! Catalog `/Perms` permissions dictionary inspection binding.

use wasm_bindgen::prelude::*;

use pdf2::Object;

use crate::PdfDocument;
use crate::error::failure;

fn entry_value(value: Option<&Object>) -> JsValue {
    let Some(value) = value else {
        return JsValue::NULL;
    };
    let object = js_sys::Object::new();
    match value {
        Object::Reference(id) => {
            let text = format!("{} {}", id.number, id.generation);
            let _ = js_sys::Reflect::set(
                &object,
                &JsValue::from_str("reference"),
                &JsValue::from_str(&text),
            );
        }
        other => {
            let text = other.to_string();
            let _ = js_sys::Reflect::set(
                &object,
                &JsValue::from_str("dictionary"),
                &JsValue::from_str(&text),
            );
        }
    }
    object.into()
}

#[wasm_bindgen]
impl PdfDocument {
    /// The catalog `/Perms` entries as an object, or `null` when absent.
    ///
    /// Each entry is `{reference: "n g"}` for an indirect reference or
    /// `{dictionary: "<< ... >>"}` for a direct dictionary.
    #[wasm_bindgen(js_name = catalogPermissions)]
    pub fn catalog_permissions(&self) -> Result<JsValue, JsError> {
        let Some(perms) = self.document.catalog_permissions().map_err(failure)? else {
            return Ok(JsValue::NULL);
        };
        let object = js_sys::Object::new();
        for (key, value) in [
            ("docMdp", entry_value(perms.doc_mdp.as_ref())),
            ("usageRights", entry_value(perms.usage_rights.as_ref())),
            (
                "usageRightsPdf15",
                entry_value(perms.usage_rights_pdf15.as_ref()),
            ),
            ("certification", entry_value(perms.certification.as_ref())),
        ] {
            let _ = js_sys::Reflect::set(&object, &JsValue::from_str(key), &value);
        }
        Ok(object.into())
    }
}

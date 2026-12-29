//! Embedded-file metadata and integrity inspection.

use wasm_bindgen::prelude::*;

use pdf2::AttachmentIntegrity;

use crate::error::failure;
use crate::{PdfDocument, set_optional};

fn set_value(object: &js_sys::Object, key: &str, value: JsValue) {
    let _ = js_sys::Reflect::set(object, &JsValue::from_str(key), &value);
}

fn byte_array(bytes: &[u8]) -> JsValue {
    let array = js_sys::Array::new();
    for byte in bytes {
        array.push(&JsValue::from_f64(f64::from(*byte)));
    }
    array.into()
}

fn integrity_value(integrity: &AttachmentIntegrity) -> JsValue {
    let object = js_sys::Object::new();
    set_value(
        &object,
        "size",
        integrity
            .size
            .map_or(JsValue::NULL, |size| JsValue::from_f64(size as f64)),
    );
    set_value(
        &object,
        "computedSize",
        JsValue::from_f64(integrity.computed_size as f64),
    );
    set_value(
        &object,
        "sizeMatches",
        integrity
            .size_matches
            .map_or(JsValue::NULL, JsValue::from_bool),
    );
    set_value(
        &object,
        "checksum",
        integrity
            .checksum
            .as_deref()
            .map_or(JsValue::NULL, byte_array),
    );
    set_value(
        &object,
        "computedChecksum",
        byte_array(&integrity.computed_checksum),
    );
    set_value(
        &object,
        "checksumMatches",
        integrity
            .checksum_matches
            .map_or(JsValue::NULL, JsValue::from_bool),
    );
    object.into()
}

#[wasm_bindgen]
impl PdfDocument {
    /// Name, filename and description of one embedded file, or null.
    #[wasm_bindgen(js_name = attachmentDescription)]
    pub fn attachment_description(&self, name: &str) -> Result<JsValue, JsError> {
        let files = self.document.embedded_files().map_err(failure)?;
        let Some(file) = files.iter().find(|file| file.name == name) else {
            return Ok(JsValue::NULL);
        };
        let object = js_sys::Object::new();
        set_optional(&object, "name", Some(&file.name));
        set_optional(&object, "filename", file.filename.as_deref());
        set_optional(&object, "description", file.description.as_deref());
        Ok(object.into())
    }

    /// Decoded size and MD5 checksum of one embedded file with its `/Params`
    /// match flags, or null when no attachment has that name.
    #[wasm_bindgen(js_name = verifyAttachment)]
    pub fn verify_attachment(&self, name: &str) -> Result<JsValue, JsError> {
        let Some(integrity) = self.document.verify_attachment(name).map_err(failure)? else {
            return Ok(JsValue::NULL);
        };
        Ok(integrity_value(&integrity))
    }
}

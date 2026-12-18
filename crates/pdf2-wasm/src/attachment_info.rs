//! Embedded-file metadata inspection.

use wasm_bindgen::prelude::*;

use crate::{PdfDocument, set_optional};

#[wasm_bindgen]
impl PdfDocument {
    /// Name, filename and description of one embedded file, or null.
    #[wasm_bindgen(js_name = attachmentDescription)]
    pub fn attachment_description(&self, name: &str) -> Result<JsValue, JsError> {
        let files = self
            .document
            .embedded_files()
            .map_err(|error| JsError::new(&error.to_string()))?;
        let Some(file) = files.iter().find(|file| file.name == name) else {
            return Ok(JsValue::NULL);
        };
        let object = js_sys::Object::new();
        set_optional(&object, "name", Some(&file.name));
        set_optional(&object, "filename", file.filename.as_deref());
        set_optional(&object, "description", file.description.as_deref());
        Ok(object.into())
    }
}

//! Read-only inspection bindings for [`PdfDocument`](crate::PdfDocument).

use wasm_bindgen::prelude::*;

use crate::{PdfDocument, rect_value, set_optional};

fn failure(error: pdf2::Error) -> JsError {
    JsError::new(&error.to_string())
}

#[wasm_bindgen]
impl PdfDocument {
    /// Decoded bytes of a stream object, by object number, as a Uint8Array.
    #[wasm_bindgen(js_name = streamData)]
    pub fn stream_data(&self, object: u32) -> Result<js_sys::Uint8Array, JsError> {
        let entry = self
            .document
            .xref()
            .get(&object)
            .ok_or_else(|| JsError::new("object number is not in the cross-reference"))?;
        let id = match entry {
            pdf2::document::XrefEntry::InUse { generation, .. } => {
                pdf2::ObjectId::new(object, *generation)
            }
            _ => pdf2::ObjectId::new(object, 0),
        };
        let bytes = self.document.stream_data(id).map_err(failure)?;
        Ok(js_sys::Uint8Array::from(bytes.as_slice()))
    }

    /// One named AcroForm field as an object, or null when no field matches.
    #[wasm_bindgen(js_name = formField)]
    pub fn form_field(&self, name: &str) -> Result<JsValue, JsError> {
        let Some(field) = pdf2::field(&self.document, name).map_err(failure)? else {
            return Ok(JsValue::NULL);
        };
        let object = js_sys::Object::new();
        set_optional(&object, "name", Some(&field.name));
        set_optional(&object, "kind", Some(field.kind.as_name()));
        set_optional(
            &object,
            "value",
            field.value.as_ref().map(pdf2::FieldValue::as_text),
        );
        set_optional(
            &object,
            "default",
            field.default.as_ref().map(pdf2::FieldValue::as_text),
        );
        let _ = js_sys::Reflect::set(
            &object,
            &JsValue::from_str("flags"),
            &JsValue::from_f64(field.flags as f64),
        );
        let widgets = js_sys::Array::new();
        for widget in field.widgets {
            widgets.push(&rect_value(widget.rect));
        }
        let _ = js_sys::Reflect::set(&object, &JsValue::from_str("widgets"), &widgets);
        Ok(object.into())
    }
}

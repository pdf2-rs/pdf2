//! Read-only inspection bindings for [`PdfDocument`](crate::PdfDocument).

use wasm_bindgen::prelude::*;

use crate::PdfDocument;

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
}

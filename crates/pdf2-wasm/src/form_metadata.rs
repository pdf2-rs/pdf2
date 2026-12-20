//! Complete AcroForm field metadata objects for the wasm API.

use wasm_bindgen::prelude::*;

use crate::PdfDocument;

fn set_optional(object: &js_sys::Object, key: &str, value: Option<&str>) {
    let value = value.map_or(JsValue::NULL, JsValue::from_str);
    let _ = js_sys::Reflect::set(object, &JsValue::from_str(key), &value);
}

#[wasm_bindgen]
impl PdfDocument {
    /// Complete metadata for every AcroForm field.
    #[wasm_bindgen(js_name = formFieldMetadata)]
    pub fn form_field_metadata(&self) -> Result<JsValue, JsError> {
        let fields = self
            .document
            .form_field_metadata()
            .map_err(|error| JsError::new(&error.to_string()))?;
        let array = js_sys::Array::new();
        for field in fields {
            let object = js_sys::Object::new();
            set_optional(&object, "name", Some(&field.name));
            set_optional(&object, "kind", Some(field.kind.as_name()));
            set_optional(&object, "tooltip", field.tooltip.as_deref());
            set_optional(&object, "mappingName", field.mapping_name.as_deref());
            set_optional(&object, "richTextValue", field.rich_text_value.as_deref());
            set_optional(&object, "defaultStyle", field.default_style.as_deref());
            let max_length = field
                .max_length
                .map_or(JsValue::NULL, |value| JsValue::from_f64(value as f64));
            let _ = js_sys::Reflect::set(&object, &JsValue::from_str("maxLength"), &max_length);
            array.push(&object);
        }
        Ok(array.into())
    }
}

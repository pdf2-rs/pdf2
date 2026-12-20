//! Complete annotation detail objects for the wasm API.

use wasm_bindgen::prelude::*;

use crate::PdfDocument;

fn set_optional(object: &js_sys::Object, key: &str, value: Option<&str>) {
    let value = value.map_or(JsValue::NULL, JsValue::from_str);
    let _ = js_sys::Reflect::set(object, &JsValue::from_str(key), &value);
}

#[wasm_bindgen]
impl PdfDocument {
    /// Complete annotation records for one page, in `/Annots` order.
    #[wasm_bindgen(js_name = pageAnnotationDetails)]
    pub fn page_annotation_details(&self, index: usize) -> Result<JsValue, JsError> {
        let details = self
            .document
            .page_annotation_details(index)
            .map_err(|error| JsError::new(&error.to_string()))?;
        let array = js_sys::Array::new();
        for item in details {
            let object = js_sys::Object::new();
            let id = item.id.map_or(JsValue::NULL, |id| {
                JsValue::from_str(&format!("{} {}", id.number, id.generation))
            });
            let _ = js_sys::Reflect::set(&object, &JsValue::from_str("id"), &id);
            set_optional(&object, "subtype", Some(&item.subtype));
            let rect = js_sys::Array::new();
            for value in [item.rect.x0, item.rect.y0, item.rect.x1, item.rect.y1] {
                rect.push(&JsValue::from_f64(value));
            }
            let _ = js_sys::Reflect::set(&object, &JsValue::from_str("rect"), &rect);
            set_optional(&object, "contents", item.contents.as_deref());
            set_optional(&object, "title", item.title.as_deref());
            set_optional(&object, "subject", item.subject.as_deref());
            set_optional(&object, "uniqueName", item.unique_name.as_deref());
            let date = item
                .modification_date
                .map(|date| pdf2::PdfDate::format(&date));
            set_optional(&object, "modificationDate", date.as_deref());
            for (key, value) in [("flags", item.flags as f64), ("opacity", item.opacity)] {
                let value = JsValue::from_f64(value);
                let _ = js_sys::Reflect::set(&object, &JsValue::from_str(key), &value);
            }
            let width = item.border_width.map_or(JsValue::NULL, JsValue::from_f64);
            let _ = js_sys::Reflect::set(&object, &JsValue::from_str("borderWidth"), &width);
            for (key, values) in [
                ("borderDashes", item.border_dashes),
                ("colour", item.colour),
            ] {
                let list = js_sys::Array::new();
                for value in values {
                    list.push(&JsValue::from_f64(value));
                }
                let _ = js_sys::Reflect::set(&object, &JsValue::from_str(key), &list);
            }
            let quads = js_sys::Array::new();
            for (x, y) in item.quad_points {
                let pair = js_sys::Array::new();
                pair.push(&JsValue::from_f64(x));
                pair.push(&JsValue::from_f64(y));
                quads.push(&pair);
            }
            let _ = js_sys::Reflect::set(&object, &JsValue::from_str("quadPoints"), &quads);
            array.push(&object);
        }
        Ok(array.into())
    }
}

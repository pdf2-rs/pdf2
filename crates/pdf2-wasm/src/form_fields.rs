//! Serialisation of AcroForm fields for `PdfDocument::formFields()`.

use wasm_bindgen::prelude::*;

use crate::{rect_value, set_optional};

pub(crate) fn fields(document: &pdf2::Document) -> Result<JsValue, JsError> {
    let fields = pdf2::fields(document).map_err(|error| JsError::new(&error.to_string()))?;
    let array = js_sys::Array::new();
    for field in fields {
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
        if field.kind == pdf2::FieldKind::Choice {
            let values = field
                .choice_values(document)
                .map_err(|error| JsError::new(&error.to_string()))?;
            let selected = js_sys::Array::new();
            for value in values {
                selected.push(&JsValue::from_str(&value));
            }
            let _ = js_sys::Reflect::set(&object, &JsValue::from_str("values"), &selected.into());
        }
        if field.kind == pdf2::FieldKind::Button {
            let states = field
                .button_states(document)
                .map_err(|error| JsError::new(&error.to_string()))?;
            let names = js_sys::Array::new();
            for state in states {
                names.push(&JsValue::from_str(&state));
            }
            let _ = js_sys::Reflect::set(&object, &JsValue::from_str("states"), &names.into());
        }
        let _ = js_sys::Reflect::set(
            &object,
            &JsValue::from_str("flags"),
            &JsValue::from_f64(field.flags as f64),
        );
        let widgets = js_sys::Array::new();
        for widget in &field.widgets {
            widgets.push(&rect_value(widget.rect));
        }
        let _ = js_sys::Reflect::set(&object, &JsValue::from_str("widgets"), &widgets);
        array.push(&object);
    }
    Ok(array.into())
}

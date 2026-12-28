//! Serialisation of AcroForm fields for `PdfDocument::formFields()`.

use pdf2::{FieldKind, FormData, FormDataField};
use wasm_bindgen::prelude::*;

use crate::error::failure;
use crate::{PdfDocument, rect_value, set_optional};

pub(crate) fn fields(document: &pdf2::Document) -> Result<JsValue, JsError> {
    let fields = pdf2::fields(document).map_err(failure)?;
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
            let values = field.choice_values(document).map_err(failure)?;
            let selected = js_sys::Array::new();
            for value in values {
                selected.push(&JsValue::from_str(&value));
            }
            let _ = js_sys::Reflect::set(&object, &JsValue::from_str("values"), &selected.into());
        }
        if field.kind == pdf2::FieldKind::Button {
            let states = field.button_states(document).map_err(failure)?;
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

fn property(value: &JsValue, key: &str) -> Result<JsValue, JsError> {
    js_sys::Reflect::get(value, &JsValue::from_str(key))
        .map_err(|_| JsError::new(&format!("reading form data field `{key}`")))
}

fn optional_string(value: &JsValue, key: &str) -> Result<Option<String>, JsError> {
    if value.is_undefined() || value.is_null() {
        return Ok(None);
    }
    value
        .as_string()
        .map(Some)
        .ok_or_else(|| JsError::new(&format!("form data field `{key}` must be a string or null")))
}

#[wasm_bindgen]
impl PdfDocument {
    /// Export every AcroForm field as `{fields: [...]}` with the same shape as
    /// the CLI's `export-form-data` JSON.
    #[wasm_bindgen(js_name = exportFormData)]
    pub fn export_form_data(&self) -> Result<JsValue, JsError> {
        let data = self.document.form_data().map_err(failure)?;
        let fields = js_sys::Array::new();
        for field in data.fields {
            let object = js_sys::Object::new();
            set_optional(&object, "name", Some(&field.name));
            set_optional(&object, "kind", Some(field.kind.as_name()));
            set_optional(&object, "value", field.value.as_deref());
            let values = js_sys::Array::new();
            for value in &field.values {
                values.push(&JsValue::from_str(value));
            }
            let _ = js_sys::Reflect::set(&object, &JsValue::from_str("values"), &values.into());
            set_optional(&object, "default", field.default.as_deref());
            let choices = js_sys::Array::new();
            for choice in &field.choices {
                let entry = js_sys::Object::new();
                set_optional(&entry, "export", Some(&choice.export));
                set_optional(&entry, "display", Some(&choice.display));
                choices.push(&entry);
            }
            let _ = js_sys::Reflect::set(&object, &JsValue::from_str("choices"), &choices.into());
            fields.push(&object);
        }
        let root = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&root, &JsValue::from_str("fields"), &fields.into());
        Ok(root.into())
    }

    /// Import field values from the `{fields: [...]}` shape returned by
    /// `exportFormData`, applying them atomically and returning updated bytes.
    #[wasm_bindgen(js_name = importFormData)]
    pub fn import_form_data(
        &self,
        data: &JsValue,
        need_appearances: Option<bool>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let fields_value = property(data, "fields")?;
        if !js_sys::Array::is_array(&fields_value) {
            return Err(JsError::new("form data `fields` must be an array"));
        }
        let items = js_sys::Array::from(&fields_value);
        if items.length() > 65_536 {
            return Err(JsError::new("form data has more than 65536 fields"));
        }
        let mut fields = Vec::with_capacity(items.length() as usize);
        for index in 0..items.length() {
            let item = items.get(index);
            let path = format!("form data field {}", index + 1);
            let name = property(&item, "name")?
                .as_string()
                .ok_or_else(|| JsError::new(&format!("{path}: `name` must be a string")))?;
            let kind = property(&item, "kind")?
                .as_string()
                .ok_or_else(|| JsError::new(&format!("{path}: `kind` must be a string")))?;
            let kind = FieldKind::from_name(kind.as_bytes()).ok_or_else(|| {
                JsError::new(&format!(
                    "{path}: unknown kind `{kind}` (expected Tx, Btn, Ch or Sig)"
                ))
            })?;
            let value = optional_string(&property(&item, "value")?, "value")?;
            let values_value = property(&item, "values")?;
            let mut values = Vec::new();
            if !values_value.is_undefined() && !values_value.is_null() {
                if !js_sys::Array::is_array(&values_value) {
                    return Err(JsError::new(&format!(
                        "{path}: `values` must be an array of strings"
                    )));
                }
                let list = js_sys::Array::from(&values_value);
                for value_index in 0..list.length() {
                    let value = list.get(value_index).as_string().ok_or_else(|| {
                        JsError::new(&format!("{path}: `values` must hold strings"))
                    })?;
                    values.push(value);
                }
            }
            fields.push(FormDataField {
                name,
                kind,
                value,
                values,
                default: None,
                choices: Vec::new(),
            });
        }
        let mut edit = self.editable()?;
        edit.import_form_data_with_need_appearances(&FormData { fields }, need_appearances)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Export every AcroForm field as bounded FDF 1.2 bytes, the subset
    /// accepted by `importFormDataFdf`.
    #[wasm_bindgen(js_name = exportFormDataFdf)]
    pub fn export_form_data_fdf(&self) -> Result<js_sys::Uint8Array, JsError> {
        let data = self.document.form_data().map_err(failure)?;
        let bytes = data.to_fdf().map_err(failure)?;
        crate::u8_array(&bytes)
    }

    /// Import field values from FDF bytes produced by `exportFormDataFdf`,
    /// applying them atomically and returning updated bytes.
    #[wasm_bindgen(js_name = importFormDataFdf)]
    pub fn import_form_data_fdf(
        &self,
        bytes: &[u8],
        need_appearances: Option<bool>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let data = FormData::from_fdf(bytes).map_err(failure)?;
        let mut edit = self.editable()?;
        edit.import_form_data_with_need_appearances(&data, need_appearances)
            .map_err(failure)?;
        Self::saved(&edit)
    }
}

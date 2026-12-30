//! Complete AcroForm field metadata objects and document-level settings for
//! the wasm API.

use wasm_bindgen::prelude::*;

use crate::PdfDocument;
use crate::error::failure;

fn set_optional(object: &js_sys::Object, key: &str, value: Option<&str>) {
    let value = value.map_or(JsValue::NULL, JsValue::from_str);
    let _ = js_sys::Reflect::set(object, &JsValue::from_str(key), &value);
}

#[wasm_bindgen]
impl PdfDocument {
    /// Whether `/AcroForm /NeedAppearances` asks viewers to build appearances.
    #[wasm_bindgen(js_name = formNeedAppearances)]
    pub fn form_need_appearances(&self) -> Result<bool, JsError> {
        self.document.form_need_appearances().map_err(failure)
    }

    /// `/AcroForm /SigFlags` (0..=3: bit 1 signatures exist, bit 2 append only).
    #[wasm_bindgen(js_name = formSignatureFlags)]
    pub fn form_signature_flags(&self) -> Result<i32, JsError> {
        self.document
            .form_signature_flags()
            .map(|value| value as i32)
            .map_err(failure)
    }

    /// `/AcroForm /DR` default resources (Table 218): `/DR /Font` aliases with
    /// their object ids, subtypes, base fonts and encodings, and
    /// `/DR /ColorSpace` names.
    #[wasm_bindgen(js_name = formDefaultResources)]
    pub fn form_default_resources(&self) -> Result<JsValue, JsError> {
        let resources = self.document.form_default_resources().map_err(failure)?;
        let object = js_sys::Object::new();
        let fonts = js_sys::Array::new();
        for font in resources.fonts {
            let entry = js_sys::Object::new();
            set_optional(&entry, "alias", Some(&font.alias));
            let object_id = font.object_id.map_or(JsValue::NULL, |id| {
                JsValue::from_str(&format!("{} {}", id.number, id.generation))
            });
            let _ = js_sys::Reflect::set(&entry, &JsValue::from_str("objectId"), &object_id);
            set_optional(&entry, "subtype", font.subtype.as_deref());
            set_optional(&entry, "baseFont", font.base_font.as_deref());
            set_optional(&entry, "encoding", font.encoding.as_deref());
            fonts.push(&entry);
        }
        let color_spaces = js_sys::Array::new();
        for name in resources.color_spaces {
            color_spaces.push(&JsValue::from_str(&name));
        }
        let _ = js_sys::Reflect::set(&object, &JsValue::from_str("fonts"), &fonts);
        let _ = js_sys::Reflect::set(&object, &JsValue::from_str("colorSpaces"), &color_spaces);
        Ok(object.into())
    }

    /// Each choice field's `/TI` first-visible-option index in document order, or `null`.
    #[wasm_bindgen(js_name = formChoiceTopIndexes)]
    pub fn form_choice_top_indexes(&self) -> Result<js_sys::Array, JsError> {
        let indexes = self.document.form_choice_top_indexes().map_err(failure)?;
        let array = js_sys::Array::new();
        for index in indexes {
            let value = index.map_or(JsValue::NULL, |index| JsValue::from_f64(index as f64));
            array.push(&value);
        }
        Ok(array)
    }

    /// Complete metadata for every AcroForm field.
    #[wasm_bindgen(js_name = formFieldMetadata)]
    pub fn form_field_metadata(&self) -> Result<JsValue, JsError> {
        let fields = self.document.form_field_metadata().map_err(failure)?;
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

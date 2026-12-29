//! Wave 22 authoring and reading bindings: push-button fields, AcroForm
//! defaults, annotation rectangle differences and FreeText details.

use pdf2::FreeTextProperties;
use wasm_bindgen::prelude::*;

use super::failure;
use super::wave22_args::{color_arg, four_numbers, free_text_arg, push_button_arg, watermark_arg};
use crate::PdfDocument;

fn set(object: &js_sys::Object, key: &str, value: JsValue) {
    let _ = js_sys::Reflect::set(object, &JsValue::from_str(key), &value);
}

fn optional_string(value: Option<&str>) -> JsValue {
    value.map_or(JsValue::NULL, JsValue::from_str)
}

#[wasm_bindgen]
impl PdfDocument {
    /// Add a push-button field widget on the zero-based page.
    #[wasm_bindgen(js_name = addPushButtonField)]
    pub fn add_push_button_field(
        &self,
        index: usize,
        spec: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let (rect, spec) = push_button_arg(&spec)?;
        let mut edit = self.editable()?;
        edit.add_push_button_field(index, rect, &spec)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Read `/AcroForm /DA`, or null when absent.
    #[wasm_bindgen(js_name = formDefaultAppearance)]
    pub fn form_default_appearance(&self) -> Result<Option<String>, JsError> {
        self.document.form_default_appearance().map_err(failure)
    }

    /// Read `/AcroForm /Q`, or null when absent.
    #[wasm_bindgen(js_name = formDefaultQuadding)]
    pub fn form_default_quadding(&self) -> Result<Option<i32>, JsError> {
        self.document
            .form_default_quadding()
            .map(|value| value.map(|value| value as i32))
            .map_err(failure)
    }

    /// Set or clear `/AcroForm /DA` and return the updated PDF bytes.
    #[wasm_bindgen(js_name = setFormDefaultAppearance)]
    pub fn set_form_default_appearance(
        &self,
        appearance: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_form_default_appearance(appearance.as_deref())
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or replace `/AcroForm /DR /Font` `alias` with a standard Type 1
    /// base font and return the updated PDF bytes.
    #[wasm_bindgen(js_name = setFormDefaultFontAlias)]
    pub fn set_form_default_font_alias(
        &self,
        alias: &str,
        base_font: &str,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_form_default_font_alias(alias, base_font)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove one `/AcroForm /DR /Font` alias and return the updated PDF bytes.
    #[wasm_bindgen(js_name = removeFormDefaultFontAlias)]
    pub fn remove_form_default_font_alias(
        &self,
        alias: &str,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.remove_form_default_font_alias(alias)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear `/AcroForm /Q` and return the updated PDF bytes.
    #[wasm_bindgen(js_name = setFormDefaultQuadding)]
    pub fn set_form_default_quadding(
        &self,
        quadding: Option<i32>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_form_default_quadding(quadding).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear a text field's file-select flag.
    #[wasm_bindgen(js_name = setFieldFileSelect)]
    pub fn set_field_file_select(
        &self,
        field: &str,
        on: bool,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_field_file_select(field, on).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear a text field's do-not-spell-check flag.
    #[wasm_bindgen(js_name = setFieldDoNotSpellCheck)]
    pub fn set_field_do_not_spell_check(
        &self,
        field: &str,
        on: bool,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_field_do_not_spell_check(field, on)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear a text field's do-not-scroll flag.
    #[wasm_bindgen(js_name = setFieldDoNotScroll)]
    pub fn set_field_do_not_scroll(
        &self,
        field: &str,
        on: bool,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_field_do_not_scroll(field, on).map_err(failure)?;
        Self::saved(&edit)
    }

    /// The `/RD` rectangle differences of one page's annotations.
    #[wasm_bindgen(js_name = pageAnnotationRectDifferences)]
    pub fn page_annotation_rect_differences(&self, index: usize) -> Result<js_sys::Array, JsError> {
        let values = self
            .document
            .page_annotation_rect_differences(index)
            .map_err(failure)?;
        let array = js_sys::Array::new();
        for item in values {
            match item {
                Some(numbers) => {
                    let list = js_sys::Array::new();
                    for value in numbers {
                        list.push(&JsValue::from_f64(value));
                    }
                    array.push(&list);
                }
                None => {
                    array.push(&JsValue::NULL);
                }
            }
        }
        Ok(array)
    }

    /// Set or clear one annotation's `/RD` rectangle differences.
    #[wasm_bindgen(js_name = setAnnotationRectDifferences)]
    pub fn set_annotation_rect_differences(
        &self,
        index: usize,
        annotation_index: usize,
        differences: Option<js_sys::Array>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let values = match differences {
            Some(array) => Some(four_numbers(&array, "rectDifferences")?),
            None => None,
        };
        let mut edit = self.editable()?;
        edit.set_page_annotation_rect_differences(index, annotation_index, values)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Every FreeText annotation's details on one page.
    #[wasm_bindgen(js_name = freeTextAnnotations)]
    pub fn free_text_annotations(&self, index: usize) -> Result<js_sys::Array, JsError> {
        let items = self
            .document
            .free_text_annotations(index)
            .map_err(failure)?;
        let array = js_sys::Array::new();
        for item in items {
            let object = js_sys::Object::new();
            let id = item.id.map_or(JsValue::NULL, |id| {
                JsValue::from_str(&format!("{} {}", id.number, id.generation))
            });
            set(&object, "id", id);
            let rect = js_sys::Array::new();
            for value in [item.rect.x0, item.rect.y0, item.rect.x1, item.rect.y1] {
                rect.push(&JsValue::from_f64(value));
            }
            set(&object, "rect", rect.into());
            set(
                &object,
                "contents",
                optional_string(item.contents.as_deref()),
            );
            set(
                &object,
                "defaultAppearance",
                optional_string(item.default_appearance.as_deref()),
            );
            set(&object, "quadding", JsValue::from_f64(item.quadding as f64));
            set(&object, "intent", optional_string(item.intent.as_deref()));
            let callout = js_sys::Array::new();
            for (x, y) in item.callout {
                let pair = js_sys::Array::new();
                pair.push(&JsValue::from_f64(x));
                pair.push(&JsValue::from_f64(y));
                callout.push(&pair);
            }
            set(&object, "callout", callout.into());
            array.push(&object);
        }
        Ok(array)
    }

    /// Replace one FreeText annotation's `/DA`, `/Q`, `/IT` and `/CL`.
    #[wasm_bindgen(js_name = setFreeTextAnnotation)]
    pub fn set_free_text_annotation(
        &self,
        index: usize,
        annotation_index: usize,
        properties: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let properties = if properties.is_null() || properties.is_undefined() {
            FreeTextProperties::default()
        } else {
            free_text_arg(&properties)?
        };
        let mut edit = self.editable()?;
        edit.set_free_text_annotation(index, annotation_index, &properties)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Every `/Watermark` annotation's `/FixedPrint` entries and appearance
    /// presence on one page.
    #[wasm_bindgen(js_name = watermarkAnnotations)]
    pub fn watermark_annotations(&self, index: usize) -> Result<js_sys::Array, JsError> {
        let items = self
            .document
            .watermark_annotations(index)
            .map_err(failure)?;
        let array = js_sys::Array::new();
        for item in items {
            let object = js_sys::Object::new();
            let id = item.id.map_or(JsValue::NULL, |id| {
                JsValue::from_str(&format!("{} {}", id.number, id.generation))
            });
            set(&object, "id", id);
            let rect = js_sys::Array::new();
            for value in [item.rect.x0, item.rect.y0, item.rect.x1, item.rect.y1] {
                rect.push(&JsValue::from_f64(value));
            }
            set(&object, "rect", rect.into());
            let matrix = js_sys::Array::new();
            for value in item.matrix {
                matrix.push(&JsValue::from_f64(value));
            }
            set(&object, "matrix", matrix.into());
            set(&object, "horizontal", JsValue::from_f64(item.horizontal));
            set(&object, "vertical", JsValue::from_f64(item.vertical));
            set(
                &object,
                "hasAppearance",
                JsValue::from_bool(item.has_appearance),
            );
            array.push(&object);
        }
        Ok(array)
    }

    /// Add a `/Watermark` annotation drawing `text` in `color` over `rect`
    /// with a generated `/AP /N`; `properties` may set `matrix`, `horizontal`,
    /// `vertical` and `opacity`. Returns the updated PDF bytes.
    #[wasm_bindgen(js_name = addWatermarkAnnotation)]
    pub fn add_watermark_annotation(
        &self,
        index: usize,
        rect: js_sys::Array,
        text: &str,
        color: JsValue,
        properties: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let properties = watermark_arg(&properties)?;
        let mut edit = self.editable()?;
        edit.add_watermark_annotation(
            index,
            super::rect_arg(&rect)?,
            text,
            color_arg(&color)?,
            &properties,
        )
        .map_err(failure)?;
        Self::saved(&edit)
    }
}

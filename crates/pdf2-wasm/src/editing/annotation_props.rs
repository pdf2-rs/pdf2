//! Annotation visual and identity property bindings.

use pdf2::LineAnnotationProperties;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

use super::failure;
use super::wave11_args::{check_keys, field, optional_text, require_object};
use crate::PdfDocument;
use crate::editing::advanced::values::{MAX_ARRAY_ENTRIES, array_len};

fn set(object: &js_sys::Object, key: &str, value: JsValue) {
    let _ = js_sys::Reflect::set(object, &JsValue::from_str(key), &value);
}

fn optional_number_js(value: Option<f64>) -> JsValue {
    value.map_or(JsValue::NULL, JsValue::from_f64)
}

fn optional_string_js(value: Option<&str>) -> JsValue {
    value.map_or(JsValue::NULL, JsValue::from_str)
}

fn number_pair(pair: (f64, f64)) -> js_sys::Array {
    let array = js_sys::Array::new();
    array.push(&JsValue::from_f64(pair.0));
    array.push(&JsValue::from_f64(pair.1));
    array
}

fn line_point_arg(value: &JsValue, key: &str, path: &str) -> Result<(f64, f64), JsError> {
    let entry = field(value, key, path)?;
    let array: js_sys::Array = entry.dyn_into().map_err(|_| {
        JsError::new(&format!(
            "{path}: `{key}` must be an array of two finite numbers"
        ))
    })?;
    if array.length() != 2 {
        return Err(JsError::new(&format!(
            "{path}: `{key}` must be an array of two finite numbers"
        )));
    }
    let first = array
        .get(0)
        .as_f64()
        .filter(|value| value.is_finite())
        .ok_or_else(|| {
            JsError::new(&format!(
                "{path}: `{key}` must be an array of two finite numbers"
            ))
        })?;
    let second = array
        .get(1)
        .as_f64()
        .filter(|value| value.is_finite())
        .ok_or_else(|| {
            JsError::new(&format!(
                "{path}: `{key}` must be an array of two finite numbers"
            ))
        })?;
    Ok((first, second))
}

fn line_number_arg(value: &JsValue, key: &str, path: &str) -> Result<Option<f64>, JsError> {
    let entry = field(value, key, path)?;
    if entry.is_undefined() || entry.is_null() {
        return Ok(None);
    }
    entry
        .as_f64()
        .filter(|number| number.is_finite())
        .map(Some)
        .ok_or_else(|| JsError::new(&format!("{path}: `{key}` must be a finite number or null")))
}

fn line_caption_arg(value: &JsValue, path: &str) -> Result<Option<bool>, JsError> {
    let entry = field(value, "caption", path)?;
    if entry.is_undefined() || entry.is_null() {
        return Ok(None);
    }
    entry
        .as_bool()
        .map(Some)
        .ok_or_else(|| JsError::new(&format!("{path}: `caption` must be true, false or null")))
}

fn line_caption_offset_arg(value: &JsValue, path: &str) -> Result<Option<[f64; 2]>, JsError> {
    let entry = field(value, "captionOffset", path)?;
    if entry.is_undefined() || entry.is_null() {
        return Ok(None);
    }
    let array: js_sys::Array = entry.dyn_into().map_err(|_| {
        JsError::new(&format!(
            "{path}: `captionOffset` must be an array of two finite numbers"
        ))
    })?;
    if array.length() != 2 {
        return Err(JsError::new(&format!(
            "{path}: `captionOffset` must be an array of two finite numbers"
        )));
    }
    let horizontal = array
        .get(0)
        .as_f64()
        .filter(|number| number.is_finite())
        .ok_or_else(|| {
            JsError::new(&format!(
                "{path}: `captionOffset` must be an array of two finite numbers"
            ))
        })?;
    let vertical = array
        .get(1)
        .as_f64()
        .filter(|number| number.is_finite())
        .ok_or_else(|| {
            JsError::new(&format!(
                "{path}: `captionOffset` must be an array of two finite numbers"
            ))
        })?;
    Ok(Some([horizontal, vertical]))
}

fn line_properties_arg(value: &JsValue) -> Result<LineAnnotationProperties, JsError> {
    let path = "line";
    require_object(value, path)?;
    check_keys(
        value,
        &[
            "start",
            "end",
            "leaderLength",
            "leaderExtension",
            "leaderOffset",
            "caption",
            "captionPosition",
            "captionOffset",
        ],
        path,
    )?;
    Ok(LineAnnotationProperties {
        start: line_point_arg(value, "start", path)?,
        end: line_point_arg(value, "end", path)?,
        leader_length: line_number_arg(value, "leaderLength", path)?,
        leader_extension: line_number_arg(value, "leaderExtension", path)?,
        leader_offset: line_number_arg(value, "leaderOffset", path)?,
        caption: line_caption_arg(value, path)?,
        caption_position: optional_text(value, "captionPosition", path)?,
        caption_offset: line_caption_offset_arg(value, path)?,
    })
}

fn colour_arg(color: &js_sys::Array, what: &str) -> Result<[f64; 3], JsError> {
    if color.length() != 3 {
        return Err(JsError::new(&format!("{what} needs three components")));
    }
    let mut values = [0.0; 3];
    for (slot, item) in values.iter_mut().enumerate() {
        *item = color
            .get(slot as u32)
            .as_f64()
            .filter(|value| value.is_finite())
            .ok_or_else(|| JsError::new(&format!("{what} needs three numbers")))?;
    }
    Ok(values)
}

#[wasm_bindgen]
impl PdfDocument {
    /// Set or clear one annotation's `/NM` unique name and return the bytes.
    #[wasm_bindgen(js_name = setAnnotationUniqueName)]
    pub fn set_annotation_unique_name(
        &self,
        index: usize,
        annotation_index: usize,
        name: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_page_annotation_unique_name(index, annotation_index, name.as_deref())
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear one annotation's `/M` modification date and return the bytes.
    #[wasm_bindgen(js_name = setAnnotationModificationDate)]
    pub fn set_annotation_modification_date(
        &self,
        index: usize,
        annotation_index: usize,
        date: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_page_annotation_modification_date(index, annotation_index, date.as_deref())
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear one annotation's `/CreationDate` creation date and return the bytes.
    #[wasm_bindgen(js_name = setAnnotationCreationDate)]
    pub fn set_annotation_creation_date(
        &self,
        index: usize,
        annotation_index: usize,
        date: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_page_annotation_creation_date(index, annotation_index, date.as_deref())
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear one annotation's `/BM` blend mode and return the bytes.
    #[wasm_bindgen(js_name = setAnnotationBlendMode)]
    pub fn set_annotation_blend_mode(
        &self,
        index: usize,
        annotation_index: usize,
        mode: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_page_annotation_blend_mode(index, annotation_index, mode.as_deref())
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear one annotation's `/IC` interior colour and return the bytes.
    ///
    /// `color` is an `[r, g, b]` array with components in `0..=1`; `null`
    /// removes `/IC`.
    #[wasm_bindgen(js_name = setAnnotationInteriorColor)]
    pub fn set_annotation_interior_color(
        &self,
        index: usize,
        annotation_index: usize,
        color: Option<js_sys::Array>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let color = match color {
            Some(array) => Some(colour_arg(&array, "interior colour")?),
            None => None,
        };
        let mut edit = self.editable()?;
        edit.set_page_annotation_interior_color(index, annotation_index, color)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set one annotation's `/C` stroke or fill colour and return the bytes.
    ///
    /// `color` is an `[r, g, b]` array with components in `0..=1`. Only the
    /// annotation dictionary changes; an appearance stream already baked with
    /// the old colour is left alone.
    #[wasm_bindgen(js_name = setAnnotationColor)]
    pub fn set_annotation_color(
        &self,
        index: usize,
        annotation_index: usize,
        color: js_sys::Array,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let color = colour_arg(&color, "colour")?;
        let mut edit = self.editable()?;
        edit.set_page_annotation_color(index, annotation_index, color)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear one annotation's `/BS` border style and return the bytes.
    ///
    /// `width` and `style` are the `/BS /W` and `/BS /S` entries; `dashes` is
    /// the `/BS /D` array. Passing `null` for both width and style removes
    /// `/BS`.
    #[wasm_bindgen(js_name = setAnnotationBorderStyle)]
    pub fn set_annotation_border_style(
        &self,
        index: usize,
        annotation_index: usize,
        width: Option<f64>,
        style: Option<String>,
        dashes: js_sys::Array,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let length = array_len(&dashes, "annotation border dashes", MAX_ARRAY_ENTRIES)?;
        let mut dash_values = Vec::with_capacity(length);
        for index in 0..length {
            dash_values.push(
                dashes
                    .get(index as u32)
                    .as_f64()
                    .filter(|value| value.is_finite())
                    .ok_or_else(|| JsError::new("border dashes must be finite numbers"))?,
            );
        }
        let border = match (width, style) {
            (None, None) => None,
            (width, style) => Some(pdf2::AnnotationBorderStyle {
                width: width.unwrap_or(1.0),
                style: style.unwrap_or_else(|| "S".to_owned()),
                dashes: dash_values,
            }),
        };
        let mut edit = self.editable()?;
        edit.set_page_annotation_border_style(index, annotation_index, border.as_ref())
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Every `/Line` annotation's geometry and Table 178 caption options on one
    /// page, in `/Annots` order.
    #[wasm_bindgen(js_name = pageLineAnnotations)]
    pub fn page_line_annotations(&self, index: usize) -> Result<js_sys::Array, JsError> {
        let items = self
            .document
            .page_line_annotations(index)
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
            set(&object, "start", number_pair(item.start).into());
            set(&object, "end", number_pair(item.end).into());
            set(
                &object,
                "leaderLength",
                optional_number_js(item.leader_length),
            );
            set(
                &object,
                "leaderExtension",
                optional_number_js(item.leader_extension),
            );
            set(
                &object,
                "leaderOffset",
                optional_number_js(item.leader_offset),
            );
            set(&object, "caption", JsValue::from_bool(item.caption));
            set(
                &object,
                "captionPosition",
                optional_string_js(item.caption_position.as_deref()),
            );
            let offset = match item.caption_offset {
                Some([horizontal, vertical]) => {
                    let pair = js_sys::Array::new();
                    pair.push(&JsValue::from_f64(horizontal));
                    pair.push(&JsValue::from_f64(vertical));
                    pair.into()
                }
                None => JsValue::NULL,
            };
            set(&object, "captionOffset", offset);
            array.push(&object);
        }
        Ok(array)
    }

    /// Replace one `/Line` annotation's `/L` geometry and Table 178 caption
    /// options; omitted option fields clear their keys.
    #[wasm_bindgen(js_name = setLineAnnotationProperties)]
    pub fn set_line_annotation_properties(
        &self,
        index: usize,
        annotation_index: usize,
        properties: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let properties = line_properties_arg(&properties)?;
        let mut edit = self.editable()?;
        edit.set_page_annotation_line_properties(index, annotation_index, &properties)
            .map_err(failure)?;
        Self::saved(&edit)
    }
}

//! Wave 21 authoring bindings: signature fields, annotation rotation and
//! appearance characteristics, attachment parameters and outline colours.

use pdf2::{AnnotationAppearanceCharacteristics, AttachmentParameters, PdfDate};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

use super::failure;
use super::wave13_args::signature_field_arg;
use crate::PdfDocument;
use crate::error::failure_with_message;

fn set(object: &js_sys::Object, key: &str, value: JsValue) {
    let _ = js_sys::Reflect::set(object, &JsValue::from_str(key), &value);
}

fn field(value: &JsValue, key: &str, path: &str) -> Result<JsValue, JsError> {
    js_sys::Reflect::get(value, &JsValue::from_str(key))
        .map_err(|_| JsError::new(&format!("{path}: reading `{key}`")))
}

fn require_object(value: &JsValue, path: &str) -> Result<(), JsError> {
    if !value.is_object() || value.is_array() {
        return Err(JsError::new(&format!("{path} must be an object")));
    }
    Ok(())
}

fn check_keys(value: &JsValue, allowed: &[&str], path: &str) -> Result<(), JsError> {
    let keys = js_sys::Object::keys(value.unchecked_ref::<js_sys::Object>());
    if keys.length() as usize > 4096 {
        return Err(JsError::new(&format!("{path}: too many keys")));
    }
    for key in keys.iter() {
        let key = key
            .as_string()
            .ok_or_else(|| JsError::new(&format!("{path}: key must be a string")))?;
        if !allowed.contains(&key.as_str()) {
            return Err(JsError::new(&format!("{path}: unknown key `{key}`")));
        }
    }
    Ok(())
}

fn optional_integer(value: &JsValue, key: &str, path: &str) -> Result<Option<i64>, JsError> {
    let entry = field(value, key, path)?;
    if entry.is_undefined() || entry.is_null() {
        return Ok(None);
    }
    let number = entry
        .as_f64()
        .filter(|number| number.is_finite() && number.fract() == 0.0)
        .ok_or_else(|| JsError::new(&format!("{path}: `{key}` must be an integer or null")))?;
    Ok(Some(number as i64))
}

fn optional_text(value: &JsValue, key: &str, path: &str) -> Result<Option<String>, JsError> {
    let entry = field(value, key, path)?;
    if entry.is_undefined() || entry.is_null() {
        return Ok(None);
    }
    entry
        .as_string()
        .map(Some)
        .ok_or_else(|| JsError::new(&format!("{path}: `{key}` must be a string or null")))
}

fn color_array(value: &JsValue, path: &str) -> Result<Vec<f64>, JsError> {
    let array: js_sys::Array = value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new(&format!("{path} must be an array of numbers")))?;
    if array.length() as usize > 4096 {
        return Err(JsError::new(&format!("{path}: too many entries")));
    }
    let mut out = Vec::with_capacity(array.length() as usize);
    for index in 0..array.length() {
        let number = array
            .get(index)
            .as_f64()
            .filter(|number| number.is_finite())
            .ok_or_else(|| JsError::new(&format!("{path}[{index}] must be a finite number")))?;
        out.push(number);
    }
    Ok(out)
}

fn optional_color(value: &JsValue, key: &str, path: &str) -> Result<Option<Vec<f64>>, JsError> {
    let entry = field(value, key, path)?;
    if entry.is_undefined() || entry.is_null() {
        return Ok(None);
    }
    Ok(Some(color_array(&entry, &format!("{path}: `{key}`"))?))
}

fn checksum_arg(value: &JsValue, path: &str) -> Result<Option<Vec<u8>>, JsError> {
    let entry = field(value, "checksum", path)?;
    if entry.is_undefined() || entry.is_null() {
        return Ok(None);
    }
    if let Some(text) = entry.as_string() {
        let bytes = text.into_bytes();
        if bytes.len() > 64 {
            return Err(JsError::new(&format!(
                "{path}: `checksum` is longer than 64 bytes"
            )));
        }
        return Ok(Some(bytes));
    }
    let array: js_sys::Array = entry.dyn_into().map_err(|_| {
        JsError::new(&format!(
            "{path}: `checksum` must be a string or byte array"
        ))
    })?;
    if array.length() as usize > 64 {
        return Err(JsError::new(&format!(
            "{path}: `checksum` is longer than 64 bytes"
        )));
    }
    let mut out = Vec::with_capacity(array.length() as usize);
    for index in 0..array.length() {
        let number = array
            .get(index)
            .as_f64()
            .filter(|number| {
                number.is_finite() && number.fract() == 0.0 && (0.0..=255.0).contains(number)
            })
            .ok_or_else(|| {
                JsError::new(&format!(
                    "{path}: `checksum[{index}]` must be a byte (0..=255)"
                ))
            })?;
        out.push(number as u8);
    }
    Ok(Some(out))
}

fn date_arg(value: &JsValue, key: &str, path: &str) -> Result<Option<PdfDate>, JsError> {
    match optional_text(value, key, path)? {
        None => Ok(None),
        Some(text) => PdfDate::parse(&text).map(Some).map_err(|error| {
            failure_with_message(error, format!("{path}: `{key}` is not a valid PDF date"))
        }),
    }
}

fn appearance_arg(
    value: &JsValue,
    path: &str,
) -> Result<Option<AnnotationAppearanceCharacteristics>, JsError> {
    if value.is_undefined() || value.is_null() {
        return Ok(None);
    }
    require_object(value, path)?;
    check_keys(
        value,
        &["rotation", "borderColor", "backgroundColor", "caption"],
        path,
    )?;
    Ok(Some(AnnotationAppearanceCharacteristics {
        rotation: optional_integer(value, "rotation", path)?,
        border_color: optional_color(value, "borderColor", path)?,
        background_color: optional_color(value, "backgroundColor", path)?,
        caption: optional_text(value, "caption", path)?,
    }))
}

fn attachment_parameters_arg(value: &JsValue, path: &str) -> Result<AttachmentParameters, JsError> {
    require_object(value, path)?;
    check_keys(
        value,
        &[
            "subtype",
            "size",
            "creationDate",
            "modificationDate",
            "checksum",
        ],
        path,
    )?;
    let size = match field(value, "size", path)? {
        entry if entry.is_undefined() || entry.is_null() => None,
        entry => Some(
            entry
                .as_f64()
                .filter(|number| number.is_finite() && number.fract() == 0.0 && *number >= 0.0)
                .ok_or_else(|| {
                    JsError::new(&format!(
                        "{path}: `size` must be a non-negative integer or null"
                    ))
                })? as i64,
        ),
    };
    Ok(AttachmentParameters {
        subtype: optional_text(value, "subtype", path)?,
        size,
        creation_date: date_arg(value, "creationDate", path)?,
        modification_date: date_arg(value, "modificationDate", path)?,
        checksum: checksum_arg(value, path)?,
    })
}

fn optional_i64(value: Option<i64>) -> JsValue {
    value.map_or(JsValue::NULL, |number| JsValue::from_f64(number as f64))
}

fn color_js(value: &[f64]) -> JsValue {
    let array = js_sys::Array::new();
    for component in value {
        array.push(&JsValue::from_f64(*component));
    }
    array.into()
}

fn quad_points_arg(value: &JsValue, path: &str) -> Result<Option<Vec<(f64, f64)>>, JsError> {
    if value.is_undefined() || value.is_null() {
        return Ok(None);
    }
    let array: js_sys::Array = value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new(&format!("{path} must be an array of [x, y] pairs")))?;
    if array.length() as usize > 4096 {
        return Err(JsError::new(&format!("{path}: too many points")));
    }
    let mut points = Vec::with_capacity(array.length() as usize);
    for index in 0..array.length() {
        let pair: js_sys::Array = array
            .get(index)
            .dyn_into()
            .map_err(|_| JsError::new(&format!("{path}[{index}] must be an [x, y] pair")))?;
        if pair.length() != 2 {
            return Err(JsError::new(&format!(
                "{path}[{index}] must be an [x, y] pair"
            )));
        }
        let x = pair
            .get(0)
            .as_f64()
            .filter(|value| value.is_finite())
            .ok_or_else(|| JsError::new(&format!("{path}[{index}][0] must be a finite number")))?;
        let y = pair
            .get(1)
            .as_f64()
            .filter(|value| value.is_finite())
            .ok_or_else(|| JsError::new(&format!("{path}[{index}][1] must be a finite number")))?;
        points.push((x, y));
    }
    Ok(Some(points))
}

#[wasm_bindgen]
impl PdfDocument {
    /// Add a signature field widget on the zero-based page and return the
    /// incrementally updated bytes.
    #[wasm_bindgen(js_name = addSignatureField)]
    pub fn add_signature_field(
        &self,
        index: usize,
        spec: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let (rect, spec) = signature_field_arg(&spec, "signatureField")?;
        let mut edit = self.editable()?;
        edit.add_signature_field(index, rect, &spec)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Annotation `/Rotate` values in `/Annots` order; absent entries are
    /// `null`.
    #[wasm_bindgen(js_name = pageAnnotationRotations)]
    pub fn page_annotation_rotations(&self, index: usize) -> Result<JsValue, JsError> {
        let rotations = self
            .document
            .page_annotation_rotations(index)
            .map_err(failure)?;
        let array = js_sys::Array::new();
        for rotation in rotations {
            array.push(&optional_i64(rotation));
        }
        Ok(array.into())
    }

    /// Set or clear one annotation's `/Rotate`; `null` removes it and returns
    /// the updated bytes.
    #[wasm_bindgen(js_name = setAnnotationRotation)]
    pub fn set_annotation_rotation(
        &self,
        index: usize,
        annotation_index: usize,
        rotation: Option<i32>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_page_annotation_rotation(index, annotation_index, rotation.map(i64::from))
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Annotation `/MK` appearance characteristics in `/Annots` order; absent
    /// entries are `null`.
    #[wasm_bindgen(js_name = pageAnnotationAppearanceCharacteristics)]
    pub fn page_annotation_appearance_characteristics(
        &self,
        index: usize,
    ) -> Result<JsValue, JsError> {
        let values = self
            .document
            .page_annotation_appearance_characteristics(index)
            .map_err(failure)?;
        let array = js_sys::Array::new();
        for value in values {
            let Some(value) = value else {
                array.push(&JsValue::NULL);
                continue;
            };
            let object = js_sys::Object::new();
            set(&object, "rotation", optional_i64(value.rotation));
            set(
                &object,
                "borderColor",
                value
                    .border_color
                    .as_deref()
                    .map_or(JsValue::NULL, color_js),
            );
            set(
                &object,
                "backgroundColor",
                value
                    .background_color
                    .as_deref()
                    .map_or(JsValue::NULL, color_js),
            );
            set(
                &object,
                "caption",
                value
                    .caption
                    .as_deref()
                    .map_or(JsValue::NULL, JsValue::from_str),
            );
            array.push(&object.into());
        }
        Ok(array.into())
    }

    /// Set or clear one annotation's `/MK`; `null` removes it and returns the
    /// updated bytes.
    #[wasm_bindgen(js_name = setAnnotationAppearanceCharacteristics)]
    pub fn set_annotation_appearance_characteristics(
        &self,
        index: usize,
        annotation_index: usize,
        characteristics: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let parsed = appearance_arg(&characteristics, "annotationAppearance")?;
        let mut edit = self.editable()?;
        edit.set_page_annotation_appearance_characteristics(
            index,
            annotation_index,
            parsed.as_ref(),
        )
        .map_err(failure)?;
        Self::saved(&edit)
    }

    /// The `/Subtype` MIME type and `/Params` metadata of an embedded file, or
    /// `null` when no attachment has that name.
    #[wasm_bindgen(js_name = attachmentParameters)]
    pub fn attachment_parameters(&self, name: &str) -> Result<JsValue, JsError> {
        let Some(parameters) = self.document.attachment_parameters(name).map_err(failure)? else {
            return Ok(JsValue::NULL);
        };
        let object = js_sys::Object::new();
        set(
            &object,
            "subtype",
            parameters
                .subtype
                .as_deref()
                .map_or(JsValue::NULL, JsValue::from_str),
        );
        set(&object, "size", optional_i64(parameters.size));
        set(
            &object,
            "creationDate",
            parameters
                .creation_date
                .map(|date| JsValue::from_str(&date.format()))
                .unwrap_or(JsValue::NULL),
        );
        set(
            &object,
            "modificationDate",
            parameters
                .modification_date
                .map(|date| JsValue::from_str(&date.format()))
                .unwrap_or(JsValue::NULL),
        );
        set(
            &object,
            "checksum",
            parameters.checksum.map_or(JsValue::NULL, |bytes| {
                let array = js_sys::Array::new();
                for byte in bytes {
                    array.push(&JsValue::from_f64(f64::from(byte)));
                }
                array.into()
            }),
        );
        Ok(object.into())
    }

    /// Replace an embedded file's `/Subtype` and `/Params` and return the
    /// updated bytes.
    #[wasm_bindgen(js_name = setAttachmentParameters)]
    pub fn set_attachment_parameters(
        &self,
        name: &str,
        parameters: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let parsed = attachment_parameters_arg(&parameters, "attachmentParameters")?;
        let mut edit = self.editable()?;
        edit.set_attachment_parameters(name, &parsed)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set or clear one annotation's `/QuadPoints` quadrilateral coordinates
    /// (`[[x, y], ...]`, four corners per quad), or pass `null` to clear.
    /// Returns the incrementally updated bytes.
    #[wasm_bindgen(js_name = setAnnotationQuadPoints)]
    pub fn set_annotation_quad_points(
        &self,
        index: usize,
        annotation_index: usize,
        points: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let parsed = quad_points_arg(&points, "quadPoints")?;
        let mut edit = self.editable()?;
        edit.set_page_annotation_quad_points(index, annotation_index, parsed.as_deref())
            .map_err(failure)?;
        Self::saved(&edit)
    }
}

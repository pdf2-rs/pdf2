//! Wave 20 editing bindings: form reset, document-level piece information,
//! attachment renaming and the caret, redact and squiggly annotations.

use pdf2::RedactProperties;

use super::wave11_args::{array, check_keys, field, optional_text, require_object};
use super::{failure, rect_arg};
use crate::PdfDocument;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

fn set(object: &js_sys::Object, key: &str, value: JsValue) {
    let _ = js_sys::Reflect::set(object, &JsValue::from_str(key), &value);
}

fn redact_arg(value: &JsValue) -> Result<RedactProperties, JsError> {
    let path = "redact";
    require_object(value, path)?;
    check_keys(
        value,
        &[
            "overlayText",
            "defaultAppearance",
            "quadding",
            "fillColor",
            "repeat",
        ],
        path,
    )?;
    let quadding = match field(value, "quadding", path)? {
        entry if entry.is_undefined() || entry.is_null() => None,
        entry => {
            let number = entry
                .as_f64()
                .filter(|number| number.is_finite() && number.fract() == 0.0)
                .ok_or_else(|| JsError::new(&format!("{path}: `quadding` must be an integer")))?;
            if !(0.0..=2.0).contains(&number) {
                return Err(JsError::new(&format!(
                    "{path}: `quadding` must be 0, 1 or 2"
                )));
            }
            Some(number as i64)
        }
    };
    let fill_color = match field(value, "fillColor", path)? {
        entry if entry.is_undefined() || entry.is_null() => Vec::new(),
        entry => {
            let items = array(&entry, &format!("{path}.fillColor"))?;
            if items.length() != 3 {
                return Err(JsError::new(&format!(
                    "{path}: `fillColor` needs three colour components"
                )));
            }
            let mut color = Vec::with_capacity(3);
            for index in 0..3 {
                let component = items
                    .get(index)
                    .as_f64()
                    .filter(|value| value.is_finite() && (0.0..=1.0).contains(value))
                    .ok_or_else(|| {
                        JsError::new(&format!("{path}: `fillColor` components must be in 0..=1"))
                    })?;
                color.push(component);
            }
            color
        }
    };
    let repeat = match field(value, "repeat", path)? {
        entry if entry.is_undefined() || entry.is_null() => None,
        entry => Some(
            entry
                .as_bool()
                .ok_or_else(|| JsError::new(&format!("{path}: `repeat` must be true or false")))?,
        ),
    };
    Ok(RedactProperties {
        overlay_text: optional_text(value, "overlayText", path)?,
        default_appearance: optional_text(value, "defaultAppearance", path)?,
        quadding,
        fill_color,
        repeat,
    })
}

fn color_arg(value: &JsValue, name: &str) -> Result<[f64; 3], JsError> {
    let array: js_sys::Array = value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new(&format!("`{name}` must be [r, g, b]")))?;
    if array.length() != 3 {
        return Err(JsError::new(&format!(
            "`{name}` needs three colour components"
        )));
    }
    let mut color = [0.0; 3];
    for (index, slot) in color.iter_mut().enumerate() {
        *slot = array
            .get(index as u32)
            .as_f64()
            .ok_or_else(|| JsError::new(&format!("`{name}` components must be numbers")))?;
    }
    Ok(color)
}

#[wasm_bindgen]
impl PdfDocument {
    /// Add a `/Squiggly` markup annotation and return the updated PDF bytes.
    #[wasm_bindgen(js_name = addSquigglyAnnotation)]
    pub fn add_squiggly_annotation(
        &self,
        index: usize,
        rect: js_sys::Array,
        color: JsValue,
        contents: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.add_squiggly_annotation(
            index,
            rect_arg(&rect)?,
            color_arg(&color, "color")?,
            contents.as_deref(),
        )
        .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Add a `/Caret` annotation and return the updated PDF bytes.
    #[wasm_bindgen(js_name = addCaretAnnotation)]
    pub fn add_caret_annotation(
        &self,
        index: usize,
        rect: js_sys::Array,
        color: JsValue,
        contents: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.add_caret_annotation(
            index,
            rect_arg(&rect)?,
            color_arg(&color, "color")?,
            contents.as_deref(),
        )
        .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Add a `/Redact` annotation with a filled box and optional overlay text.
    #[wasm_bindgen(js_name = addRedactAnnotation)]
    pub fn add_redact_annotation(
        &self,
        index: usize,
        rect: js_sys::Array,
        color: JsValue,
        overlay_text: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.add_redact_annotation(
            index,
            rect_arg(&rect)?,
            color_arg(&color, "color")?,
            overlay_text.as_deref(),
        )
        .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Every Redact annotation's details on one page.
    #[wasm_bindgen(js_name = redactAnnotations)]
    pub fn redact_annotations(&self, index: usize) -> Result<js_sys::Array, JsError> {
        let items = self.document.redact_annotations(index).map_err(failure)?;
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
                "overlayText",
                item.overlay_text
                    .as_deref()
                    .map_or(JsValue::NULL, JsValue::from_str),
            );
            set(
                &object,
                "defaultAppearance",
                item.default_appearance
                    .as_deref()
                    .map_or(JsValue::NULL, JsValue::from_str),
            );
            set(&object, "quadding", JsValue::from_f64(item.quadding as f64));
            let fill_color = js_sys::Array::new();
            for component in item.fill_color {
                fill_color.push(&JsValue::from_f64(component));
            }
            set(&object, "fillColor", fill_color.into());
            set(
                &object,
                "repeat",
                item.repeat.map_or(JsValue::NULL, JsValue::from_bool),
            );
            array.push(&object);
        }
        Ok(array)
    }

    /// Replace one Redact annotation's `/OverlayText`, `/DA`, `/Q`, `/IC` and
    /// `/Repeat`.
    #[wasm_bindgen(js_name = setRedactAnnotation)]
    pub fn set_redact_annotation(
        &self,
        index: usize,
        annotation_index: usize,
        properties: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let properties = if properties.is_null() || properties.is_undefined() {
            RedactProperties::default()
        } else {
            redact_arg(&properties)?
        };
        let mut edit = self.editable()?;
        edit.set_redact_annotation(index, annotation_index, &properties)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Reset one form field to its `/DV` default and return the updated bytes.
    #[wasm_bindgen(js_name = resetFormField)]
    pub fn reset_form_field(&self, field: &str) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.reset_form_field(field).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Reset every form field to its `/DV` default and return the updated bytes.
    #[wasm_bindgen(js_name = resetForm)]
    pub fn reset_form(&self) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.reset_form().map_err(failure)?;
        Self::saved(&edit)
    }

    /// Rename an embedded file and return the updated PDF bytes.
    #[wasm_bindgen(js_name = renameAttachment)]
    pub fn rename_attachment(
        &self,
        name: &str,
        new_name: &str,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.rename_attachment(name, new_name).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Set one catalog `/PieceInfo` application entry and return the bytes.
    #[wasm_bindgen(js_name = setDocumentPiece)]
    pub fn set_document_piece(
        &self,
        application: &str,
        last_modified: Option<String>,
        private: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let date = match last_modified.as_deref() {
            Some(text) => Some(pdf2::PdfDate::parse(text).map_err(failure)?),
            None => None,
        };
        let private = private.map(|text| {
            let mut string = pdf2::PdfString::literal(Vec::new());
            string.set_text_value(&text);
            pdf2::Object::String(string)
        });
        let mut edit = self.editable()?;
        edit.set_document_piece(application, date.as_ref(), private)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove one catalog `/PieceInfo` application entry.
    #[wasm_bindgen(js_name = clearDocumentPiece)]
    pub fn clear_document_piece(&self, application: &str) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_document_piece(application).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove the catalog `/PieceInfo` dictionary.
    #[wasm_bindgen(js_name = clearDocumentPieceInfo)]
    pub fn clear_document_piece_info(&self) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_document_piece_info().map_err(failure)?;
        Self::saved(&edit)
    }

    /// The catalog `/PieceInfo` entries as
    /// `{application, lastModified, privateType}` objects.
    #[wasm_bindgen(js_name = documentPieces)]
    pub fn document_pieces(&self) -> Result<JsValue, JsError> {
        let pieces = self.document.document_piece_info().map_err(failure)?;
        let out = js_sys::Array::new();
        for piece in pieces {
            let object = js_sys::Object::new();
            set(
                &object,
                "application",
                JsValue::from_str(&piece.application),
            );
            set(
                &object,
                "lastModified",
                piece
                    .last_modified
                    .as_ref()
                    .map_or(JsValue::NULL, |date| JsValue::from_str(&date.format())),
            );
            set(
                &object,
                "privateType",
                piece
                    .private_type
                    .as_deref()
                    .map_or(JsValue::NULL, JsValue::from_str),
            );
            out.push(&object);
        }
        Ok(out.into())
    }
}

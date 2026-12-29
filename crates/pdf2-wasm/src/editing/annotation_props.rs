//! Annotation visual and identity property bindings.

use wasm_bindgen::prelude::*;

use super::failure;
use crate::PdfDocument;
use crate::editing::advanced::values::{MAX_ARRAY_ENTRIES, array_len};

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
}

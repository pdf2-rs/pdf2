//! Authoring bindings for annotations, page content, and attachment
//! relationships.
//!
//! Like [`super`], every method returns the complete incrementally updated PDF
//! bytes and leaves the receiver unchanged. Rectangles are `[x0, y0, x1, y1]`,
//! colours are `[r, g, b]` components in `0..=1`, and page content arguments
//! accept either a JavaScript string or a `Uint8Array`.

use super::{failure, rect_arg};
use crate::PdfDocument;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

/// Decode page content supplied as a string or a `Uint8Array`.
pub(crate) fn content_bytes(value: &JsValue) -> Result<Vec<u8>, JsError> {
    if let Some(text) = value.as_string() {
        return Ok(text.into_bytes());
    }
    if let Ok(bytes) = value.clone().dyn_into::<js_sys::Uint8Array>() {
        return Ok(bytes.to_vec());
    }
    Err(JsError::new(
        "page content must be a string or a Uint8Array",
    ))
}

fn color_arg(value: &js_sys::Array, name: &str) -> Result<[f64; 3], JsError> {
    if value.length() != 3 {
        return Err(JsError::new(&format!(
            "`{name}` needs three colour components"
        )));
    }
    let mut color = [0.0; 3];
    for (index, slot) in color.iter_mut().enumerate() {
        *slot = value
            .get(index as u32)
            .as_f64()
            .ok_or_else(|| JsError::new(&format!("`{name}` components must be numbers")))?;
    }
    Ok(color)
}

fn fill_arg(value: &JsValue) -> Result<Option<[f64; 3]>, JsError> {
    if value.is_null() || value.is_undefined() {
        return Ok(None);
    }
    let array: js_sys::Array = value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new("`fill` must be [r, g, b] or null"))?;
    Ok(Some(color_arg(&array, "fill")?))
}

fn point_arg(value: &js_sys::Array, name: &str) -> Result<(f64, f64), JsError> {
    if value.length() != 2 {
        return Err(JsError::new(&format!("`{name}` needs two coordinates")));
    }
    let mut point = [0.0; 2];
    for (index, slot) in point.iter_mut().enumerate() {
        *slot = value
            .get(index as u32)
            .as_f64()
            .ok_or_else(|| JsError::new(&format!("`{name}` coordinates must be numbers")))?;
    }
    Ok((point[0], point[1]))
}

#[wasm_bindgen]
impl PdfDocument {
    /// Add a `/Highlight` markup annotation over `rect` and return the updated
    /// PDF bytes. `contents` becomes the annotation's `/Contents` note.
    #[wasm_bindgen(js_name = addHighlightAnnotation)]
    pub fn add_highlight_annotation(
        &self,
        index: usize,
        rect: js_sys::Array,
        color: js_sys::Array,
        contents: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.add_highlight_annotation(
            index,
            rect_arg(&rect)?,
            color_arg(&color, "color")?,
            contents.as_deref(),
        )
        .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Add an `/Underline` markup annotation under `rect` and return the
    /// updated PDF bytes.
    #[wasm_bindgen(js_name = addUnderlineAnnotation)]
    pub fn add_underline_annotation(
        &self,
        index: usize,
        rect: js_sys::Array,
        color: js_sys::Array,
        contents: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.add_underline_annotation(
            index,
            rect_arg(&rect)?,
            color_arg(&color, "color")?,
            contents.as_deref(),
        )
        .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Add a `/StrikeOut` markup annotation across `rect` and return the
    /// updated PDF bytes.
    #[wasm_bindgen(js_name = addStrikeoutAnnotation)]
    pub fn add_strikeout_annotation(
        &self,
        index: usize,
        rect: js_sys::Array,
        color: js_sys::Array,
        contents: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.add_strikeout_annotation(
            index,
            rect_arg(&rect)?,
            color_arg(&color, "color")?,
            contents.as_deref(),
        )
        .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Add a sticky-note `/Text` annotation with `contents` and return the
    /// updated PDF bytes.
    #[wasm_bindgen(js_name = addTextAnnotation)]
    pub fn add_text_annotation(
        &self,
        index: usize,
        rect: js_sys::Array,
        contents: &str,
        color: js_sys::Array,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.add_text_annotation(
            index,
            rect_arg(&rect)?,
            contents,
            color_arg(&color, "color")?,
        )
        .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Add a `/FreeText` annotation drawing `contents` in Helvetica at
    /// `fontSize` points and return the updated PDF bytes.
    #[wasm_bindgen(js_name = addFreeTextAnnotation)]
    pub fn add_free_text_annotation(
        &self,
        index: usize,
        rect: js_sys::Array,
        contents: &str,
        font_size: f64,
        color: js_sys::Array,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.add_free_text_annotation(
            index,
            rect_arg(&rect)?,
            contents,
            font_size,
            color_arg(&color, "color")?,
        )
        .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Add a `/Square` annotation stroked in `stroke`, optionally filled with
    /// `fill`, and return the updated PDF bytes.
    #[wasm_bindgen(js_name = addSquareAnnotation)]
    pub fn add_square_annotation(
        &self,
        index: usize,
        rect: js_sys::Array,
        stroke: js_sys::Array,
        fill: JsValue,
        width: f64,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.add_square_annotation(
            index,
            rect_arg(&rect)?,
            color_arg(&stroke, "stroke")?,
            fill_arg(&fill)?,
            width,
        )
        .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Add a `/Popup` annotation linked to parent annotation `parentIndex`
    /// with `rect` and the `/Open` state, and return the updated PDF bytes.
    #[wasm_bindgen(js_name = addPopupAnnotation)]
    pub fn add_popup_annotation(
        &self,
        page_index: usize,
        parent_annotation_index: usize,
        rect: js_sys::Array,
        open: bool,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.add_popup_annotation(page_index, parent_annotation_index, rect_arg(&rect)?, open)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Add a `/Circle` annotation stroked in `stroke`, optionally filled with
    /// `fill`, and return the updated PDF bytes.
    #[wasm_bindgen(js_name = addCircleAnnotation)]
    pub fn add_circle_annotation(
        &self,
        index: usize,
        rect: js_sys::Array,
        stroke: js_sys::Array,
        fill: JsValue,
        width: f64,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.add_circle_annotation(
            index,
            rect_arg(&rect)?,
            color_arg(&stroke, "stroke")?,
            fill_arg(&fill)?,
            width,
        )
        .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Add a `/Line` annotation from `start` to `end`, each `[x, y]`, and
    /// return the updated PDF bytes.
    #[wasm_bindgen(js_name = addLineAnnotation)]
    pub fn add_line_annotation(
        &self,
        index: usize,
        start: js_sys::Array,
        end: js_sys::Array,
        color: js_sys::Array,
        width: f64,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.add_line_annotation(
            index,
            point_arg(&start, "start")?,
            point_arg(&end, "end")?,
            color_arg(&color, "color")?,
            width,
        )
        .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Flatten every visible annotation appearance on page `index` into the
    /// page content and return the updated PDF bytes.
    #[wasm_bindgen(js_name = flattenPageAnnotations)]
    pub fn flatten_page_annotations(&self, index: usize) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.flatten_page_annotations(index).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Attach an embedded file with an optional `/AFRelationship` name and
    /// return the updated PDF bytes.
    #[wasm_bindgen(js_name = attachFileWithRelationship)]
    pub fn attach_file_with_relationship(
        &self,
        name: &str,
        data: &[u8],
        description: Option<String>,
        relationship: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.attach_file_with_relationship(
            name,
            data,
            description.as_deref(),
            relationship.as_deref(),
        )
        .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Attach an embedded file, associate it with page `index` through the
    /// page's `/AF` array, and return the updated PDF bytes.
    #[wasm_bindgen(js_name = attachFileToPage)]
    pub fn attach_file_to_page(
        &self,
        index: usize,
        name: &str,
        data: &[u8],
        description: Option<String>,
        relationship: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.attach_file_to_page(
            index,
            name,
            data,
            description.as_deref(),
            relationship.as_deref(),
        )
        .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Attach an embedded file, associate it with annotation `annotation` on
    /// zero-based page `index` through the annotation's `/AF` array, and
    /// return the updated PDF bytes.
    #[wasm_bindgen(js_name = attachFileToAnnotation)]
    pub fn attach_file_to_annotation(
        &self,
        index: usize,
        annotation: usize,
        name: &str,
        data: &[u8],
        description: Option<String>,
        relationship: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.attach_file_to_annotation(
            index,
            annotation,
            name,
            data,
            description.as_deref(),
            relationship.as_deref(),
        )
        .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Replace an existing attachment's data and metadata and return the
    /// updated PDF bytes.
    #[wasm_bindgen(js_name = updateAttachment)]
    pub fn update_attachment(
        &self,
        name: &str,
        data: &[u8],
        description: Option<String>,
        relationship: Option<String>,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.update_attachment(name, data, description.as_deref(), relationship.as_deref())
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove the association between page `index` and the file named `name`
    /// from the page's `/AF` array, keeping the embedded file itself, and
    /// return the updated PDF bytes.
    #[wasm_bindgen(js_name = removePageAttachment)]
    pub fn remove_page_attachment(
        &self,
        index: usize,
        name: &str,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.remove_page_attachment(index, name).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove the association between annotation `annotation` on zero-based
    /// page `index` and the file named `name` from the annotation's `/AF`
    /// array, keeping the embedded file itself, and return the updated PDF
    /// bytes.
    #[wasm_bindgen(js_name = removeAnnotationAttachment)]
    pub fn remove_annotation_attachment(
        &self,
        index: usize,
        annotation: usize,
        name: &str,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.remove_annotation_attachment(index, annotation, name)
            .map_err(failure)?;
        Self::saved(&edit)
    }
}

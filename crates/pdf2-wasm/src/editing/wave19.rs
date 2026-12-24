//! Wave 19 editing bindings: file-attachment and stamp annotations, form-field
//! rename and single named-destination authoring.

use super::failure;
use super::rect_arg;
use crate::PdfDocument;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

fn set(object: &js_sys::Object, key: &str, value: JsValue) {
    let _ = js_sys::Reflect::set(object, &JsValue::from_str(key), &value);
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

fn optional_string(value: &Option<String>) -> JsValue {
    value.as_deref().map_or(JsValue::NULL, JsValue::from_str)
}

#[wasm_bindgen]
impl PdfDocument {
    /// Embed `data` as attachment `name` and add a `/FileAttachment`
    /// annotation over `rect` (`[x0, y0, x1, y1]`) in `color`; returns the
    /// incrementally updated PDF bytes.
    #[wasm_bindgen(js_name = addFileAttachmentAnnotation)]
    pub fn add_file_attachment_annotation(
        &self,
        index: usize,
        rect: js_sys::Array,
        name: &str,
        data: &[u8],
        description: Option<String>,
        color: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.add_file_attachment_annotation(
            index,
            rect_arg(&rect)?,
            name,
            data,
            description.as_deref(),
            color_arg(&color, "color")?,
        )
        .map_err(failure)?;
        Self::saved(&edit)
    }

    /// A page's `/FileAttachment` annotations as objects
    /// `{annotation, icon, filename, contents, rect, bytes, data}`.
    #[wasm_bindgen(js_name = fileAttachmentAnnotations)]
    pub fn file_attachment_annotations(&self, index: usize) -> Result<JsValue, JsError> {
        let items = self
            .document
            .file_attachment_annotations(index)
            .map_err(failure)?;
        let out = js_sys::Array::new();
        for item in items {
            let object = js_sys::Object::new();
            set(
                &object,
                "annotation",
                JsValue::from_f64(item.annotation_index as f64),
            );
            set(&object, "icon", optional_string(&item.icon));
            set(&object, "filename", optional_string(&item.filename));
            set(&object, "contents", optional_string(&item.contents));
            let rect = js_sys::Array::new();
            for value in [item.rect.x0, item.rect.y0, item.rect.x1, item.rect.y1] {
                rect.push(&JsValue::from_f64(value));
            }
            set(&object, "rect", rect.into());
            set(&object, "bytes", JsValue::from_f64(item.data.len() as f64));
            let data = js_sys::Uint8Array::from(item.data.as_slice());
            set(&object, "data", data.into());
            out.push(&object);
        }
        Ok(out.into())
    }

    /// Add a `/Stamp` annotation showing `name` over `rect` in `color`, with
    /// optional `contents`, and return the updated PDF bytes.
    #[wasm_bindgen(js_name = addStampAnnotation)]
    pub fn add_stamp_annotation(
        &self,
        index: usize,
        rect: js_sys::Array,
        name: &str,
        contents: Option<String>,
        color: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.add_stamp_annotation(
            index,
            rect_arg(&rect)?,
            name,
            contents.as_deref(),
            color_arg(&color, "color")?,
        )
        .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Rename the form field `name` to the terminal segment `newName` and
    /// return the updated PDF bytes.
    #[wasm_bindgen(js_name = renameFormField)]
    pub fn rename_form_field(
        &self,
        name: &str,
        new_name: &str,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.rename_form_field(name, new_name).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Add or replace one named destination (`{name, page}` or
    /// `{name, destination}`) and return the updated PDF bytes.
    #[wasm_bindgen(js_name = setNamedDestination)]
    pub fn set_named_destination(&self, entry: JsValue) -> Result<js_sys::Uint8Array, JsError> {
        let list = js_sys::Array::new();
        list.push(&entry);
        let parsed = super::advanced::outline::named_destinations_arg(&list.into())?;
        let Some(entry) = parsed.first() else {
            return Err(JsError::new("setNamedDestination needs one destination"));
        };
        let mut edit = self.editable()?;
        edit.set_named_destination(entry).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove the named destination `name` and return the updated PDF bytes.
    #[wasm_bindgen(js_name = removeNamedDestination)]
    pub fn remove_named_destination(&self, name: &str) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.remove_named_destination(name).map_err(failure)?;
        Self::saved(&edit)
    }
}

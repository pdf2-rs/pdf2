//! Complete annotation detail objects for the wasm API.

use wasm_bindgen::prelude::*;

use crate::PdfDocument;
use crate::error::failure;

fn set_optional(object: &js_sys::Object, key: &str, value: Option<&str>) {
    let value = value.map_or(JsValue::NULL, JsValue::from_str);
    let _ = js_sys::Reflect::set(object, &JsValue::from_str(key), &value);
}

fn associated_file_value(file: &pdf2::AssociatedFile) -> JsValue {
    let object = js_sys::Object::new();
    set_optional(&object, "filename", file.filename.as_deref());
    set_optional(&object, "description", file.description.as_deref());
    set_optional(&object, "relationship", file.relationship.as_deref());
    let stream = file.stream.map_or(JsValue::NULL, |id| {
        JsValue::from_str(&format!("{} {}", id.number, id.generation))
    });
    let _ = js_sys::Reflect::set(&object, &JsValue::from_str("stream"), &stream);
    object.into()
}

fn appearance_for_role(
    document: &pdf2::Document,
    page_index: usize,
    annotation_index: usize,
    role: pdf2::AppearanceRole,
) -> Result<JsValue, JsError> {
    match document
        .page_annotation_appearance_role(page_index, annotation_index, role)
        .map_err(failure)?
    {
        Some(appearance) => appearance_value(&appearance),
        None => Ok(JsValue::NULL),
    }
}

fn appearance_value(appearance: &pdf2::AnnotationAppearance) -> Result<JsValue, JsError> {
    let object = js_sys::Object::new();
    set_optional(&object, "state", appearance.state.as_deref());
    let stream = JsValue::from_str(&format!(
        "{} {}",
        appearance.stream.number, appearance.stream.generation
    ));
    let _ = js_sys::Reflect::set(&object, &JsValue::from_str("stream"), &stream);
    let bbox = appearance.bbox.map_or(JsValue::NULL, crate::rect_value);
    let _ = js_sys::Reflect::set(&object, &JsValue::from_str("bbox"), &bbox);
    let matrix = js_sys::Array::new();
    for value in appearance.matrix {
        matrix.push(&JsValue::from_f64(value));
    }
    let _ = js_sys::Reflect::set(&object, &JsValue::from_str("matrix"), &matrix);
    let data = crate::u8_array(&appearance.data)?.into();
    let _ = js_sys::Reflect::set(&object, &JsValue::from_str("data"), &data);
    Ok(object.into())
}

#[wasm_bindgen]
impl PdfDocument {
    /// Complete annotation records for one page, in `/Annots` order.
    #[wasm_bindgen(js_name = pageAnnotationDetails)]
    pub fn page_annotation_details(&self, index: usize) -> Result<JsValue, JsError> {
        let details = self
            .document
            .page_annotation_details(index)
            .map_err(failure)?;
        let array = js_sys::Array::new();
        for item in details {
            let object = js_sys::Object::new();
            let id = item.id.map_or(JsValue::NULL, |id| {
                JsValue::from_str(&format!("{} {}", id.number, id.generation))
            });
            let _ = js_sys::Reflect::set(&object, &JsValue::from_str("id"), &id);
            set_optional(&object, "subtype", Some(&item.subtype));
            let rect = js_sys::Array::new();
            for value in [item.rect.x0, item.rect.y0, item.rect.x1, item.rect.y1] {
                rect.push(&JsValue::from_f64(value));
            }
            let _ = js_sys::Reflect::set(&object, &JsValue::from_str("rect"), &rect);
            set_optional(&object, "contents", item.contents.as_deref());
            set_optional(&object, "title", item.title.as_deref());
            set_optional(&object, "subject", item.subject.as_deref());
            set_optional(&object, "uniqueName", item.unique_name.as_deref());
            let date = item
                .modification_date
                .map(|date| pdf2::PdfDate::format(&date));
            set_optional(&object, "modificationDate", date.as_deref());
            for (key, value) in [("flags", item.flags as f64), ("opacity", item.opacity)] {
                let value = JsValue::from_f64(value);
                let _ = js_sys::Reflect::set(&object, &JsValue::from_str(key), &value);
            }
            let width = item.border_width.map_or(JsValue::NULL, JsValue::from_f64);
            let _ = js_sys::Reflect::set(&object, &JsValue::from_str("borderWidth"), &width);
            for (key, values) in [
                ("borderDashes", item.border_dashes),
                ("colour", item.colour),
            ] {
                let list = js_sys::Array::new();
                for value in values {
                    list.push(&JsValue::from_f64(value));
                }
                let _ = js_sys::Reflect::set(&object, &JsValue::from_str(key), &list);
            }
            let quads = js_sys::Array::new();
            for (x, y) in item.quad_points {
                let pair = js_sys::Array::new();
                pair.push(&JsValue::from_f64(x));
                pair.push(&JsValue::from_f64(y));
                quads.push(&pair);
            }
            let _ = js_sys::Reflect::set(&object, &JsValue::from_str("quadPoints"), &quads);
            array.push(&object);
        }
        Ok(array.into())
    }

    /// Associated files of annotation `annotation` on zero-based page `index`
    /// as objects with filename, description, relationship and stream.
    #[wasm_bindgen(js_name = pageAnnotationAssociatedFiles)]
    pub fn page_annotation_associated_files(
        &self,
        index: usize,
        annotation: usize,
    ) -> Result<js_sys::Array, JsError> {
        let files = self
            .document
            .page_annotation_associated_files(index, annotation)
            .map_err(failure)?;
        let array = js_sys::Array::new();
        for file in &files {
            array.push(&associated_file_value(file));
        }
        Ok(array)
    }

    /// Decoded bytes of one annotation associated file as a Uint8Array.
    #[wasm_bindgen(js_name = pageAnnotationAssociatedFileData)]
    pub fn page_annotation_associated_file_data(
        &self,
        index: usize,
        annotation: usize,
        file_index: usize,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let files = self
            .document
            .page_annotation_associated_files(index, annotation)
            .map_err(failure)?;
        let Some(file) = files.get(file_index) else {
            return Err(JsError::new(&format!(
                "no annotation associated file at index {file_index}"
            )));
        };
        let data = self.document.associated_file_data(file).map_err(failure)?;
        crate::u8_array(data.as_slice())
    }

    /// One annotation's selected normal appearance as `{state, stream, bbox,
    /// matrix, data}`, or `null` when it has no selected `/AP /N` stream.
    ///
    /// `stream` is the appearance stream's object id as `"number generation"`,
    /// `bbox` is `[x0, y0, x1, y1]` or `null`, `matrix` is six numbers and
    /// `data` is the decoded stream payload as a `Uint8Array`. State selection
    /// follows `/AS` from `/AP /N` state dictionaries; an out-of-range page or
    /// annotation index and malformed `/AP` shapes throw a structured error.
    #[wasm_bindgen(js_name = pageAnnotationAppearance)]
    pub fn page_annotation_appearance(
        &self,
        page_index: usize,
        annotation_index: usize,
    ) -> Result<JsValue, JsError> {
        appearance_for_role(
            &self.document,
            page_index,
            annotation_index,
            pdf2::AppearanceRole::Normal,
        )
    }

    /// One annotation's selected appearance for `role` as `{state, stream,
    /// bbox, matrix, data}`, or `null` when the annotation has no selected
    /// stream for that role.
    ///
    /// `role` is `"normal"` for `/AP /N`, `"rollover"` for `/AP /R` or
    /// `"down"` for `/AP /D`; any other string throws. State selection and
    /// malformed `/AP` refusals match `pageAnnotationAppearance`, and
    /// `"normal"` returns the same object as that method.
    #[wasm_bindgen(js_name = pageAnnotationAppearanceRole)]
    pub fn page_annotation_appearance_role(
        &self,
        page_index: usize,
        annotation_index: usize,
        role: &str,
    ) -> Result<JsValue, JsError> {
        let role = match role {
            "normal" => pdf2::AppearanceRole::Normal,
            "rollover" => pdf2::AppearanceRole::Rollover,
            "down" => pdf2::AppearanceRole::Down,
            _ => {
                return Err(JsError::new(&format!(
                    "appearance role must be normal, rollover or down, got {role:?}"
                )));
            }
        };
        appearance_for_role(&self.document, page_index, annotation_index, role)
    }
}

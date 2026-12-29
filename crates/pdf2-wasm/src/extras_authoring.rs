//! Inspection and editing bindings for catalog `/MarkInfo`, page-level XMP
//! metadata, structured page-label ranges and editing parity with the core
//! authoring API.

use pdf2::{MetadataExtras, MetadataFields};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

use crate::PdfDocument;
use crate::editing::args::mark_info;
use crate::editing::failure;

fn set_field(object: &js_sys::Object, key: &str, value: &JsValue) {
    let _ = js_sys::Reflect::set(object, &JsValue::from_str(key), value);
}

fn optional_string(object: &js_sys::Object, key: &str, value: Option<&str>) {
    let value = value.map_or(JsValue::NULL, JsValue::from_str);
    set_field(object, key, &value);
}

/// Render structured XMP fields and extras as the shared JavaScript object
/// returned by `metadataFields` and `pageMetadataFields`.
pub(crate) fn metadata_fields_value(
    fields: &pdf2::XmpMetadata,
    extras: &MetadataExtras,
) -> JsValue {
    let object = js_sys::Object::new();
    for (key, value) in [
        ("title", fields.title.as_deref()),
        ("creator", fields.creator.as_deref()),
        ("description", fields.description.as_deref()),
        ("producer", fields.producer.as_deref()),
        ("creationDate", fields.creation_date.as_deref()),
        ("modificationDate", fields.modification_date.as_deref()),
        ("language", extras.language.as_deref()),
    ] {
        crate::set_optional(&object, key, value);
    }
    let keywords = js_sys::Array::new();
    for keyword in &extras.keywords {
        keywords.push(&JsValue::from_str(keyword));
    }
    let _ = js_sys::Reflect::set(&object, &JsValue::from_str("keywords"), &keywords.into());
    object.into()
}

fn metadata_fields_arg(
    fields: &mut MetadataFields,
    extras: &mut MetadataExtras,
    value: &JsValue,
) -> Result<(), JsError> {
    if !value.is_object() || value.is_array() {
        return Err(JsError::new("metadata fields must be an object"));
    }
    let object: js_sys::Object = value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new("metadata fields must be an object"))?;
    for key in js_sys::Object::keys(&object).iter() {
        let name = key.as_string().unwrap_or_default();
        let item =
            js_sys::Reflect::get(value, &key).map_err(|_| JsError::new("reading metadata"))?;
        if item.is_undefined() {
            continue;
        }
        if name == "keywords" {
            if item.is_null() {
                extras.keywords.clear();
                continue;
            }
            let array: js_sys::Array = item
                .dyn_into()
                .map_err(|_| JsError::new("metadata field `keywords` must be an array or null"))?;
            let mut keywords = Vec::with_capacity(array.length() as usize);
            for entry in array.iter() {
                let text = entry
                    .as_string()
                    .ok_or_else(|| JsError::new("metadata keywords must be strings"))?;
                keywords.push(text);
            }
            extras.keywords = keywords;
            continue;
        }
        if name == "language" {
            if item.is_null() {
                extras.language = None;
            } else if let Some(text) = item.as_string() {
                extras.language = Some(text);
            } else {
                return Err(JsError::new(
                    "metadata field `language` must be a string or null",
                ));
            }
            continue;
        }
        let slot = match name.as_str() {
            "title" => &mut fields.title,
            "creator" => &mut fields.creator,
            "description" => &mut fields.description,
            "producer" => &mut fields.producer,
            "creationDate" => &mut fields.creation_date,
            "modificationDate" => &mut fields.modification_date,
            other => return Err(JsError::new(&format!("unknown metadata field `{other}`"))),
        };
        if item.is_null() {
            *slot = None;
        } else if let Some(text) = item.as_string() {
            *slot = Some(text);
        } else {
            return Err(JsError::new(&format!(
                "metadata field `{name}` must be a string or null"
            )));
        }
    }
    Ok(())
}

#[wasm_bindgen]
impl PdfDocument {
    /// The catalog `/MarkInfo` flags as `{marked, suspects, userProperties}`,
    /// or `null` when the catalog has no `/MarkInfo` entry.
    #[wasm_bindgen(js_name = markInfo)]
    pub fn mark_info(&self) -> Result<JsValue, JsError> {
        let Some(info) = self.document.mark_info().map_err(failure)? else {
            return Ok(JsValue::NULL);
        };
        let object = js_sys::Object::new();
        set_field(&object, "marked", &JsValue::from_bool(info.marked));
        set_field(&object, "suspects", &JsValue::from_bool(info.suspects));
        set_field(
            &object,
            "userProperties",
            &JsValue::from_bool(info.user_properties),
        );
        Ok(object.into())
    }

    /// Page `index`'s XMP metadata packet as a `Uint8Array`, or `null`.
    #[wasm_bindgen(js_name = pageMetadata)]
    pub fn page_metadata(&self, index: usize) -> Result<JsValue, JsError> {
        match self.document.page_metadata(index).map_err(failure)? {
            Some(bytes) => Ok(crate::u8_array(&bytes)?.into()),
            None => Ok(JsValue::NULL),
        }
    }

    /// Page `index`'s structured XMP metadata fields as an object, or `null`
    /// when the page has no `/Metadata` stream.
    #[wasm_bindgen(js_name = pageMetadataFields)]
    pub fn page_metadata_fields(&self, index: usize) -> Result<JsValue, JsError> {
        let Some(fields) = self.document.page_metadata_fields(index).map_err(failure)? else {
            return Ok(JsValue::NULL);
        };
        let extras = self
            .document
            .page_metadata_extras(index)
            .map_err(failure)?
            .unwrap_or_default();
        Ok(metadata_fields_value(&fields, &extras))
    }

    /// The document's structured `/PageLabels` rules as objects:
    /// `{start, style, prefix, first}` sorted by `start`; empty when absent.
    #[wasm_bindgen(js_name = pageLabelRanges)]
    pub fn page_label_ranges(&self) -> Result<JsValue, JsError> {
        let ranges = self.document.page_label_ranges().map_err(failure)?;
        let array = js_sys::Array::new();
        for range in ranges {
            let object = js_sys::Object::new();
            set_field(&object, "start", &JsValue::from_f64(range.start as f64));
            optional_string(&object, "style", range.style.as_deref());
            optional_string(&object, "prefix", range.prefix.as_deref());
            set_field(&object, "first", &JsValue::from_f64(range.first as f64));
            array.push(&object);
        }
        Ok(array.into())
    }

    /// Replace the catalog's `/MarkInfo` flags and return the updated bytes.
    #[wasm_bindgen(js_name = setMarkInfo)]
    pub fn set_mark_info(&self, info: JsValue) -> Result<js_sys::Uint8Array, JsError> {
        let parsed = mark_info(&info)?;
        let mut edit = self.editable()?;
        edit.set_mark_info(&parsed).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove the catalog's `/MarkInfo` dictionary and return the updated
    /// bytes.
    #[wasm_bindgen(js_name = clearMarkInfo)]
    pub fn clear_mark_info(&self) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_mark_info().map_err(failure)?;
        Self::saved(&edit)
    }

    /// Attach an XMP metadata packet to page `index` and return the bytes.
    #[wasm_bindgen(js_name = setPageMetadata)]
    pub fn set_page_metadata(
        &self,
        index: usize,
        xmp: &[u8],
    ) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.set_page_metadata(index, xmp).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove page `index`'s `/Metadata` entry and return the updated bytes.
    #[wasm_bindgen(js_name = clearPageMetadata)]
    pub fn clear_page_metadata(&self, index: usize) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_page_metadata(index).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Update structured XMP fields (title, creator, description, producer,
    /// creationDate, modificationDate), keeping unmentioned fields.
    #[wasm_bindgen(js_name = setMetadataFields)]
    pub fn set_metadata_fields(&self, fields: JsValue) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        let mut current = edit
            .base()
            .metadata_fields()
            .map_err(failure)?
            .unwrap_or_default();
        let mut extras = edit
            .base()
            .metadata_extras()
            .map_err(failure)?
            .unwrap_or_default();
        metadata_fields_arg(&mut current, &mut extras, &fields)?;
        edit.set_metadata_with_extras(&current, &extras)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Flatten every page's annotations into page content and return the bytes.
    #[wasm_bindgen(js_name = flattenAllAnnotations)]
    pub fn flatten_all_annotations(&self) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.flatten_all_annotations().map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove all `/PieceInfo` application entries from page `index`.
    #[wasm_bindgen(js_name = clearPagePieceInfo)]
    pub fn clear_page_piece_info(&self, index: usize) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_page_piece_info(index).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Replace the catalog's `/Extensions` dictionary and return the bytes.
    #[wasm_bindgen(js_name = setDeveloperExtensions)]
    pub fn set_developer_extensions(
        &self,
        extensions: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let parsed = crate::builder::authoring_extra::extensions_arg(&extensions)?;
        let mut edit = self.editable()?;
        edit.set_developer_extensions(&parsed).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove the catalog's `/Extensions` dictionary and return the bytes.
    #[wasm_bindgen(js_name = clearDeveloperExtensions)]
    pub fn clear_developer_extensions(&self) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_developer_extensions().map_err(failure)?;
        Self::saved(&edit)
    }

    /// Replace the catalog's `/OutputIntents` array and return the bytes.
    #[wasm_bindgen(js_name = setOutputIntents)]
    pub fn set_output_intents(&self, intents: JsValue) -> Result<js_sys::Uint8Array, JsError> {
        let parsed = crate::builder::authoring_extra::output_intents_arg(&intents)?;
        let mut edit = self.editable()?;
        edit.set_output_intents(&parsed).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove the catalog's `/OutputIntents` array and return the bytes.
    #[wasm_bindgen(js_name = clearOutputIntents)]
    pub fn clear_output_intents(&self) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_output_intents().map_err(failure)?;
        Self::saved(&edit)
    }
}

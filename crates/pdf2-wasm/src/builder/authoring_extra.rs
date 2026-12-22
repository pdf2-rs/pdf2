//! PDF 2.0 catalog and page-presentation authoring on [`PdfBuilder`]:
//! developer extensions, output intents, catalog associated files, page
//! transitions, durations and tab order.

use pdf2::{DeveloperExtension, OutputIntentEntry};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

use super::PdfBuilder;
use crate::editing::failure;

const MAX_ARRAY_ENTRIES: usize = 4096;

/// Largest ICC profile copied from JavaScript, matching the library's cap.
const MAX_PROFILE_BYTES: usize = 16 << 20;

fn field(value: &JsValue, key: &str) -> Result<JsValue, JsError> {
    js_sys::Reflect::get(value, &JsValue::from_str(key))
        .map_err(|_| JsError::new(&format!("reading `{key}`")))
}

fn require_object(value: &JsValue, path: &str) -> Result<(), JsError> {
    if !value.is_object() || value.is_array() {
        return Err(JsError::new(&format!("{path} must be an object")));
    }
    Ok(())
}

fn check_keys(value: &JsValue, path: &str, allowed: &[&str]) -> Result<(), JsError> {
    let object: js_sys::Object = value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new(&format!("{path} must be an object")))?;
    for key in js_sys::Object::keys(&object).iter() {
        let name = key.as_string().unwrap_or_default();
        if !allowed.contains(&name.as_str()) {
            return Err(JsError::new(&format!("{path}: unknown field `{name}`")));
        }
    }
    Ok(())
}

fn required_text(value: &JsValue, key: &str, path: &str) -> Result<String, JsError> {
    let field = field(value, key)?;
    if field.is_undefined() {
        return Err(JsError::new(&format!("{path}: missing `{key}`")));
    }
    field
        .as_string()
        .ok_or_else(|| JsError::new(&format!("{path}: `{key}` must be a string")))
}

fn optional_text(value: &JsValue, key: &str, path: &str) -> Result<Option<String>, JsError> {
    let field = field(value, key)?;
    if field.is_undefined() || field.is_null() {
        return Ok(None);
    }
    field
        .as_string()
        .map(Some)
        .ok_or_else(|| JsError::new(&format!("{path}: `{key}` must be a string or null")))
}

fn optional_integer(value: &JsValue, key: &str, path: &str) -> Result<Option<i64>, JsError> {
    let field = field(value, key)?;
    if field.is_undefined() || field.is_null() {
        return Ok(None);
    }
    let number = field
        .as_f64()
        .filter(|value| value.is_finite() && value.fract() == 0.0)
        .filter(|value| *value >= i64::MIN as f64 && *value < i64::MAX as f64)
        .ok_or_else(|| JsError::new(&format!("{path}: `{key}` must be an integer or null")))?;
    Ok(Some(number as i64))
}

fn parse_array(value: &JsValue, path: &str) -> Result<js_sys::Array, JsError> {
    if !value.is_array() {
        return Err(JsError::new(&format!("{path} must be an array of objects")));
    }
    let array: js_sys::Array = value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new(&format!("{path} must be an array of objects")))?;
    if array.length() as usize > MAX_ARRAY_ENTRIES {
        return Err(JsError::new(&format!(
            "{path}: too many entries ({} > {MAX_ARRAY_ENTRIES})",
            array.length()
        )));
    }
    Ok(array)
}

pub(crate) fn extensions_arg(value: &JsValue) -> Result<Vec<DeveloperExtension>, JsError> {
    let array = parse_array(value, "developer extensions")?;
    let mut out = Vec::with_capacity(array.length() as usize);
    for index in 0..array.length() {
        let path = format!("developer extension {}", index + 1);
        let item = array.get(index);
        require_object(&item, &path)?;
        check_keys(
            &item,
            &path,
            &["developer", "baseVersion", "extensionLevel"],
        )?;
        out.push(DeveloperExtension {
            developer: required_text(&item, "developer", &path)?,
            base_version: optional_text(&item, "baseVersion", &path)?,
            extension_level: optional_integer(&item, "extensionLevel", &path)?,
        });
    }
    Ok(out)
}

pub(crate) fn output_intents_arg(value: &JsValue) -> Result<Vec<OutputIntentEntry>, JsError> {
    let array = parse_array(value, "output intents")?;
    let mut out = Vec::with_capacity(array.length() as usize);
    for index in 0..array.length() {
        let path = format!("output intent {}", index + 1);
        let item = array.get(index);
        require_object(&item, &path)?;
        check_keys(
            &item,
            &path,
            &[
                "subtype",
                "outputConditionIdentifier",
                "outputCondition",
                "registryName",
                "info",
                "profile",
                "profileComponents",
            ],
        )?;
        let profile_field = field(&item, "profile")?;
        let profile = if profile_field.is_undefined() || profile_field.is_null() {
            None
        } else {
            let bytes: js_sys::Uint8Array = profile_field.clone().dyn_into().map_err(|_| {
                JsError::new(&format!("{path}: `profile` must be a Uint8Array or null"))
            })?;
            let length = usize::try_from(bytes.length()).unwrap_or(usize::MAX);
            if length > MAX_PROFILE_BYTES {
                return Err(JsError::new(&format!(
                    "{path}: `profile` is {length} bytes, over the {MAX_PROFILE_BYTES}-byte limit"
                )));
            }
            Some(bytes.to_vec())
        };
        out.push(OutputIntentEntry {
            subtype: required_text(&item, "subtype", &path)?,
            output_condition_identifier: optional_text(&item, "outputConditionIdentifier", &path)?,
            output_condition: optional_text(&item, "outputCondition", &path)?,
            registry_name: optional_text(&item, "registryName", &path)?,
            info: optional_text(&item, "info", &path)?,
            profile,
            profile_components: optional_integer(&item, "profileComponents", &path)?,
        });
    }
    Ok(out)
}

#[wasm_bindgen]
impl PdfBuilder {
    /// Replace the catalog's `/Extensions` dictionary.
    ///
    /// `extensions` is an array of `{developer, baseVersion?,
    /// extensionLevel?}` objects matching `extensions()`; an empty array
    /// clears the entry. Invalid or duplicate prefixes and negative levels
    /// throw without changing the builder.
    #[wasm_bindgen(js_name = setDeveloperExtensions)]
    pub fn set_developer_extensions(&mut self, extensions: JsValue) -> Result<(), JsError> {
        let parsed = extensions_arg(&extensions)?;
        self.builder
            .set_developer_extensions(&parsed)
            .map_err(failure)
    }

    /// Remove the catalog's `/Extensions` dictionary, if present.
    #[wasm_bindgen(js_name = clearDeveloperExtensions)]
    pub fn clear_developer_extensions(&mut self) -> Result<(), JsError> {
        self.builder.clear_developer_extensions().map_err(failure)
    }

    /// Replace the catalog's `/OutputIntents` array.
    ///
    /// Each entry is `{subtype, outputConditionIdentifier?, outputCondition?,
    /// registryName?, info?, profile?, profileComponents?}` where `profile` is
    /// a `Uint8Array` embedded as `/DestOutputProfile` and `profileComponents`
    /// is its `/N` (1, 3 or 4). An empty array clears the entry.
    #[wasm_bindgen(js_name = setOutputIntents)]
    pub fn set_output_intents(&mut self, intents: JsValue) -> Result<(), JsError> {
        let parsed = output_intents_arg(&intents)?;
        self.builder.set_output_intents(&parsed).map_err(failure)
    }

    /// Remove the catalog's `/OutputIntents` array, if present.
    #[wasm_bindgen(js_name = clearOutputIntents)]
    pub fn clear_output_intents(&mut self) -> Result<(), JsError> {
        self.builder.clear_output_intents().map_err(failure)
    }

    /// Embed `data` and associate it with the document catalog through `/AF`.
    ///
    /// The file is also added to `/Names /EmbeddedFiles`. A duplicate name,
    /// empty relationship or invalid file name throws without changing the
    /// builder.
    #[wasm_bindgen(js_name = attachFileToDocument)]
    pub fn attach_file_to_document(
        &mut self,
        name: &str,
        data: &[u8],
        description: Option<String>,
        relationship: Option<String>,
    ) -> Result<(), JsError> {
        self.builder
            .attach_file_to_document(name, data, description.as_deref(), relationship.as_deref())
            .map_err(failure)
    }

    /// Set or clear a page's `/Trans` transition style and duration.
    #[wasm_bindgen(js_name = setPageTransition)]
    pub fn set_page_transition(
        &mut self,
        index: usize,
        style: Option<String>,
        duration: Option<f64>,
    ) -> Result<(), JsError> {
        self.builder
            .set_page_transition(index, style.as_deref(), duration)
            .map_err(failure)
    }

    /// Remove a page's `/Trans` transition dictionary.
    #[wasm_bindgen(js_name = clearPageTransition)]
    pub fn clear_page_transition(&mut self, index: usize) -> Result<(), JsError> {
        self.builder.clear_page_transition(index).map_err(failure)
    }

    /// Set or clear a page's `/Dur` automatic-advance duration in seconds.
    #[wasm_bindgen(js_name = setPageDuration)]
    pub fn set_page_duration(&mut self, index: usize, seconds: Option<f64>) -> Result<(), JsError> {
        self.builder
            .set_page_duration(index, seconds)
            .map_err(failure)
    }

    /// Remove a page's `/Dur` automatic-advance duration.
    #[wasm_bindgen(js_name = clearPageDuration)]
    pub fn clear_page_duration(&mut self, index: usize) -> Result<(), JsError> {
        self.builder.clear_page_duration(index).map_err(failure)
    }

    /// Set or clear a page's `/Tabs` order name (`R`, `C`, `S` or `A`).
    #[wasm_bindgen(js_name = setPageTabOrder)]
    pub fn set_page_tab_order(
        &mut self,
        index: usize,
        order: Option<String>,
    ) -> Result<(), JsError> {
        self.builder
            .set_page_tab_order(index, order.as_deref())
            .map_err(failure)
    }

    /// Remove a page's `/Tabs` order name.
    #[wasm_bindgen(js_name = clearPageTabOrder)]
    pub fn clear_page_tab_order(&mut self, index: usize) -> Result<(), JsError> {
        self.builder.clear_page_tab_order(index).map_err(failure)
    }
}

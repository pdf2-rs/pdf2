//! Page prepress `/BoxColorInfo` and `/SeparationInfo` bindings
//! (§14.11.2.2 Table 396, §14.11.4 Table 400).

use pdf2::{BoxColorInfo, BoxStyle, Object, SeparationInfo};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

use crate::PdfDocument;
use crate::editing::advanced::values::js_to_pdf;
use crate::editing::failure;

fn set(object: &js_sys::Object, key: &str, value: JsValue) {
    let _ = js_sys::Reflect::set(object, &JsValue::from_str(key), &value);
}

fn number_array(values: &[f64]) -> JsValue {
    let array = js_sys::Array::new();
    for value in values {
        array.push(&JsValue::from_f64(*value));
    }
    array.into()
}

fn box_style_value(style: &BoxStyle) -> JsValue {
    let object = js_sys::Object::new();
    set(&object, "color", number_array(&style.color));
    set(&object, "width", JsValue::from_f64(style.width));
    set(&object, "style", JsValue::from_str(&style.style));
    set(&object, "dash", number_array(&style.dash));
    object.into()
}

fn box_color_info_value(info: &BoxColorInfo) -> JsValue {
    let object = js_sys::Object::new();
    set(
        &object,
        "mediaBox",
        info.media_box
            .as_ref()
            .map_or(JsValue::NULL, box_style_value),
    );
    set(
        &object,
        "cropBox",
        info.crop_box
            .as_ref()
            .map_or(JsValue::NULL, box_style_value),
    );
    set(
        &object,
        "bleedBox",
        info.bleed_box
            .as_ref()
            .map_or(JsValue::NULL, box_style_value),
    );
    set(
        &object,
        "trimBox",
        info.trim_box
            .as_ref()
            .map_or(JsValue::NULL, box_style_value),
    );
    set(
        &object,
        "artBox",
        info.art_box.as_ref().map_or(JsValue::NULL, box_style_value),
    );
    object.into()
}

fn pdf_object_value(object: &Object, depth: usize) -> JsValue {
    if depth > 64 {
        return JsValue::NULL;
    }
    match object {
        Object::Null => JsValue::NULL,
        Object::Boolean(flag) => JsValue::from_bool(*flag),
        Object::Integer(value) => JsValue::from_f64(*value as f64),
        Object::Real(value) => JsValue::from_f64(*value),
        Object::String(text) => JsValue::from_str(&text.text_value()),
        Object::Name(name) => JsValue::from_str(&String::from_utf8_lossy(name)),
        Object::Array(items) => {
            let array = js_sys::Array::new();
            for item in items {
                array.push(&pdf_object_value(item, depth + 1));
            }
            array.into()
        }
        Object::Dictionary(dict) => {
            let object = js_sys::Object::new();
            for (key, value) in dict.iter() {
                set(
                    &object,
                    &String::from_utf8_lossy(key),
                    pdf_object_value(value, depth + 1),
                );
            }
            object.into()
        }
        Object::Stream(_) | Object::Reference(_) => JsValue::NULL,
    }
}

fn separation_info_value(info: &SeparationInfo) -> JsValue {
    let object = js_sys::Object::new();
    let pages = js_sys::Array::new();
    for page in &info.pages {
        pages.push(&JsValue::from_f64(*page as f64));
    }
    set(&object, "pages", pages.into());
    set(
        &object,
        "deviceColorant",
        JsValue::from_str(&info.device_colorant),
    );
    let color_space = match &info.color_space {
        Some(items) => {
            let array = js_sys::Array::new();
            for item in items {
                array.push(&pdf_object_value(item, 1));
            }
            array.into()
        }
        None => JsValue::NULL,
    };
    set(&object, "colorSpace", color_space);
    object.into()
}

fn field(value: &JsValue, key: &str, path: &str) -> Result<JsValue, JsError> {
    js_sys::Reflect::get(value, &JsValue::from_str(key))
        .map_err(|_| JsError::new(&format!("{path}: reading `{key}`")))
}

fn require_object(value: &JsValue, path: &str) -> Result<js_sys::Object, JsError> {
    if !value.is_object() || value.is_array() {
        return Err(JsError::new(&format!("{path} must be an object")));
    }
    value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new(&format!("{path} must be an object")))
}

fn check_fields(object: &js_sys::Object, allowed: &[&str], path: &str) -> Result<(), JsError> {
    for key in js_sys::Object::keys(object).iter() {
        let name = key.as_string().unwrap_or_default();
        if !allowed.contains(&name.as_str()) {
            return Err(JsError::new(&format!("{path}: unknown field `{name}`")));
        }
    }
    Ok(())
}

fn finite_numbers(value: &JsValue, path: &str) -> Result<Vec<f64>, JsError> {
    let array: js_sys::Array = value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new(&format!("{path} must be an array of numbers")))?;
    let length = array.length() as usize;
    if length > 4096 {
        return Err(JsError::new(&format!(
            "{path}: too many entries ({length}, limit 4096)"
        )));
    }
    let mut out = Vec::with_capacity(length);
    for index in 0..length {
        let number = array
            .get(index as u32)
            .as_f64()
            .filter(|value| value.is_finite())
            .ok_or_else(|| JsError::new(&format!("{path}[{index}] must be a finite number")))?;
        out.push(number);
    }
    Ok(out)
}

fn box_style_arg(value: &JsValue, path: &str) -> Result<BoxStyle, JsError> {
    let object = require_object(value, path)?;
    check_fields(&object, &["color", "width", "style", "dash"], path)?;
    let mut style = BoxStyle::default();
    let color = field(value, "color", path)?;
    if !color.is_undefined() && !color.is_null() {
        let values = finite_numbers(&color, &format!("{path}: `color`"))?;
        if values.len() != 3 {
            return Err(JsError::new(&format!(
                "{path}: `color` must be three finite numbers"
            )));
        }
        style.color = [values[0], values[1], values[2]];
    }
    let width = field(value, "width", path)?;
    if !width.is_undefined() && !width.is_null() {
        style.width = width
            .as_f64()
            .filter(|value| value.is_finite())
            .ok_or_else(|| JsError::new(&format!("{path}: `width` must be a finite number")))?;
    }
    let line_style = field(value, "style", path)?;
    if !line_style.is_undefined() && !line_style.is_null() {
        style.style = line_style
            .as_string()
            .ok_or_else(|| JsError::new(&format!("{path}: `style` must be a string")))?;
    }
    let dash = field(value, "dash", path)?;
    if !dash.is_undefined() && !dash.is_null() {
        style.dash = finite_numbers(&dash, &format!("{path}: `dash`"))?;
    }
    Ok(style)
}

pub(crate) fn box_color_info_arg(value: &JsValue) -> Result<BoxColorInfo, JsError> {
    let path = "box color info";
    let object = require_object(value, path)?;
    check_fields(
        &object,
        &["mediaBox", "cropBox", "bleedBox", "trimBox", "artBox"],
        path,
    )?;
    let option = |key: &str| -> Result<Option<BoxStyle>, JsError> {
        let item = field(value, key, path)?;
        if item.is_undefined() || item.is_null() {
            Ok(None)
        } else {
            box_style_arg(&item, &format!("{path}.{key}")).map(Some)
        }
    };
    Ok(BoxColorInfo {
        media_box: option("mediaBox")?,
        crop_box: option("cropBox")?,
        bleed_box: option("bleedBox")?,
        trim_box: option("trimBox")?,
        art_box: option("artBox")?,
    })
}

fn name_arg(value: &JsValue, path: &str) -> Result<Object, JsError> {
    value
        .as_string()
        .map(|name| Object::Name(name.into_bytes()))
        .ok_or_else(|| JsError::new(&format!("{path} must be a string")))
}

fn colorant_names_arg(value: &JsValue, path: &str) -> Result<Object, JsError> {
    let array: js_sys::Array = value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new(&format!("{path} must be an array of strings")))?;
    let length = array.length() as usize;
    if length > 4096 {
        return Err(JsError::new(&format!(
            "{path}: too many entries ({length}, limit 4096)"
        )));
    }
    let mut items = Vec::with_capacity(length);
    for index in 0..length {
        items.push(name_arg(
            &array.get(index as u32),
            &format!("{path}[{index}]"),
        )?);
    }
    Ok(Object::Array(items))
}

fn alternate_space_arg(value: &JsValue, path: &str) -> Result<Object, JsError> {
    if let Some(name) = value.as_string() {
        return Ok(Object::Name(name.into_bytes()));
    }
    js_to_pdf(value, 0, path)?
        .ok_or_else(|| JsError::new(&format!("{path} must be a colour space")))
}

fn color_space_arg(value: &JsValue) -> Result<Vec<Object>, JsError> {
    let path = "separation colorSpace";
    let array: js_sys::Array = value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new("separation `colorSpace` must be an array"))?;
    let length = array.length() as usize;
    if length != 4 && length != 5 {
        return Err(JsError::new(
            "separation `colorSpace` must have four or five entries",
        ));
    }
    let family = array.get(0).as_string().ok_or_else(|| {
        JsError::new("separation `colorSpace` must start with a colour space name")
    })?;
    let mut items = Vec::with_capacity(length);
    items.push(Object::Name(family.clone().into_bytes()));
    match family.as_str() {
        "Separation" => {
            if length != 4 {
                return Err(JsError::new(
                    "a Separation colour space must have four entries",
                ));
            }
            items.push(name_arg(&array.get(1), &format!("{path}[1]"))?);
        }
        "DeviceN" => {
            items.push(colorant_names_arg(&array.get(1), &format!("{path}[1]"))?);
        }
        _ => {
            return Err(JsError::new(
                "separation `colorSpace` must be a Separation or DeviceN array",
            ));
        }
    }
    items.push(alternate_space_arg(&array.get(2), &format!("{path}[2]"))?);
    let tint = js_to_pdf(&array.get(3), 0, &format!("{path}[3]"))?.unwrap_or(Object::Null);
    items.push(tint);
    if length == 5 {
        let attributes =
            js_to_pdf(&array.get(4), 0, &format!("{path}[4]"))?.unwrap_or(Object::Null);
        items.push(attributes);
    }
    Ok(items)
}

pub(crate) fn separation_info_arg(value: &JsValue) -> Result<SeparationInfo, JsError> {
    let path = "separation info";
    let object = require_object(value, path)?;
    check_fields(&object, &["pages", "deviceColorant", "colorSpace"], path)?;
    let pages_value = field(value, "pages", path)?;
    let pages = finite_numbers(&pages_value, &format!("{path}: `pages`"))?;
    let mut indices = Vec::with_capacity(pages.len());
    for (index, page) in pages.iter().enumerate() {
        if page.fract() != 0.0 || *page < 0.0 || *page > usize::MAX as f64 {
            return Err(JsError::new(&format!(
                "{path}: `pages[{index}]` must be a non-negative integer"
            )));
        }
        indices.push(*page as usize);
    }
    let device_colorant = field(value, "deviceColorant", path)?
        .as_string()
        .ok_or_else(|| JsError::new(&format!("{path}: `deviceColorant` must be a string")))?;
    let color_space_value = field(value, "colorSpace", path)?;
    let color_space = if color_space_value.is_undefined() || color_space_value.is_null() {
        None
    } else {
        Some(color_space_arg(&color_space_value)?)
    };
    Ok(SeparationInfo {
        pages: indices,
        device_colorant,
        color_space,
    })
}

#[wasm_bindgen]
impl PdfDocument {
    /// Page `index`'s `/BoxColorInfo` styles as
    /// `{mediaBox, cropBox, bleedBox, trimBox, artBox}`, or `null`.
    #[wasm_bindgen(js_name = pageBoxColorInfo)]
    pub fn page_box_color_info(&self, index: usize) -> Result<JsValue, JsError> {
        let Some(info) = self.document.page_box_color_info(index).map_err(failure)? else {
            return Ok(JsValue::NULL);
        };
        Ok(box_color_info_value(&info))
    }

    /// Replace page `index`'s `/BoxColorInfo` and return updated bytes.
    #[wasm_bindgen(js_name = setPageBoxColorInfo)]
    pub fn set_page_box_color_info(
        &self,
        index: usize,
        info: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let parsed = box_color_info_arg(&info)?;
        let mut edit = self.editable()?;
        edit.set_page_box_color_info(index, &parsed)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove page `index`'s `/BoxColorInfo` and return updated bytes.
    #[wasm_bindgen(js_name = clearPageBoxColorInfo)]
    pub fn clear_page_box_color_info(&self, index: usize) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_page_box_color_info(index).map_err(failure)?;
        Self::saved(&edit)
    }

    /// Page `index`'s `/SeparationInfo` as
    /// `{pages, deviceColorant, colorSpace}`, or `null`.
    #[wasm_bindgen(js_name = pageSeparationInfo)]
    pub fn page_separation_info(&self, index: usize) -> Result<JsValue, JsError> {
        let Some(info) = self.document.page_separation_info(index).map_err(failure)? else {
            return Ok(JsValue::NULL);
        };
        Ok(separation_info_value(&info))
    }

    /// Replace page `index`'s `/SeparationInfo` and return updated bytes.
    #[wasm_bindgen(js_name = setPageSeparationInfo)]
    pub fn set_page_separation_info(
        &self,
        index: usize,
        info: JsValue,
    ) -> Result<js_sys::Uint8Array, JsError> {
        let parsed = separation_info_arg(&info)?;
        let mut edit = self.editable()?;
        edit.set_page_separation_info(index, &parsed)
            .map_err(failure)?;
        Self::saved(&edit)
    }

    /// Remove page `index`'s `/SeparationInfo` and return updated bytes.
    #[wasm_bindgen(js_name = clearPageSeparationInfo)]
    pub fn clear_page_separation_info(&self, index: usize) -> Result<js_sys::Uint8Array, JsError> {
        let mut edit = self.editable()?;
        edit.clear_page_separation_info(index).map_err(failure)?;
        Self::saved(&edit)
    }
}

//! Argument parsing for the wave 22 bindings.

use pdf2::{FreeTextProperties, PushButtonSpec, Rect, WatermarkProperties};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

use super::rect_arg;
use super::wave11_args::{array, check_keys, field, optional_bool, optional_text, require_object};

fn required_text(value: &JsValue, key: &str, path: &str) -> Result<String, JsError> {
    let entry = field(value, key, path)?;
    if entry.is_undefined() || entry.is_null() {
        return Err(JsError::new(&format!("{path}: missing `{key}`")));
    }
    entry
        .as_string()
        .ok_or_else(|| JsError::new(&format!("{path}: `{key}` must be a string")))
}

fn rect_field(value: &JsValue, path: &str) -> Result<Rect, JsError> {
    let entry = field(value, "rect", path)?;
    let rect: js_sys::Array = entry
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new(&format!("{path}: `rect` must be an array of four numbers")))?;
    if rect.length() != 4 {
        return Err(JsError::new(&format!(
            "{path}: `rect` must be an array of four numbers"
        )));
    }
    rect_arg(&rect)
}

pub(crate) fn push_button_arg(value: &JsValue) -> Result<(Rect, PushButtonSpec), JsError> {
    let path = "pushButton";
    require_object(value, path)?;
    check_keys(
        value,
        &["name", "rect", "caption", "tooltip", "readOnly", "required"],
        path,
    )?;
    let rect = rect_field(value, path)?;
    Ok((
        rect,
        PushButtonSpec {
            name: required_text(value, "name", path)?,
            caption: optional_text(value, "caption", path)?,
            tooltip: optional_text(value, "tooltip", path)?,
            read_only: optional_bool(value, "readOnly", false, path)?,
            required: optional_bool(value, "required", false, path)?,
        },
    ))
}

pub(crate) fn free_text_arg(value: &JsValue) -> Result<FreeTextProperties, JsError> {
    let path = "freeText";
    require_object(value, path)?;
    check_keys(
        value,
        &["defaultAppearance", "quadding", "intent", "callout"],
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
    let callout = match field(value, "callout", path)? {
        entry if entry.is_undefined() || entry.is_null() => Vec::new(),
        entry => {
            let items = array(&entry, &format!("{path}.callout"))?;
            if items.length() % 2 != 0 || items.length() > 8192 {
                return Err(JsError::new(&format!(
                    "{path}: `callout` needs an even number of coordinates"
                )));
            }
            let mut points = Vec::with_capacity((items.length() / 2) as usize);
            for pair in (0..items.length()).step_by(2) {
                let x = items
                    .get(pair)
                    .as_f64()
                    .filter(|value| value.is_finite())
                    .ok_or_else(|| {
                        JsError::new(&format!("{path}: `callout` coordinates must be finite"))
                    })?;
                let y = items
                    .get(pair + 1)
                    .as_f64()
                    .filter(|value| value.is_finite())
                    .ok_or_else(|| {
                        JsError::new(&format!("{path}: `callout` coordinates must be finite"))
                    })?;
                points.push((x, y));
            }
            points
        }
    };
    Ok(FreeTextProperties {
        default_appearance: optional_text(value, "defaultAppearance", path)?,
        quadding,
        intent: optional_text(value, "intent", path)?,
        callout,
    })
}

pub(crate) fn color_arg(value: &JsValue) -> Result<[f64; 3], JsError> {
    let array: js_sys::Array = value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new("`color` must be [r, g, b]"))?;
    if array.length() != 3 {
        return Err(JsError::new("`color` needs three colour components"));
    }
    let mut color = [0.0; 3];
    for (index, slot) in color.iter_mut().enumerate() {
        *slot = array
            .get(index as u32)
            .as_f64()
            .filter(|value| value.is_finite())
            .ok_or_else(|| JsError::new("`color` components must be finite numbers"))?;
    }
    Ok(color)
}

pub(crate) fn watermark_arg(value: &JsValue) -> Result<WatermarkProperties, JsError> {
    if value.is_null() || value.is_undefined() {
        return Ok(WatermarkProperties::default());
    }
    let path = "watermark";
    require_object(value, path)?;
    check_keys(
        value,
        &["matrix", "horizontal", "vertical", "opacity"],
        path,
    )?;
    let mut properties = WatermarkProperties::default();
    let matrix = field(value, "matrix", path)?;
    if !matrix.is_undefined() && !matrix.is_null() {
        let items = array(&matrix, &format!("{path}.matrix"))?;
        if items.length() != 6 {
            return Err(JsError::new(&format!(
                "{path}: `matrix` must hold six finite numbers"
            )));
        }
        for (index, slot) in properties.matrix.iter_mut().enumerate() {
            *slot = items
                .get(index as u32)
                .as_f64()
                .filter(|value| value.is_finite())
                .ok_or_else(|| {
                    JsError::new(&format!("{path}: `matrix` must hold six finite numbers"))
                })?;
        }
    }
    for (key, slot) in [
        ("horizontal", &mut properties.horizontal),
        ("vertical", &mut properties.vertical),
        ("opacity", &mut properties.opacity),
    ] {
        let entry = field(value, key, path)?;
        if entry.is_undefined() || entry.is_null() {
            continue;
        }
        *slot = entry
            .as_f64()
            .filter(|value| value.is_finite())
            .ok_or_else(|| JsError::new(&format!("{path}: `{key}` must be a finite number")))?;
    }
    Ok(properties)
}

pub(crate) fn four_numbers(value: &JsValue, path: &str) -> Result<[f64; 4], JsError> {
    let array: js_sys::Array = value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new(&format!("{path} must be an array of four numbers")))?;
    if array.length() != 4 {
        return Err(JsError::new(&format!(
            "{path} must be an array of four numbers"
        )));
    }
    let mut numbers = [0.0_f64; 4];
    for (index, slot) in numbers.iter_mut().enumerate() {
        *slot = array
            .get(index as u32)
            .as_f64()
            .filter(|value| value.is_finite())
            .ok_or_else(|| JsError::new(&format!("{path} must be four finite numbers")))?;
    }
    Ok(numbers)
}

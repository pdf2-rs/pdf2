//! Argument parsing for the wave 13 form-field creation bindings.

use pdf2::{
    CheckboxFieldSpec, ChoiceFieldSpec, ChoiceOption, RadioGroupSpec, RadioOption, Rect,
    SignatureFieldSpec, TextFieldSpec,
};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

use super::rect_arg;
use super::wave11_args::{
    array, check_keys, field, optional_bool, optional_text, require_object, string_list,
};

fn required_text(value: &JsValue, key: &str, path: &str) -> Result<String, JsError> {
    let entry = field(value, key, path)?;
    if entry.is_undefined() || entry.is_null() {
        return Err(JsError::new(&format!("{path}: missing `{key}`")));
    }
    entry
        .as_string()
        .ok_or_else(|| JsError::new(&format!("{path}: `{key}` must be a string")))
}

fn rect_value(value: &JsValue, path: &str) -> Result<Rect, JsError> {
    let rect: js_sys::Array = value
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

fn rect_field(value: &JsValue, path: &str) -> Result<Rect, JsError> {
    let entry = field(value, "rect", path)?;
    rect_value(&entry, path)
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

pub(crate) fn text_field_arg(
    value: &JsValue,
    path: &str,
) -> Result<(Rect, TextFieldSpec), JsError> {
    require_object(value, path)?;
    check_keys(
        value,
        &[
            "name",
            "rect",
            "value",
            "tooltip",
            "multiline",
            "password",
            "readOnly",
            "required",
            "maxLength",
            "defaultAppearance",
        ],
        path,
    )?;
    let rect = rect_field(value, path)?;
    Ok((
        rect,
        TextFieldSpec {
            name: required_text(value, "name", path)?,
            value: optional_text(value, "value", path)?,
            tooltip: optional_text(value, "tooltip", path)?,
            multiline: optional_bool(value, "multiline", false, path)?,
            password: optional_bool(value, "password", false, path)?,
            read_only: optional_bool(value, "readOnly", false, path)?,
            required: optional_bool(value, "required", false, path)?,
            max_length: optional_integer(value, "maxLength", path)?,
            default_appearance: optional_text(value, "defaultAppearance", path)?,
        },
    ))
}

pub(crate) fn signature_field_arg(
    value: &JsValue,
    path: &str,
) -> Result<(Rect, SignatureFieldSpec), JsError> {
    require_object(value, path)?;
    check_keys(
        value,
        &["name", "rect", "tooltip", "readOnly", "required"],
        path,
    )?;
    let rect = rect_field(value, path)?;
    Ok((
        rect,
        SignatureFieldSpec {
            name: required_text(value, "name", path)?,
            tooltip: optional_text(value, "tooltip", path)?,
            read_only: optional_bool(value, "readOnly", false, path)?,
            required: optional_bool(value, "required", false, path)?,
        },
    ))
}

pub(crate) fn checkbox_field_arg(
    value: &JsValue,
    path: &str,
) -> Result<(Rect, CheckboxFieldSpec), JsError> {
    require_object(value, path)?;
    check_keys(
        value,
        &[
            "name",
            "rect",
            "exportValue",
            "checked",
            "tooltip",
            "readOnly",
            "required",
        ],
        path,
    )?;
    let rect = rect_field(value, path)?;
    Ok((
        rect,
        CheckboxFieldSpec {
            name: required_text(value, "name", path)?,
            export_value: optional_text(value, "exportValue", path)?
                .unwrap_or_else(|| "Yes".to_owned()),
            checked: optional_bool(value, "checked", false, path)?,
            tooltip: optional_text(value, "tooltip", path)?,
            read_only: optional_bool(value, "readOnly", false, path)?,
            required: optional_bool(value, "required", false, path)?,
        },
    ))
}

fn options_arg(value: &JsValue, path: &str) -> Result<Vec<ChoiceOption>, JsError> {
    let entry = field(value, "options", path)?;
    if entry.is_undefined() || entry.is_null() {
        return Err(JsError::new(&format!("{path}: missing `options`")));
    }
    let items = array(&entry, &format!("{path}.options"))?;
    let mut options = Vec::with_capacity(items.length() as usize);
    for index in 0..items.length() {
        let item = items.get(index);
        let item_path = format!("{path}.options[{index}]");
        if let Some(text) = item.as_string() {
            options.push(ChoiceOption {
                export: text.clone(),
                display: text,
            });
        } else if item.is_object() && !item.is_array() {
            check_keys(&item, &["export", "display"], &item_path)?;
            let export = required_text(&item, "export", &item_path)?;
            let display =
                optional_text(&item, "display", &item_path)?.unwrap_or_else(|| export.clone());
            options.push(ChoiceOption { export, display });
        } else {
            return Err(JsError::new(&format!(
                "{item_path}: an option must be a string or an object"
            )));
        }
    }
    Ok(options)
}

pub(crate) fn choice_field_arg(
    value: &JsValue,
    path: &str,
) -> Result<(Rect, ChoiceFieldSpec), JsError> {
    require_object(value, path)?;
    check_keys(
        value,
        &[
            "name",
            "rect",
            "options",
            "selected",
            "combo",
            "multiSelect",
            "editable",
            "tooltip",
            "readOnly",
            "required",
            "defaultAppearance",
        ],
        path,
    )?;
    let rect = rect_field(value, path)?;
    let options = options_arg(value, path)?;
    let selected = match field(value, "selected", path)? {
        entry if entry.is_undefined() || entry.is_null() => Vec::new(),
        _ => string_list(
            &field(value, "selected", path)?,
            &format!("{path}.selected"),
        )?,
    };
    Ok((
        rect,
        ChoiceFieldSpec {
            name: required_text(value, "name", path)?,
            options,
            selected,
            combo: optional_bool(value, "combo", false, path)?,
            multi_select: optional_bool(value, "multiSelect", false, path)?,
            editable: optional_bool(value, "editable", false, path)?,
            tooltip: optional_text(value, "tooltip", path)?,
            read_only: optional_bool(value, "readOnly", false, path)?,
            required: optional_bool(value, "required", false, path)?,
            default_appearance: optional_text(value, "defaultAppearance", path)?,
        },
    ))
}

pub(crate) fn radio_group_arg(value: &JsValue, path: &str) -> Result<RadioGroupSpec, JsError> {
    require_object(value, path)?;
    check_keys(
        value,
        &[
            "name", "options", "selected", "tooltip", "readOnly", "required",
        ],
        path,
    )?;
    let entry = field(value, "options", path)?;
    if entry.is_undefined() || entry.is_null() {
        return Err(JsError::new(&format!("{path}: missing `options`")));
    }
    let items = array(&entry, &format!("{path}.options"))?;
    let mut options = Vec::with_capacity(items.length() as usize);
    for index in 0..items.length() {
        let item = items.get(index);
        let item_path = format!("{path}.options[{index}]");
        require_object(&item, &item_path)?;
        check_keys(&item, &["rect", "exportValue"], &item_path)?;
        options.push(RadioOption {
            rect: rect_field(&item, &item_path)?,
            export_value: required_text(&item, "exportValue", &item_path)?,
        });
    }
    Ok(RadioGroupSpec {
        name: required_text(value, "name", path)?,
        options,
        selected: optional_text(value, "selected", path)?,
        tooltip: optional_text(value, "tooltip", path)?,
        read_only: optional_bool(value, "readOnly", false, path)?,
        required: optional_bool(value, "required", false, path)?,
    })
}

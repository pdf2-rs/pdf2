//! JavaScript argument parsing for the complete action model, including form
//! actions and `/SetOCGState`.

use pdf2::{ActionDetail, OcgStateChange};
use wasm_bindgen::prelude::*;

use super::wave11_args::{
    action_arg, array, check_keys, field, optional_bool, require_object, string_list,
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

fn file_text(value: &JsValue, path: &str) -> Result<String, JsError> {
    let file = field(value, "file", path)?;
    if !file.is_undefined() && !file.is_null() {
        return file
            .as_string()
            .ok_or_else(|| JsError::new(&format!("{path}: `file` must be a string")));
    }
    required_text(value, "target", path)
}

fn action_flags(value: &JsValue, path: &str) -> Result<u32, JsError> {
    let entry = field(value, "flags", path)?;
    if entry.is_undefined() || entry.is_null() {
        return Ok(0);
    }
    let number = entry
        .as_f64()
        .filter(|number| {
            number.is_finite()
                && number.fract() == 0.0
                && *number >= 0.0
                && *number <= f64::from(u32::MAX)
        })
        .ok_or_else(|| {
            JsError::new(&format!(
                "{path}: `flags` must be a non-negative 32-bit integer"
            ))
        })?;
    Ok(number as u32)
}

fn ocg_changes(value: &JsValue, path: &str) -> Result<Vec<OcgStateChange>, JsError> {
    let entry = field(value, "changes", path)?;
    if entry.is_undefined() || entry.is_null() {
        return Err(JsError::new(&format!("{path}: missing `changes`")));
    }
    let array = array(&entry, &format!("{path}.changes"))?;
    let mut changes = Vec::with_capacity(array.length() as usize);
    for index in 0..array.length() {
        let item = array.get(index);
        let item_path = format!("{path}.changes[{index}]");
        require_object(&item, &item_path)?;
        check_keys(&item, &["state", "group"], &item_path)?;
        let state = required_text(&item, "state", &item_path)?;
        let group_entry = field(&item, "group", &item_path)?;
        if group_entry.is_undefined() || group_entry.is_null() {
            return Err(JsError::new(&format!("{item_path}: missing `group`")));
        }
        let group = super::wave17_args::object_id(&group_entry, &format!("{item_path}.group"))?;
        changes.push(match state.as_str() {
            "on" => OcgStateChange::On(group),
            "off" => OcgStateChange::Off(group),
            "toggle" => OcgStateChange::Toggle(group),
            other => {
                return Err(JsError::new(&format!(
                    "{item_path}: unknown state `{other}` (expected on, off or toggle)"
                )));
            }
        });
    }
    Ok(changes)
}

/// Parse one action object into the complete [`ActionDetail`] model.
pub(crate) fn action_detail_arg(value: &JsValue, path: &str) -> Result<ActionDetail, JsError> {
    require_object(value, path)?;
    let kind = required_text(value, "action", path)?;
    match kind.as_str() {
        "submitform" => {
            check_keys(
                value,
                &["action", "file", "target", "fields", "flags"],
                path,
            )?;
            Ok(ActionDetail::SubmitForm {
                file: file_text(value, path)?,
                fields: string_list(&field(value, "fields", path)?, &format!("{path}.fields"))?,
                flags: action_flags(value, path)?,
            })
        }
        "resetform" => {
            check_keys(value, &["action", "fields", "flags"], path)?;
            Ok(ActionDetail::ResetForm {
                fields: string_list(&field(value, "fields", path)?, &format!("{path}.fields"))?,
                flags: action_flags(value, path)?,
            })
        }
        "importdata" => {
            check_keys(value, &["action", "file", "target"], path)?;
            Ok(ActionDetail::ImportData {
                file: file_text(value, path)?,
            })
        }
        "setocgstate" => {
            check_keys(value, &["action", "changes", "preserveRadioButtons"], path)?;
            Ok(ActionDetail::SetOcgState {
                changes: ocg_changes(value, path)?,
                preserve_radio_buttons: optional_bool(value, "preserveRadioButtons", true, path)?,
            })
        }
        _ => action_arg(value, path).map(ActionDetail::Action),
    }
}

//! JavaScript argument parsing for the complete action model, including form
//! actions and `/SetOCGState`.

use pdf2::{
    ACTION_NEXT_MAX_DEPTH, ACTION_NEXT_MAX_ENTRIES, ActionDetail, ActionStep, OcgStateChange,
};
use wasm_bindgen::prelude::*;

use super::wave11_args::{
    action_arg, action_arg_with_next, array, check_keys, field, optional_bool, require_object,
    string_list,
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

fn action_keys(
    value: &JsValue,
    allow_next: bool,
    keys: &[&str],
    path: &str,
) -> Result<(), JsError> {
    let mut allowed = keys.to_vec();
    if allow_next {
        allowed.push("next");
    }
    check_keys(value, &allowed, path)
}

fn action_detail_inner(
    value: &JsValue,
    path: &str,
    allow_next: bool,
) -> Result<ActionDetail, JsError> {
    require_object(value, path)?;
    let kind = required_text(value, "action", path)?;
    match kind.as_str() {
        "submitform" => {
            action_keys(
                value,
                allow_next,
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
            action_keys(value, allow_next, &["action", "fields", "flags"], path)?;
            Ok(ActionDetail::ResetForm {
                fields: string_list(&field(value, "fields", path)?, &format!("{path}.fields"))?,
                flags: action_flags(value, path)?,
            })
        }
        "importdata" => {
            action_keys(value, allow_next, &["action", "file", "target"], path)?;
            Ok(ActionDetail::ImportData {
                file: file_text(value, path)?,
            })
        }
        "setocgstate" => {
            action_keys(
                value,
                allow_next,
                &["action", "changes", "preserveRadioButtons"],
                path,
            )?;
            Ok(ActionDetail::SetOcgState {
                changes: ocg_changes(value, path)?,
                preserve_radio_buttons: optional_bool(value, "preserveRadioButtons", true, path)?,
            })
        }
        _ => if allow_next {
            action_arg_with_next(value, path)
        } else {
            action_arg(value, path)
        }
        .map(ActionDetail::Action),
    }
}

/// Parse one action object and its optional `next` chain into [`ActionStep`].
pub(crate) fn action_step_arg(value: &JsValue, path: &str) -> Result<ActionStep, JsError> {
    let mut entries = 0;
    action_step_inner(value, path, 1, &mut entries)
}

/// Parse one action object into [`ActionDetail`], ignoring `/Next` follow-ups.
pub(crate) fn action_detail_arg(value: &JsValue, path: &str) -> Result<ActionDetail, JsError> {
    Ok(action_step_arg(value, path)?.action)
}

fn action_step_inner(
    value: &JsValue,
    path: &str,
    depth: usize,
    entries: &mut usize,
) -> Result<ActionStep, JsError> {
    if depth > ACTION_NEXT_MAX_DEPTH {
        return Err(JsError::new(&format!(
            "{path}: action /Next chain is nested deeper than {ACTION_NEXT_MAX_DEPTH} levels"
        )));
    }
    *entries += 1;
    if *entries > ACTION_NEXT_MAX_ENTRIES {
        return Err(JsError::new(&format!(
            "{path}: action /Next chain exceeds the {ACTION_NEXT_MAX_ENTRIES}-entry limit"
        )));
    }
    let action = action_detail_inner(value, path, true)?;
    let next_value = field(value, "next", path)?;
    let next = if next_value.is_undefined() || next_value.is_null() {
        Vec::new()
    } else if next_value.is_array() {
        let items = array(&next_value, &format!("{path}.next"))?;
        let mut out = Vec::with_capacity((items.length() as usize).min(ACTION_NEXT_MAX_ENTRIES));
        for index in 0..items.length() {
            out.push(action_step_inner(
                &items.get(index),
                &format!("{path}.next[{index}]"),
                depth + 1,
                entries,
            )?);
        }
        out
    } else if next_value.is_object() {
        vec![action_step_inner(
            &next_value,
            &format!("{path}.next"),
            depth + 1,
            entries,
        )?]
    } else {
        return Err(JsError::new(&format!(
            "{path}: `next` must be an action object or an array of action objects"
        )));
    };
    Ok(ActionStep { action, next })
}

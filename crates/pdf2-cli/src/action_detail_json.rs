//! JSON parsing for the complete action model, including form actions and
//! `/SetOCGState` alongside the base action kinds.

use pdf2::{
    ACTION_NEXT_MAX_DEPTH, ACTION_NEXT_MAX_ENTRIES, ActionDetail, ActionStep, ObjectId,
    OcgStateChange,
};

use crate::authoring_wave11_json::action_from_json;
use crate::json_parse::Value;
use crate::outlines_edit::{object_fields, string_field};

const MAX_ARRAY_ENTRIES: usize = 4096;

fn required_string(fields: &[(String, Value)], key: &str, path: &str) -> Result<String, String> {
    let Some((_, value)) = fields.iter().find(|(name, _)| name == key) else {
        return Err(format!("{path}: missing `{key}`"));
    };
    string_field(value, path, key).map(str::to_owned)
}

fn optional_string(
    fields: &[(String, Value)],
    key: &str,
    path: &str,
) -> Result<Option<String>, String> {
    match fields.iter().find(|(name, _)| name == key).map(|(_, v)| v) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => string_field(value, path, key).map(|text| Some(text.to_owned())),
    }
}

fn check_keys(fields: &[(String, Value)], allowed: &[&str], path: &str) -> Result<(), String> {
    for (key, _) in fields {
        if !allowed.contains(&key.as_str()) {
            return Err(format!("{path}: unknown field `{key}`"));
        }
    }
    Ok(())
}

fn optional_bool(
    fields: &[(String, Value)],
    key: &str,
    default: bool,
    path: &str,
) -> Result<bool, String> {
    match fields.iter().find(|(name, _)| name == key).map(|(_, v)| v) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Bool(flag)) => Ok(*flag),
        Some(_) => Err(format!("{path}: `{key}` must be true or false")),
    }
}

fn action_flags(fields: &[(String, Value)], path: &str) -> Result<u32, String> {
    match fields
        .iter()
        .find(|(name, _)| name == "flags")
        .map(|(_, v)| v)
    {
        None | Some(Value::Null) => Ok(0),
        Some(Value::Number(number))
            if number.is_finite()
                && number.fract() == 0.0
                && *number >= 0.0
                && *number <= f64::from(u32::MAX) =>
        {
            Ok(*number as u32)
        }
        Some(_) => Err(format!(
            "{path}: `flags` must be a non-negative 32-bit integer"
        )),
    }
}

fn name_list(fields: &[(String, Value)], key: &str, path: &str) -> Result<Vec<String>, String> {
    match fields.iter().find(|(name, _)| name == key).map(|(_, v)| v) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) => {
            if items.len() > MAX_ARRAY_ENTRIES {
                return Err(format!(
                    "{path}: too many entries in `{key}` ({} > {MAX_ARRAY_ENTRIES})",
                    items.len()
                ));
            }
            let mut out = Vec::with_capacity(items.len());
            for (index, item) in items.iter().enumerate() {
                out.push(string_field(item, path, &format!("{key}[{index}]"))?.to_owned());
            }
            Ok(out)
        }
        Some(_) => Err(format!("{path}: `{key}` must be an array of strings")),
    }
}

fn object_id(text: &str, path: &str, key: &str) -> Result<ObjectId, String> {
    let mut parts = text.split_whitespace();
    let number = parts
        .next()
        .and_then(|part| part.parse::<u32>().ok())
        .ok_or_else(|| format!("{path}: `{key}` must be an object id `number generation`"))?;
    let generation = match parts.next() {
        Some(part) => part
            .parse::<u16>()
            .map_err(|_| format!("{path}: `{key}` must be an object id `number generation`"))?,
        None => 0,
    };
    if parts.next().is_some() {
        return Err(format!(
            "{path}: `{key}` must be an object id `number generation`"
        ));
    }
    Ok(ObjectId::new(number, generation))
}

fn ocg_changes(fields: &[(String, Value)], path: &str) -> Result<Vec<OcgStateChange>, String> {
    let Some((_, value)) = fields.iter().find(|(name, _)| name == "changes") else {
        return Err(format!("{path}: missing `changes`"));
    };
    let Value::Array(items) = value else {
        return Err(format!("{path}: `changes` must be an array"));
    };
    if items.len() > MAX_ARRAY_ENTRIES {
        return Err(format!(
            "{path}: too many entries in `changes` ({} > {MAX_ARRAY_ENTRIES})",
            items.len()
        ));
    }
    let mut out = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let item_path = format!("{path}.changes[{index}]");
        let item_fields = object_fields(item, &item_path)?;
        check_keys(item_fields, &["state", "group"], &item_path)?;
        let state = required_string(item_fields, "state", &item_path)?;
        let group = object_id(
            &required_string(item_fields, "group", &item_path)?,
            &item_path,
            "group",
        )?;
        out.push(match state.as_str() {
            "on" => OcgStateChange::On(group),
            "off" => OcgStateChange::Off(group),
            "toggle" => OcgStateChange::Toggle(group),
            other => {
                return Err(format!(
                    "{item_path}: unknown state `{other}` (expected on, off or toggle)"
                ));
            }
        });
    }
    Ok(out)
}

fn file_name(fields: &[(String, Value)], path: &str) -> Result<String, String> {
    if let Some(file) = optional_string(fields, "file", path)? {
        return Ok(file);
    }
    required_string(fields, "target", path)
}

/// Parse one action object into the complete [`ActionDetail`] model.
pub(crate) fn action_detail_from_json(value: &Value, path: &str) -> Result<ActionDetail, String> {
    let fields = object_fields(value, path)?;
    let kind = required_string(fields, "action", path)?;
    match kind.as_str() {
        "submitform" | "resetform" | "importdata" | "setocgstate" => {
            check_keys(
                fields,
                &[
                    "action",
                    "file",
                    "target",
                    "fields",
                    "flags",
                    "changes",
                    "preserveRadioButtons",
                ],
                path,
            )?;
        }
        _ => return action_from_json(value, path).map(ActionDetail::Action),
    }
    match kind.as_str() {
        "submitform" => Ok(ActionDetail::SubmitForm {
            file: file_name(fields, path)?,
            fields: name_list(fields, "fields", path)?,
            flags: action_flags(fields, path)?,
        }),
        "resetform" => Ok(ActionDetail::ResetForm {
            fields: name_list(fields, "fields", path)?,
            flags: action_flags(fields, path)?,
        }),
        "importdata" => Ok(ActionDetail::ImportData {
            file: file_name(fields, path)?,
        }),
        "setocgstate" => Ok(ActionDetail::SetOcgState {
            changes: ocg_changes(fields, path)?,
            preserve_radio_buttons: optional_bool(fields, "preserveRadioButtons", true, path)?,
        }),
        _ => unreachable!("kind checked above"),
    }
}

/// Parse one action object and its optional `next` chain into [`ActionStep`].
///
/// `next` is one action object or an array of them, matching the `/Next`
/// dictionary or array (§12.6.2). Chains deeper than [`ACTION_NEXT_MAX_DEPTH`]
/// or with more than [`ACTION_NEXT_MAX_ENTRIES`] steps are refused.
pub(crate) fn action_step_from_json(value: &Value, path: &str) -> Result<ActionStep, String> {
    let mut entries = 0;
    action_step_inner(value, path, 1, &mut entries)
}

fn action_step_inner(
    value: &Value,
    path: &str,
    depth: usize,
    entries: &mut usize,
) -> Result<ActionStep, String> {
    if depth > ACTION_NEXT_MAX_DEPTH {
        return Err(format!(
            "{path}: action /Next chain is nested deeper than {ACTION_NEXT_MAX_DEPTH} levels"
        ));
    }
    *entries += 1;
    if *entries > ACTION_NEXT_MAX_ENTRIES {
        return Err(format!(
            "{path}: action /Next chain exceeds the {ACTION_NEXT_MAX_ENTRIES}-entry limit"
        ));
    }
    let fields = object_fields(value, path)?;
    let next_value = fields
        .iter()
        .find(|(key, _)| key == "next")
        .map(|(_, value)| value);
    let filtered = Value::Object(
        fields
            .iter()
            .filter(|(key, _)| key != "next")
            .cloned()
            .collect(),
    );
    let action = action_detail_from_json(&filtered, path)?;
    let next = match next_value {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Object(_)) => vec![action_step_inner(
            next_value.expect("checked above"),
            &format!("{path}.next"),
            depth + 1,
            entries,
        )?],
        Some(Value::Array(items)) => {
            let mut out = Vec::with_capacity(items.len().min(ACTION_NEXT_MAX_ENTRIES));
            for (index, item) in items.iter().enumerate() {
                out.push(action_step_inner(
                    item,
                    &format!("{path}.next[{index}]"),
                    depth + 1,
                    entries,
                )?);
            }
            out
        }
        Some(_) => {
            return Err(format!(
                "{path}: `next` must be an action object or an array of action objects"
            ));
        }
    };
    Ok(ActionStep { action, next })
}

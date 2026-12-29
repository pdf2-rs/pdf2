//! JSON parsing for the complete action model, including form actions and
//! `/SetOCGState` alongside the base action kinds.

use pdf2::{
    ActionDetail, GoToERelationship, GoToETarget, GoToETargetAnnotation, GoToETargetPage, ObjectId,
    OcgStateChange,
};

use crate::authoring_wave11_json::{action_from_json, optional_page, remote_destination_from_json};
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

const MAX_GOTOE_TARGET_DEPTH: usize = 64;

fn positive_index(
    fields: &[(String, Value)],
    key: &str,
    path: &str,
) -> Result<Option<usize>, String> {
    match fields.iter().find(|(name, _)| name == key).map(|(_, v)| v) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(number))
            if number.is_finite()
                && number.fract() == 0.0
                && *number >= 1.0
                && *number <= usize::MAX as f64 =>
        {
            Ok(Some(*number as usize - 1))
        }
        Some(_) => Err(format!("{path}: `{key}` must be a positive integer")),
    }
}

fn target_page(fields: &[(String, Value)], path: &str) -> Result<Option<GoToETargetPage>, String> {
    let page = optional_page(fields, "page", path)?;
    let page_name = optional_string(fields, "pageName", path)?;
    if let Some(name) = &page_name
        && name.is_empty()
    {
        return Err(format!("{path}: `pageName` must not be empty"));
    }
    match (page, page_name) {
        (None, None) => Ok(None),
        (Some(page), None) => Ok(Some(GoToETargetPage::Page(page))),
        (None, Some(name)) => Ok(Some(GoToETargetPage::Named(name))),
        (Some(_), Some(_)) => Err(format!(
            "{path}: a target gives either `page` or `pageName`, not both"
        )),
    }
}

fn target_annotation(
    fields: &[(String, Value)],
    path: &str,
) -> Result<Option<GoToETargetAnnotation>, String> {
    let index = positive_index(fields, "annotation", path)?;
    let name = optional_string(fields, "annotationName", path)?;
    if let Some(name) = &name
        && name.is_empty()
    {
        return Err(format!("{path}: `annotationName` must not be empty"));
    }
    match (index, name) {
        (None, None) => Ok(None),
        (Some(index), None) => Ok(Some(GoToETargetAnnotation::Index(index))),
        (None, Some(name)) => Ok(Some(GoToETargetAnnotation::Name(name))),
        (Some(_), Some(_)) => Err(format!(
            "{path}: a target gives either `annotation` or `annotationName`, not both"
        )),
    }
}

fn goto_e_target(value: &Value, path: &str, depth: usize) -> Result<GoToETarget, String> {
    if depth >= MAX_GOTOE_TARGET_DEPTH {
        return Err(format!("{path}: target chain is nested too deeply"));
    }
    let fields = object_fields(value, path)?;
    check_keys(
        fields,
        &[
            "relationship",
            "name",
            "page",
            "pageName",
            "annotation",
            "annotationName",
            "target",
        ],
        path,
    )?;
    let relationship = match required_string(fields, "relationship", path)?.as_str() {
        "parent" | "P" => GoToERelationship::Parent,
        "child" | "C" => GoToERelationship::Child,
        other => {
            return Err(format!(
                "{path}: unknown relationship `{other}` (expected parent or child)"
            ));
        }
    };
    let name = optional_string(fields, "name", path)?;
    if let Some(name) = &name
        && name.is_empty()
    {
        return Err(format!("{path}: `name` must not be empty"));
    }
    let page = target_page(fields, path)?;
    let annotation = target_annotation(fields, path)?;
    let consistent = match relationship {
        GoToERelationship::Parent => name.is_none() && page.is_none() && annotation.is_none(),
        GoToERelationship::Child => {
            (name.is_some() && page.is_none() && annotation.is_none())
                || (name.is_none() && page.is_some() && annotation.is_some())
        }
    };
    if !consistent {
        return Err(format!(
            "{path}: a parent target takes no locators and a child target takes either `name` or both page and annotation"
        ));
    }
    let target = match fields
        .iter()
        .find(|(key, _)| key == "target")
        .map(|(_, v)| v)
    {
        None | Some(Value::Null) => None,
        Some(item) => Some(Box::new(goto_e_target(
            item,
            &format!("{path}.target"),
            depth + 1,
        )?)),
    };
    Ok(GoToETarget {
        relationship,
        name,
        page,
        annotation,
        target,
    })
}

fn goto_e_from_json(fields: &[(String, Value)], path: &str) -> Result<ActionDetail, String> {
    let file = file_name(fields, path)?;
    let destination = remote_destination_from_json(fields, path)?;
    let new_window = optional_bool(fields, "newWindow", false, path)?;
    let target = match fields
        .iter()
        .find(|(key, _)| key == "targetChain")
        .map(|(_, v)| v)
    {
        None | Some(Value::Null) => None,
        Some(item) => Some(goto_e_target(item, &format!("{path}.targetChain"), 0)?),
    };
    Ok(ActionDetail::GoToE {
        file,
        destination,
        new_window,
        target,
    })
}

/// Parse one action object into the complete [`ActionDetail`] model.
pub(crate) fn action_detail_from_json(value: &Value, path: &str) -> Result<ActionDetail, String> {
    let fields = object_fields(value, path)?;
    let kind = required_string(fields, "action", path)?;
    match kind.as_str() {
        "gotoe" => {
            check_keys(
                fields,
                &[
                    "action",
                    "target",
                    "file",
                    "page",
                    "kind",
                    "name",
                    "newWindow",
                    "targetChain",
                ],
                path,
            )?;
            return goto_e_from_json(fields, path);
        }
        "gotodp" => {
            check_keys(fields, &["action", "target", "part"], path)?;
            let part = match optional_string(fields, "part", path)? {
                Some(part) if !part.is_empty() => part,
                _ => required_string(fields, "target", path)?,
            };
            return Ok(ActionDetail::GoToDp {
                part: object_id(&part, path, "part")?,
            });
        }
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

//! JavaScript argument parsing for the complete action model, including form
//! actions and `/SetOCGState`.

use pdf2::{
    ActionDetail, CatalogAdditionalActionsDetail, FieldAdditionalActionsDetail, GoToERelationship,
    GoToETarget, GoToETargetAnnotation, GoToETargetPage, OcgStateChange,
    PageAdditionalActionsDetail,
};
use wasm_bindgen::prelude::*;

use super::wave11_args::{
    action_arg, array, check_keys, field, optional_bool, optional_text, page_number,
    remote_destination_arg, require_object, string_list,
};

const MAX_GOTOE_TARGET_DEPTH: usize = 64;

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

fn target_page_arg(value: &JsValue, path: &str) -> Result<Option<GoToETargetPage>, JsError> {
    let page = page_number(value, "page", path)?;
    let page_name = optional_text(value, "pageName", path)?;
    if let Some(name) = &page_name
        && name.is_empty()
    {
        return Err(JsError::new(&format!(
            "{path}: `pageName` must not be empty"
        )));
    }
    match (page, page_name) {
        (None, None) => Ok(None),
        (Some(page), None) => Ok(Some(GoToETargetPage::Page(page))),
        (None, Some(name)) => Ok(Some(GoToETargetPage::Named(name))),
        (Some(_), Some(_)) => Err(JsError::new(&format!(
            "{path}: a target gives either `page` or `pageName`, not both"
        ))),
    }
}

fn target_annotation_arg(
    value: &JsValue,
    path: &str,
) -> Result<Option<GoToETargetAnnotation>, JsError> {
    let index = page_number(value, "annotation", path)?;
    let name = optional_text(value, "annotationName", path)?;
    if let Some(name) = &name
        && name.is_empty()
    {
        return Err(JsError::new(&format!(
            "{path}: `annotationName` must not be empty"
        )));
    }
    match (index, name) {
        (None, None) => Ok(None),
        (Some(index), None) => Ok(Some(GoToETargetAnnotation::Index(index))),
        (None, Some(name)) => Ok(Some(GoToETargetAnnotation::Name(name))),
        (Some(_), Some(_)) => Err(JsError::new(&format!(
            "{path}: a target gives either `annotation` or `annotationName`, not both"
        ))),
    }
}

fn goto_e_target_arg(value: &JsValue, path: &str, depth: usize) -> Result<GoToETarget, JsError> {
    if depth >= MAX_GOTOE_TARGET_DEPTH {
        return Err(JsError::new(&format!(
            "{path}: target chain is nested too deeply"
        )));
    }
    require_object(value, path)?;
    check_keys(
        value,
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
    let relationship = match required_text(value, "relationship", path)?.as_str() {
        "parent" | "P" => GoToERelationship::Parent,
        "child" | "C" => GoToERelationship::Child,
        other => {
            return Err(JsError::new(&format!(
                "{path}: unknown relationship `{other}` (expected parent or child)"
            )));
        }
    };
    let name = optional_text(value, "name", path)?;
    if let Some(name) = &name
        && name.is_empty()
    {
        return Err(JsError::new(&format!("{path}: `name` must not be empty")));
    }
    let page = target_page_arg(value, path)?;
    let annotation = target_annotation_arg(value, path)?;
    let consistent = match relationship {
        GoToERelationship::Parent => name.is_none() && page.is_none() && annotation.is_none(),
        GoToERelationship::Child => {
            (name.is_some() && page.is_none() && annotation.is_none())
                || (name.is_none() && page.is_some() && annotation.is_some())
        }
    };
    if !consistent {
        return Err(JsError::new(&format!(
            "{path}: a parent target takes no locators and a child target takes either `name` or both page and annotation"
        )));
    }
    let nested = field(value, "target", path)?;
    let target = if nested.is_undefined() || nested.is_null() {
        None
    } else {
        Some(Box::new(goto_e_target_arg(
            &nested,
            &format!("{path}.target"),
            depth + 1,
        )?))
    };
    Ok(GoToETarget {
        relationship,
        name,
        page,
        annotation,
        target,
    })
}

fn goto_e_arg(value: &JsValue, path: &str) -> Result<ActionDetail, JsError> {
    let file = file_text(value, path)?;
    let destination = remote_destination_arg(value, path)?;
    let new_window = optional_bool(value, "newWindow", false, path)?;
    let chain = field(value, "targetChain", path)?;
    let target = if chain.is_undefined() || chain.is_null() {
        None
    } else {
        Some(goto_e_target_arg(
            &chain,
            &format!("{path}.targetChain"),
            0,
        )?)
    };
    Ok(ActionDetail::GoToE {
        file,
        destination,
        new_window,
        target,
    })
}

fn goto_dp_arg(value: &JsValue, path: &str) -> Result<ActionDetail, JsError> {
    let part_field = field(value, "part", path)?;
    let part_value = if part_field.is_undefined() || part_field.is_null() {
        let target = field(value, "target", path)?;
        if target.is_undefined() || target.is_null() {
            return Err(JsError::new(&format!(
                "{path}: missing `part` (or `target`) object id"
            )));
        }
        target
    } else {
        part_field
    };
    let part = super::wave17_args::object_id(&part_value, &format!("{path}.part"))?;
    Ok(ActionDetail::GoToDp { part })
}

/// Parse one action object into the complete [`ActionDetail`] model.
pub(crate) fn action_detail_arg(value: &JsValue, path: &str) -> Result<ActionDetail, JsError> {
    require_object(value, path)?;
    let kind = required_text(value, "action", path)?;
    match kind.as_str() {
        "gotoe" => {
            check_keys(
                value,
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
            goto_e_arg(value, path)
        }
        "gotodp" => {
            check_keys(value, &["action", "target", "part"], path)?;
            goto_dp_arg(value, path)
        }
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

fn trigger_detail(value: &JsValue, key: &str, path: &str) -> Result<Option<ActionDetail>, JsError> {
    let entry = field(value, key, path)?;
    if entry.is_undefined() || entry.is_null() {
        return Ok(None);
    }
    action_detail_arg(&entry, &format!("{path}.{key}")).map(Some)
}

/// Parse a catalog `/AA` object into [`CatalogAdditionalActionsDetail`].
pub(crate) fn catalog_actions_detail_arg(
    value: &JsValue,
    path: &str,
) -> Result<CatalogAdditionalActionsDetail, JsError> {
    require_object(value, path)?;
    check_keys(
        value,
        &["willClose", "willSave", "didSave", "willPrint", "didPrint"],
        path,
    )?;
    Ok(CatalogAdditionalActionsDetail {
        will_close: trigger_detail(value, "willClose", path)?,
        will_save: trigger_detail(value, "willSave", path)?,
        did_save: trigger_detail(value, "didSave", path)?,
        will_print: trigger_detail(value, "willPrint", path)?,
        did_print: trigger_detail(value, "didPrint", path)?,
    })
}

/// Parse a page `/AA` object into [`PageAdditionalActionsDetail`].
pub(crate) fn page_actions_detail_arg(
    value: &JsValue,
    path: &str,
) -> Result<PageAdditionalActionsDetail, JsError> {
    require_object(value, path)?;
    check_keys(value, &["open", "close"], path)?;
    Ok(PageAdditionalActionsDetail {
        open: trigger_detail(value, "open", path)?,
        close: trigger_detail(value, "close", path)?,
    })
}

/// Parse a field `/AA` object into [`FieldAdditionalActionsDetail`].
pub(crate) fn field_actions_detail_arg(
    value: &JsValue,
) -> Result<FieldAdditionalActionsDetail, JsError> {
    let path = "fieldAdditionalActions";
    require_object(value, path)?;
    check_keys(
        value,
        &["keystroke", "format", "validate", "calculate"],
        path,
    )?;
    Ok(FieldAdditionalActionsDetail {
        keystroke: trigger_detail(value, "keystroke", path)?,
        format: trigger_detail(value, "format", path)?,
        validate: trigger_detail(value, "validate", path)?,
        calculate: trigger_detail(value, "calculate", path)?,
    })
}

//! Argument parsing for the wave 12 authoring bindings.

use pdf2::{
    FieldAdditionalActions, ObjectId, OcOrderEntry, OptionalContent, OptionalContentBaseState,
    OptionalContentDefault, OptionalContentLayout, OptionalContentListMode, WidgetAppearance,
};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

use super::wave11_args::{
    array, check_keys, field, optional_text, require_object, string_list, trigger,
};

fn number_list(value: &JsValue, key: &str, path: &str) -> Result<Option<[f64; 3]>, JsError> {
    let entry = field(value, key, path)?;
    if entry.is_undefined() || entry.is_null() {
        return Ok(None);
    }
    let items: js_sys::Array = entry
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new(&format!("{path}: `{key}` must be an array")))?;
    if items.length() != 3 {
        return Err(JsError::new(&format!(
            "{path}: `{key}` needs exactly three components"
        )));
    }
    let mut out = [0.0; 3];
    for (index, slot) in out.iter_mut().enumerate() {
        *slot = items
            .get(index as u32)
            .as_f64()
            .filter(|value| value.is_finite())
            .ok_or_else(|| JsError::new(&format!("{path}: `{key}` needs finite numbers")))?;
    }
    Ok(Some(out))
}

pub(crate) fn field_actions_arg(value: &JsValue) -> Result<FieldAdditionalActions, JsError> {
    let path = "fieldAdditionalActions";
    require_object(value, path)?;
    check_keys(
        value,
        &["keystroke", "format", "validate", "calculate"],
        path,
    )?;
    Ok(FieldAdditionalActions {
        keystroke: trigger(value, "keystroke", path)?,
        format: trigger(value, "format", path)?,
        validate: trigger(value, "validate", path)?,
        calculate: trigger(value, "calculate", path)?,
    })
}

pub(crate) fn calculation_order_arg(value: &JsValue) -> Result<Vec<String>, JsError> {
    string_list(value, "calculationOrder")
}

fn rotation(value: &JsValue, path: &str) -> Result<i64, JsError> {
    let entry = field(value, "rotation", path)?;
    if entry.is_undefined() || entry.is_null() {
        return Ok(0);
    }
    let number = entry
        .as_f64()
        .filter(|number| number.is_finite() && number.fract() == 0.0)
        .ok_or_else(|| JsError::new(&format!("{path}: `rotation` must be an integer")))?;
    Ok(number as i64)
}

pub(crate) fn widget_appearance_arg(value: &JsValue) -> Result<WidgetAppearance, JsError> {
    let path = "widgetAppearance";
    require_object(value, path)?;
    check_keys(
        value,
        &["background", "border", "rotation", "caption"],
        path,
    )?;
    Ok(WidgetAppearance {
        background: number_list(value, "background", path)?,
        border: number_list(value, "border", path)?,
        rotation: rotation(value, path)?,
        caption: optional_text(value, "caption", path)?,
    })
}

fn base_state(text: Option<String>, path: &str) -> Result<OptionalContentBaseState, JsError> {
    match text.as_deref() {
        None | Some("ON") => Ok(OptionalContentBaseState::On),
        Some("OFF") => Ok(OptionalContentBaseState::Off),
        Some("Unchanged") => Ok(OptionalContentBaseState::Unchanged),
        Some(other) => Err(JsError::new(&format!(
            "{path}: baseState must be ON, OFF or Unchanged, got `{other}`"
        ))),
    }
}

fn group_id(item: &JsValue, content: &OptionalContent, path: &str) -> Result<ObjectId, JsError> {
    if let Some(number) = item.as_f64() {
        if number.is_finite()
            && number.fract() == 0.0
            && number >= 0.0
            && number <= f64::from(u32::MAX)
        {
            return Ok(ObjectId::new(number as u32, 0));
        }
        return Err(JsError::new(&format!(
            "{path} must be a non-negative object number, an id string or a group name"
        )));
    }
    let Some(text) = item.as_string() else {
        return Err(JsError::new(&format!(
            "{path} must be an object number, an id string or a group name"
        )));
    };
    if let Some(group) = content
        .groups
        .iter()
        .find(|group| group.name.as_deref() == Some(text.as_str()))
    {
        return Ok(group.id);
    }
    let mut parts = text.split_whitespace();
    let number = parts
        .next()
        .and_then(|part| part.parse::<u32>().ok())
        .ok_or_else(|| JsError::new(&format!("{path}: unknown layer `{text}`")))?;
    let generation = match parts.next() {
        Some(part) => part
            .parse::<u16>()
            .map_err(|_| JsError::new(&format!("{path}: `{text}` is not an id or layer name")))?,
        None => 0,
    };
    if parts.next().is_some() {
        return Err(JsError::new(&format!(
            "{path}: `{text}` is not an id or layer name"
        )));
    }
    Ok(ObjectId::new(number, generation))
}

const MAX_LAYOUT_ENTRIES: usize = 4096;

/// The default configuration plus its optional layout fields.
pub(crate) struct OptionalContentDefaultArg {
    pub(crate) configuration: OptionalContentDefault,
    pub(crate) layout: OptionalContentLayout,
    pub(crate) has_layout: bool,
}

fn take_layout_entry(budget: &mut usize, path: &str) -> Result<(), JsError> {
    if *budget == 0 {
        return Err(JsError::new(&format!(
            "{path} has more than {MAX_LAYOUT_ENTRIES} layout entries"
        )));
    }
    *budget -= 1;
    Ok(())
}

fn order_array(
    value: &JsValue,
    path: &str,
    depth: usize,
    content: &OptionalContent,
    budget: &mut usize,
) -> Result<Vec<OcOrderEntry>, JsError> {
    if depth > 64 {
        return Err(JsError::new(&format!(
            "{path} is nested deeper than 64 levels"
        )));
    }
    let items = array(value, path)?;
    let mut out = Vec::with_capacity(items.length() as usize);
    for index in 0..items.length() {
        take_layout_entry(budget, path)?;
        let item = items.get(index);
        let item_path = format!("{path}[{index}]");
        if js_sys::Array::is_array(&item) {
            out.push(OcOrderEntry::Array(order_array(
                &item,
                &item_path,
                depth + 1,
                content,
                budget,
            )?));
        } else {
            out.push(OcOrderEntry::Group(group_id(&item, content, &item_path)?));
        }
    }
    Ok(out)
}

fn layout_ids(
    value: &JsValue,
    path: &str,
    content: &OptionalContent,
    budget: &mut usize,
) -> Result<Vec<ObjectId>, JsError> {
    let items = array(value, path)?;
    let mut ids = Vec::with_capacity(items.length() as usize);
    for index in 0..items.length() {
        take_layout_entry(budget, path)?;
        ids.push(group_id(
            &items.get(index),
            content,
            &format!("{path}[{index}]"),
        )?);
    }
    Ok(ids)
}

fn layout_groups(
    value: &JsValue,
    path: &str,
    content: &OptionalContent,
    budget: &mut usize,
) -> Result<Vec<Vec<ObjectId>>, JsError> {
    let groups = array(value, path)?;
    let mut out = Vec::with_capacity(groups.length() as usize);
    for group_index in 0..groups.length() {
        let group = groups.get(group_index);
        let group_path = format!("{path}[{group_index}]");
        out.push(layout_ids(&group, &group_path, content, budget)?);
    }
    Ok(out)
}

fn layout_arg(
    value: &JsValue,
    path: &str,
    content: &OptionalContent,
) -> Result<OptionalContentLayout, JsError> {
    let list_mode = match optional_text(value, "listMode", path)?.as_deref() {
        None | Some("AllPages") => OptionalContentListMode::AllPages,
        Some("VisiblePages") => OptionalContentListMode::VisiblePages,
        Some(other) => {
            return Err(JsError::new(&format!(
                "{path}: `listMode` must be AllPages or VisiblePages, got `{other}`"
            )));
        }
    };
    let mut budget = MAX_LAYOUT_ENTRIES;
    let order_entry = field(value, "order", path)?;
    let order = if order_entry.is_undefined() || order_entry.is_null() {
        Vec::new()
    } else {
        order_array(
            &order_entry,
            &format!("{path}.order"),
            1,
            content,
            &mut budget,
        )?
    };
    let groups_entry = field(value, "rbgroups", path)?;
    let rbgroups = if groups_entry.is_undefined() || groups_entry.is_null() {
        Vec::new()
    } else {
        layout_groups(
            &groups_entry,
            &format!("{path}.rbgroups"),
            content,
            &mut budget,
        )?
    };
    let locked_entry = field(value, "locked", path)?;
    let locked = if locked_entry.is_undefined() || locked_entry.is_null() {
        Vec::new()
    } else {
        layout_ids(
            &locked_entry,
            &format!("{path}.locked"),
            content,
            &mut budget,
        )?
    };
    Ok(OptionalContentLayout {
        order,
        rbgroups,
        locked,
        list_mode,
    })
}

pub(crate) fn optional_content_default_arg(
    value: &JsValue,
    content: Option<&OptionalContent>,
) -> Result<OptionalContentDefaultArg, JsError> {
    let path = "optionalContentDefault";
    require_object(value, path)?;
    check_keys(
        value,
        &[
            "baseState",
            "on",
            "off",
            "order",
            "rbgroups",
            "locked",
            "listMode",
        ],
        path,
    )?;
    let Some(content) = content else {
        return Err(JsError::new(
            "the document declares no optional content groups",
        ));
    };
    let default_state = content.base_state;
    let base_state = match optional_text(value, "baseState", path)? {
        Some(text) => base_state(Some(text), path)?,
        None => default_state,
    };
    let collect = |key: &str| -> Result<Vec<ObjectId>, JsError> {
        let entry = field(value, key, path)?;
        if entry.is_undefined() || entry.is_null() {
            return Ok(Vec::new());
        }
        let items = array(&entry, &format!("{path}.{key}"))?;
        let mut out = Vec::with_capacity(items.length() as usize);
        for index in 0..items.length() {
            out.push(group_id(
                &items.get(index),
                content,
                &format!("{path}.{key}[{index}]"),
            )?);
        }
        Ok(out)
    };
    let mut has_layout = false;
    for key in ["order", "rbgroups", "locked", "listMode"] {
        if !field(value, key, path)?.is_undefined() {
            has_layout = true;
        }
    }
    let layout = layout_arg(value, path, content)?;
    Ok(OptionalContentDefaultArg {
        configuration: OptionalContentDefault {
            base_state,
            on: collect("on")?,
            off: collect("off")?,
        },
        layout,
        has_layout,
    })
}

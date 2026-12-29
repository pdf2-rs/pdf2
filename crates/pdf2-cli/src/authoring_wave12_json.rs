//! JSON shapes for wave 12 authoring commands: field `/AA` actions, `/CO`
//! calculation order, widget `/MK` appearance characteristics and the
//! optional content default configuration.

use pdf2::{FieldAdditionalActionsDetail, OptionalContentBaseState, WidgetAppearance};

use crate::authoring_wave11_json::{field_value, optional_string};
use crate::json_parse::Value;
use crate::oc_layout_json::{self, RawLayout};
use crate::outlines_edit::{object_fields, string_field};

const MAX_ARRAY_ENTRIES: usize = 4096;

fn check_keys(fields: &[(String, Value)], allowed: &[&str], path: &str) -> Result<(), String> {
    for (key, _) in fields {
        if !allowed.contains(&key.as_str()) {
            return Err(format!("{path}: unknown field `{key}`"));
        }
    }
    Ok(())
}

fn trigger(
    fields: &[(String, Value)],
    key: &str,
    path: &str,
) -> Result<Option<pdf2::ActionDetail>, String> {
    match field_value(fields, key) {
        None | Some(Value::Null) => Ok(None),
        Some(item) => {
            crate::action_detail_json::action_detail_from_json(item, &format!("{path}.{key}"))
                .map(Some)
        }
    }
}

/// Convert a field `/AA` JSON object to [`FieldAdditionalActionsDetail`].
pub(crate) fn field_actions(value: &Value) -> Result<FieldAdditionalActionsDetail, String> {
    let path = "fieldAdditionalActions";
    let fields = object_fields(value, path)?;
    check_keys(
        fields,
        &["keystroke", "format", "validate", "calculate"],
        path,
    )?;
    Ok(FieldAdditionalActionsDetail {
        keystroke: trigger(fields, "keystroke", path)?,
        format: trigger(fields, "format", path)?,
        validate: trigger(fields, "validate", path)?,
        calculate: trigger(fields, "calculate", path)?,
    })
}

/// Convert a JSON array of field names to a calculation order.
pub(crate) fn calculation_order(value: &Value) -> Result<Vec<String>, String> {
    let path = "calculationOrder";
    let items = match value {
        Value::Array(items) => items,
        _ => return Err(format!("{path}: expected an array of field names")),
    };
    if items.len() > MAX_ARRAY_ENTRIES {
        return Err(format!(
            "{path}: too many entries ({} > {MAX_ARRAY_ENTRIES})",
            items.len()
        ));
    }
    let mut out = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        out.push(string_field(item, path, &format!("[{index}]"))?.to_owned());
    }
    Ok(out)
}

fn colour(fields: &[(String, Value)], key: &str, path: &str) -> Result<Option<[f64; 3]>, String> {
    match field_value(fields, key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(items)) => {
            if items.len() != 3 {
                return Err(format!("{path}: `{key}` needs exactly three components"));
            }
            let mut out = [0.0; 3];
            for (index, slot) in out.iter_mut().enumerate() {
                *slot = match &items[index] {
                    Value::Number(number) if number.is_finite() => *number,
                    _ => {
                        return Err(format!("{path}: `{key}[{index}]` must be a finite number"));
                    }
                };
            }
            Ok(Some(out))
        }
        Some(_) => Err(format!("{path}: `{key}` must be an array or null")),
    }
}

/// Convert a widget appearance JSON object to [`WidgetAppearance`].
pub(crate) fn widget_appearance(value: &Value) -> Result<WidgetAppearance, String> {
    let path = "widgetAppearance";
    let fields = object_fields(value, path)?;
    check_keys(
        fields,
        &["background", "border", "rotation", "caption"],
        path,
    )?;
    let rotation = match field_value(fields, "rotation") {
        None | Some(Value::Null) => 0,
        Some(Value::Number(number))
            if number.is_finite()
                && number.fract() == 0.0
                && *number >= i64::MIN as f64
                && *number <= i64::MAX as f64 =>
        {
            *number as i64
        }
        Some(_) => return Err(format!("{path}: `rotation` must be an integer")),
    };
    Ok(WidgetAppearance {
        background: colour(fields, "background", path)?,
        border: colour(fields, "border", path)?,
        rotation,
        caption: optional_string(fields, "caption", path)?,
    })
}

/// The optional content configuration array entries before id resolution.
pub(crate) struct OptionalContentConfigArgs {
    pub(crate) base_state: Option<OptionalContentBaseState>,
    pub(crate) on: Vec<String>,
    pub(crate) off: Vec<String>,
    pub(crate) layout: RawLayout,
}

fn group_list(fields: &[(String, Value)], key: &str, path: &str) -> Result<Vec<String>, String> {
    let items = match field_value(fields, key) {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(items)) => items,
        Some(_) => return Err(format!("{path}: `{key}` must be an array of names or ids")),
    };
    if items.len() > MAX_ARRAY_ENTRIES {
        return Err(format!(
            "{path}: too many `{key}` entries ({} > {MAX_ARRAY_ENTRIES})",
            items.len()
        ));
    }
    let mut out = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        out.push(string_field(item, path, &format!("{key}[{index}]"))?.to_owned());
    }
    Ok(out)
}

/// Convert an optional content default JSON object.
pub(crate) fn optional_content_config(value: &Value) -> Result<OptionalContentConfigArgs, String> {
    let path = "optionalContentDefault";
    let fields = object_fields(value, path)?;
    check_keys(
        fields,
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
    let base_state = match optional_string(fields, "baseState", path)?.as_deref() {
        None => None,
        Some("ON") => Some(OptionalContentBaseState::On),
        Some("OFF") => Some(OptionalContentBaseState::Off),
        Some("Unchanged") => Some(OptionalContentBaseState::Unchanged),
        Some(other) => {
            return Err(format!(
                "{path}: `baseState` must be ON, OFF or Unchanged, got `{other}`"
            ));
        }
    };
    Ok(OptionalContentConfigArgs {
        base_state,
        on: group_list(fields, "on", path)?,
        off: group_list(fields, "off", path)?,
        layout: oc_layout_json::parse_layout(fields, path)?,
    })
}

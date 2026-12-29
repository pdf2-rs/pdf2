//! JSON shapes for wave 11 authoring commands.
//!
//! Action objects mirror what `additional-actions --json` prints; collections
//! mirror `collection --json`; choice options accept strings or
//! `{export, display}` objects.

use pdf2::{
    Action, ActionDetail, CatalogAdditionalActionsDetail, ChoiceOption, Collection,
    CollectionField, CollectionSort, Destination, DestinationKind, PageAdditionalActionsDetail,
    RemoteDestination,
};

use crate::json_parse::Value;
use crate::outlines_edit::{object_fields, string_field};

const MAX_ARRAY_ENTRIES: usize = 4096;

pub(crate) fn check_keys(
    fields: &[(String, Value)],
    allowed: &[&str],
    path: &str,
) -> Result<(), String> {
    for (key, _) in fields {
        if !allowed.contains(&key.as_str()) {
            return Err(format!("{path}: unknown field `{key}`"));
        }
    }
    Ok(())
}

pub(crate) fn field_value<'a>(fields: &'a [(String, Value)], key: &str) -> Option<&'a Value> {
    fields
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value)
}

fn required_string(fields: &[(String, Value)], key: &str, path: &str) -> Result<String, String> {
    let item = field_value(fields, key).ok_or_else(|| format!("{path}: missing `{key}`"))?;
    string_field(item, path, key).map(str::to_owned)
}

pub(crate) fn optional_string(
    fields: &[(String, Value)],
    key: &str,
    path: &str,
) -> Result<Option<String>, String> {
    match field_value(fields, key) {
        None | Some(Value::Null) => Ok(None),
        Some(item) => string_field(item, path, key).map(|text| Some(text.to_owned())),
    }
}

pub(crate) fn optional_bool(
    fields: &[(String, Value)],
    key: &str,
    default: bool,
    path: &str,
) -> Result<bool, String> {
    match field_value(fields, key) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Bool(flag)) => Ok(*flag),
        Some(_) => Err(format!("{path}: `{key}` must be true or false")),
    }
}

fn integer(value: &Value, path: &str, key: &str) -> Result<i64, String> {
    match value {
        Value::Number(number)
            if number.is_finite()
                && number.fract() == 0.0
                && *number >= i64::MIN as f64
                && *number <= i64::MAX as f64 =>
        {
            Ok(*number as i64)
        }
        _ => Err(format!("{path}: `{key}` must be an integer")),
    }
}

fn page_index(value: &Value, path: &str, key: &str) -> Result<usize, String> {
    match value {
        Value::Number(number)
            if number.is_finite()
                && number.fract() == 0.0
                && *number >= 1.0
                && *number <= usize::MAX as f64 =>
        {
            Ok(*number as usize - 1)
        }
        _ => Err(format!("{path}: `{key}` must be a positive integer")),
    }
}

pub(crate) fn optional_page(
    fields: &[(String, Value)],
    key: &str,
    path: &str,
) -> Result<Option<usize>, String> {
    match field_value(fields, key) {
        None | Some(Value::Null) => Ok(None),
        Some(item) => page_index(item, path, key).map(Some),
    }
}

pub(crate) fn destination_kind(
    fields: &[(String, Value)],
    path: &str,
) -> Result<DestinationKind, String> {
    match optional_string(fields, "kind", path)?.as_deref() {
        None | Some("fit") => Ok(DestinationKind::Fit),
        Some("fitHorizontally") => Ok(DestinationKind::FitHorizontally),
        Some("fitVertically") => Ok(DestinationKind::FitVertically),
        Some("fitRectangle") => Ok(DestinationKind::FitRectangle),
        Some("xyz") => Ok(DestinationKind::Xyz),
        Some("unknown") => Ok(DestinationKind::Unknown),
        Some(other) => Err(format!("{path}: unknown destination kind `{other}`")),
    }
}

pub(crate) fn file_name(fields: &[(String, Value)], path: &str) -> Result<String, String> {
    if let Some(item) = field_value(fields, "file")
        && !matches!(item, Value::Null)
    {
        return string_field(item, path, "file").map(str::to_owned);
    }
    required_string(fields, "target", path)
}

pub(crate) fn remote_destination_from_json(
    fields: &[(String, Value)],
    path: &str,
) -> Result<RemoteDestination, String> {
    let page = optional_page(fields, "page", path)?;
    let name = optional_string(fields, "name", path)?;
    match (page, name) {
        (Some(page), None) => Ok(RemoteDestination {
            page: Some(page),
            kind: destination_kind(fields, path)?,
            name: None,
        }),
        (None, Some(name)) => Ok(RemoteDestination {
            page: None,
            kind: DestinationKind::Unknown,
            name: Some(name),
        }),
        (None, None) => Err(format!(
            "{path}: a remote destination needs `page` or `name`"
        )),
        (Some(_), Some(_)) => Err(format!(
            "{path}: a remote destination cannot name both `page` and `name`"
        )),
    }
}

pub(crate) fn action_from_json(value: &Value, path: &str) -> Result<Action, String> {
    let fields = object_fields(value, path)?;
    check_keys(
        fields,
        &[
            "action",
            "target",
            "page",
            "kind",
            "file",
            "newWindow",
            "name",
            "fields",
            "hidden",
            "thread",
        ],
        path,
    )?;
    let kind = required_string(fields, "action", path)?;
    match kind.as_str() {
        "uri" => Ok(Action::Uri(required_string(fields, "target", path)?)),
        "goto" => {
            let page = optional_page(fields, "page", path)?
                .or(optional_page(fields, "target", path)?)
                .ok_or_else(|| format!("{path}: missing `page`"))?;
            Ok(Action::GoTo(Destination {
                page: Some(page),
                page_ref: None,
                kind: destination_kind(fields, path)?,
            }))
        }
        "gotor" => Ok(Action::GoToR {
            file: file_name(fields, path)?,
            destination: remote_destination_from_json(fields, path)?,
            new_window: optional_bool(fields, "newWindow", false, path)?,
        }),
        "launch" => Ok(Action::Launch {
            file: file_name(fields, path)?,
        }),
        "thread" => Ok(Action::Thread {
            file: optional_string(fields, "file", path)?,
            thread: optional_string(fields, "thread", path)?,
        }),
        "hide" => {
            let fields_list = match field_value(fields, "fields") {
                None | Some(Value::Null) => Vec::new(),
                Some(Value::Array(items)) => {
                    if items.len() > MAX_ARRAY_ENTRIES {
                        return Err(format!(
                            "{path}: too many entries in `fields` ({} > {MAX_ARRAY_ENTRIES})",
                            items.len()
                        ));
                    }
                    let mut out = Vec::with_capacity(items.len());
                    for (index, item) in items.iter().enumerate() {
                        out.push(string_field(item, path, &format!("fields[{index}]"))?.to_owned());
                    }
                    out
                }
                Some(_) => return Err(format!("{path}: `fields` must be an array of strings")),
            };
            Ok(Action::Hide {
                fields: fields_list,
                hidden: optional_bool(fields, "hidden", true, path)?,
            })
        }
        "named" => {
            let name = optional_string(fields, "name", path)?
                .or(optional_string(fields, "target", path)?)
                .ok_or_else(|| format!("{path}: missing `name`"))?;
            Ok(Action::Named(name))
        }
        other => Err(format!("{path}: unsupported action kind `{other}`")),
    }
}

fn trigger(
    fields: &[(String, Value)],
    key: &str,
    path: &str,
) -> Result<Option<ActionDetail>, String> {
    match field_value(fields, key) {
        None | Some(Value::Null) => Ok(None),
        Some(item) => {
            crate::action_detail_json::action_detail_from_json(item, &format!("{path}.{key}"))
                .map(Some)
        }
    }
}

/// Convert a catalog `/AA` JSON object to [`CatalogAdditionalActionsDetail`].
pub(crate) fn catalog_actions(value: &Value) -> Result<CatalogAdditionalActionsDetail, String> {
    let path = "additionalActions";
    let fields = object_fields(value, path)?;
    check_keys(
        fields,
        &["willClose", "willSave", "didSave", "willPrint", "didPrint"],
        path,
    )?;
    Ok(CatalogAdditionalActionsDetail {
        will_close: trigger(fields, "willClose", path)?,
        will_save: trigger(fields, "willSave", path)?,
        did_save: trigger(fields, "didSave", path)?,
        will_print: trigger(fields, "willPrint", path)?,
        did_print: trigger(fields, "didPrint", path)?,
    })
}

/// Convert a page `/AA` JSON object to [`PageAdditionalActionsDetail`].
pub(crate) fn page_actions(value: &Value) -> Result<PageAdditionalActionsDetail, String> {
    let path = "pageAdditionalActions";
    let fields = object_fields(value, path)?;
    check_keys(fields, &["open", "close"], path)?;
    Ok(PageAdditionalActionsDetail {
        open: trigger(fields, "open", path)?,
        close: trigger(fields, "close", path)?,
    })
}

/// Convert a `/Collection` JSON object to [`Collection`].
pub(crate) fn collection(value: &Value) -> Result<Collection, String> {
    let path = "collection";
    let fields = object_fields(value, path)?;
    check_keys(fields, &["view", "sort", "fields"], path)?;
    let view = optional_string(fields, "view", path)?;
    let sort = match field_value(fields, "sort") {
        None | Some(Value::Null) => None,
        Some(Value::Object(sort_fields)) => {
            let sort_path = "collection.sort";
            check_keys(sort_fields, &["key", "ascending"], sort_path)?;
            Some(CollectionSort {
                key: required_string(sort_fields, "key", sort_path)?,
                ascending: optional_bool(sort_fields, "ascending", true, sort_path)?,
            })
        }
        Some(_) => return Err("collection: `sort` must be an object or null".to_owned()),
    };
    let fields_list = match field_value(fields, "fields") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(items)) => {
            if items.len() > MAX_ARRAY_ENTRIES {
                return Err(format!(
                    "collection.fields: too many entries ({} > {MAX_ARRAY_ENTRIES})",
                    items.len()
                ));
            }
            let mut out = Vec::with_capacity(items.len());
            for (index, item) in items.iter().enumerate() {
                let item_path = format!("collection.fields[{index}]");
                let item_fields = object_fields(item, &item_path)?;
                check_keys(
                    item_fields,
                    &["name", "subtype", "order", "readOnly", "hidden", "editable"],
                    &item_path,
                )?;
                let order = match field_value(item_fields, "order") {
                    None | Some(Value::Null) => None,
                    Some(number) => Some(integer(number, &item_path, "order")?),
                };
                out.push(CollectionField {
                    name: required_string(item_fields, "name", &item_path)?,
                    subtype: optional_string(item_fields, "subtype", &item_path)?
                        .unwrap_or_else(|| "S".to_owned()),
                    order,
                    read_only: optional_bool(item_fields, "readOnly", false, &item_path)?,
                    hidden: optional_bool(item_fields, "hidden", false, &item_path)?,
                    editable: optional_bool(item_fields, "editable", false, &item_path)?,
                });
            }
            out
        }
        Some(_) => return Err("collection: `fields` must be an array".to_owned()),
    };
    Ok(Collection {
        view,
        sort,
        fields: fields_list,
    })
}

/// Convert a field options JSON array to [`ChoiceOption`] values.
pub(crate) fn field_options(value: &Value) -> Result<Vec<ChoiceOption>, String> {
    let Value::Array(items) = value else {
        return Err("options: expected a JSON array".to_owned());
    };
    if items.len() > MAX_ARRAY_ENTRIES {
        return Err(format!(
            "options: too many entries ({} > {MAX_ARRAY_ENTRIES})",
            items.len()
        ));
    }
    let mut out = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let path = format!("options[{index}]");
        match item {
            Value::String(text) => out.push(ChoiceOption {
                export: text.clone(),
                display: text.clone(),
            }),
            Value::Object(fields) => {
                check_keys(fields, &["export", "display"], &path)?;
                let export = required_string(fields, "export", &path)?;
                let display =
                    optional_string(fields, "display", &path)?.unwrap_or_else(|| export.clone());
                out.push(ChoiceOption { export, display });
            }
            _ => {
                return Err(format!(
                    "{path}: an option must be a string or an {{export, display}} object"
                ));
            }
        }
    }
    Ok(out)
}

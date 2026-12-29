//! Wave 11 authoring bindings: additional actions, collections, annotation
//! replies and choice-field options.

use pdf2::{
    Action, CatalogAdditionalActions, ChoiceOption, Collection, CollectionField, CollectionSort,
    Destination, DestinationKind, PageAdditionalActions, RemoteDestination,
};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

const MAX_ARRAY_ENTRIES: usize = 4096;

pub(crate) fn field(value: &JsValue, key: &str, path: &str) -> Result<JsValue, JsError> {
    js_sys::Reflect::get(value, &JsValue::from_str(key))
        .map_err(|_| JsError::new(&format!("{path}: reading `{key}`")))
}

pub(crate) fn require_object(value: &JsValue, path: &str) -> Result<(), JsError> {
    if !value.is_object() || value.is_array() {
        return Err(JsError::new(&format!("{path} must be an object")));
    }
    Ok(())
}

pub(crate) fn check_keys(value: &JsValue, allowed: &[&str], path: &str) -> Result<(), JsError> {
    let object: js_sys::Object = value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new(&format!("{path} must be an object")))?;
    for key in js_sys::Object::keys(&object).iter() {
        let name = key.as_string().unwrap_or_default();
        if !allowed.contains(&name.as_str()) {
            return Err(JsError::new(&format!("{path}: unknown field `{name}`")));
        }
    }
    Ok(())
}

fn required_text(value: &JsValue, key: &str, path: &str) -> Result<String, JsError> {
    let entry = field(value, key, path)?;
    if entry.is_undefined() {
        return Err(JsError::new(&format!("{path}: missing `{key}`")));
    }
    entry
        .as_string()
        .ok_or_else(|| JsError::new(&format!("{path}: `{key}` must be a string")))
}

pub(crate) fn optional_text(
    value: &JsValue,
    key: &str,
    path: &str,
) -> Result<Option<String>, JsError> {
    let entry = field(value, key, path)?;
    if entry.is_undefined() || entry.is_null() {
        return Ok(None);
    }
    entry
        .as_string()
        .map(Some)
        .ok_or_else(|| JsError::new(&format!("{path}: `{key}` must be a string or null")))
}

pub(crate) fn optional_bool(
    value: &JsValue,
    key: &str,
    default: bool,
    path: &str,
) -> Result<bool, JsError> {
    let entry = field(value, key, path)?;
    if entry.is_undefined() || entry.is_null() {
        return Ok(default);
    }
    entry
        .as_bool()
        .ok_or_else(|| JsError::new(&format!("{path}: `{key}` must be true or false")))
}

pub(crate) fn array(value: &JsValue, path: &str) -> Result<js_sys::Array, JsError> {
    let array: js_sys::Array = value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new(&format!("{path} must be an array")))?;
    if array.length() as usize > MAX_ARRAY_ENTRIES {
        return Err(JsError::new(&format!(
            "{path}: too many entries ({}, limit {MAX_ARRAY_ENTRIES})",
            array.length()
        )));
    }
    Ok(array)
}

pub(crate) fn string_list(value: &JsValue, path: &str) -> Result<Vec<String>, JsError> {
    if value.is_undefined() || value.is_null() {
        return Ok(Vec::new());
    }
    let array = array(value, path)?;
    let mut out = Vec::with_capacity(array.length() as usize);
    for index in 0..array.length() {
        let text = array
            .get(index)
            .as_string()
            .ok_or_else(|| JsError::new(&format!("{path}[{index}] must be a string")))?;
        out.push(text);
    }
    Ok(out)
}

fn page_number(value: &JsValue, key: &str, path: &str) -> Result<Option<usize>, JsError> {
    let entry = field(value, key, path)?;
    if entry.is_undefined() || entry.is_null() {
        return Ok(None);
    }
    let number = entry
        .as_f64()
        .filter(|number| number.is_finite() && number.fract() == 0.0 && *number >= 1.0)
        .ok_or_else(|| JsError::new(&format!("{path}: `{key}` must be a positive integer")))?;
    let page = usize::try_from(number as u64)
        .map_err(|_| JsError::new(&format!("{path}: `{key}` is too large")))?;
    Ok(Some(page - 1))
}

fn destination_kind(value: &JsValue, path: &str) -> Result<DestinationKind, JsError> {
    match optional_text(value, "kind", path)?.as_deref() {
        None | Some("fit") => Ok(DestinationKind::Fit),
        Some("fitHorizontally") => Ok(DestinationKind::FitHorizontally),
        Some("fitVertically") => Ok(DestinationKind::FitVertically),
        Some("fitRectangle") => Ok(DestinationKind::FitRectangle),
        Some("xyz") => Ok(DestinationKind::Xyz),
        Some("unknown") => Ok(DestinationKind::Unknown),
        Some(other) => Err(JsError::new(&format!(
            "{path}: unknown destination kind `{other}`"
        ))),
    }
}

fn file_text(value: &JsValue, path: &str) -> Result<String, JsError> {
    let file = field(value, "file", path)?;
    if !file.is_undefined() && !file.is_null() {
        return file
            .as_string()
            .ok_or_else(|| JsError::new(&format!("{path}: `file` must be a string")));
    }
    let target = field(value, "target", path)?;
    target
        .as_string()
        .ok_or_else(|| JsError::new(&format!("{path}: `file` or `target` must be a string")))
}

/// Parse one action object in the shape `links()` and `openAction()` return.
pub(crate) fn action_arg(value: &JsValue, path: &str) -> Result<Action, JsError> {
    action_arg_inner(value, path, false)
}

/// Parse one action object, accepting a `next` chain key for [`ActionStep`].
pub(crate) fn action_arg_with_next(value: &JsValue, path: &str) -> Result<Action, JsError> {
    action_arg_inner(value, path, true)
}

fn action_arg_inner(value: &JsValue, path: &str, allow_next: bool) -> Result<Action, JsError> {
    require_object(value, path)?;
    let mut allowed = vec![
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
    ];
    if allow_next {
        allowed.push("next");
    }
    check_keys(value, &allowed, path)?;
    let kind = required_text(value, "action", path)?;
    match kind.as_str() {
        "uri" => {
            let target = field(value, "target", path)?;
            let uri = target
                .as_string()
                .ok_or_else(|| JsError::new(&format!("{path}: `target` must be a string")))?;
            Ok(Action::Uri(uri))
        }
        "goto" => {
            let page = page_number(value, "page", path)?
                .or(page_number(value, "target", path)?)
                .ok_or_else(|| JsError::new(&format!("{path}: missing `page`")))?;
            Ok(Action::GoTo(Destination {
                page: Some(page),
                page_ref: None,
                kind: destination_kind(value, path)?,
            }))
        }
        "gotor" => {
            let file = file_text(value, path)?;
            let page = page_number(value, "page", path)?;
            let name = optional_text(value, "name", path)?;
            let destination = match (page, name) {
                (Some(page), None) => RemoteDestination {
                    page: Some(page),
                    kind: destination_kind(value, path)?,
                    name: None,
                },
                (None, Some(name)) => RemoteDestination {
                    page: None,
                    kind: DestinationKind::Unknown,
                    name: Some(name),
                },
                (None, None) => {
                    return Err(JsError::new(&format!(
                        "{path}: a remote destination needs `page` or `name`"
                    )));
                }
                (Some(_), Some(_)) => {
                    return Err(JsError::new(&format!(
                        "{path}: a remote destination cannot name both `page` and `name`"
                    )));
                }
            };
            Ok(Action::GoToR {
                file,
                destination,
                new_window: optional_bool(value, "newWindow", false, path)?,
            })
        }
        "launch" => Ok(Action::Launch {
            file: file_text(value, path)?,
        }),
        "thread" => {
            let file_field = field(value, "file", path)?;
            let file = if file_field.is_undefined() || file_field.is_null() {
                None
            } else {
                Some(
                    file_field
                        .as_string()
                        .ok_or_else(|| JsError::new(&format!("{path}: `file` must be a string")))?,
                )
            };
            Ok(Action::Thread {
                file,
                thread: optional_text(value, "thread", path)?,
            })
        }
        "hide" => {
            let fields = string_list(&field(value, "fields", path)?, &format!("{path}.fields"))?;
            Ok(Action::Hide {
                fields,
                hidden: optional_bool(value, "hidden", true, path)?,
            })
        }
        "named" => {
            let name = optional_text(value, "name", path)?
                .or(optional_text(value, "target", path)?)
                .ok_or_else(|| JsError::new(&format!("{path}: missing `name`")))?;
            Ok(Action::Named(name))
        }
        other => Err(JsError::new(&format!(
            "{path}: unsupported action kind `{other}`"
        ))),
    }
}

pub(crate) fn trigger(value: &JsValue, key: &str, path: &str) -> Result<Option<Action>, JsError> {
    let entry = field(value, key, path)?;
    if entry.is_undefined() || entry.is_null() {
        return Ok(None);
    }
    action_arg(&entry, &format!("{path}.{key}")).map(Some)
}

pub(crate) fn catalog_actions_arg(
    value: &JsValue,
    path: &str,
) -> Result<CatalogAdditionalActions, JsError> {
    require_object(value, path)?;
    check_keys(
        value,
        &["willClose", "willSave", "didSave", "willPrint", "didPrint"],
        path,
    )?;
    Ok(CatalogAdditionalActions {
        will_close: trigger(value, "willClose", path)?,
        will_save: trigger(value, "willSave", path)?,
        did_save: trigger(value, "didSave", path)?,
        will_print: trigger(value, "willPrint", path)?,
        did_print: trigger(value, "didPrint", path)?,
    })
}

pub(crate) fn page_actions_arg(
    value: &JsValue,
    path: &str,
) -> Result<PageAdditionalActions, JsError> {
    require_object(value, path)?;
    check_keys(value, &["open", "close"], path)?;
    Ok(PageAdditionalActions {
        open: trigger(value, "open", path)?,
        close: trigger(value, "close", path)?,
    })
}

pub(crate) fn collection_arg(value: &JsValue) -> Result<Collection, JsError> {
    let path = "collection";
    require_object(value, path)?;
    check_keys(value, &["view", "sort", "fields"], path)?;
    let view = optional_text(value, "view", path)?;
    let sort_field = field(value, "sort", path)?;
    let sort = if sort_field.is_undefined() || sort_field.is_null() {
        None
    } else {
        let sort_path = "collection.sort";
        require_object(&sort_field, sort_path)?;
        check_keys(&sort_field, &["key", "ascending"], sort_path)?;
        Some(CollectionSort {
            key: required_text(&sort_field, "key", sort_path)?,
            ascending: optional_bool(&sort_field, "ascending", true, sort_path)?,
        })
    };
    let fields_field = field(value, "fields", path)?;
    let fields = if fields_field.is_undefined() || fields_field.is_null() {
        Vec::new()
    } else {
        let items = array(&fields_field, "collection.fields")?;
        let mut fields = Vec::with_capacity(items.length() as usize);
        for index in 0..items.length() {
            let item = items.get(index);
            let item_path = format!("collection.fields[{index}]");
            require_object(&item, &item_path)?;
            check_keys(
                &item,
                &["name", "subtype", "order", "readOnly", "hidden", "editable"],
                &item_path,
            )?;
            let order_field = field(&item, "order", &item_path)?;
            let order = if order_field.is_undefined() || order_field.is_null() {
                None
            } else {
                let number = order_field
                    .as_f64()
                    .filter(|number| {
                        number.is_finite()
                            && number.fract() == 0.0
                            && *number >= i64::MIN as f64
                            && *number <= i64::MAX as f64
                    })
                    .ok_or_else(|| {
                        JsError::new(&format!("{item_path}: `order` must be an integer"))
                    })?;
                Some(number as i64)
            };
            fields.push(CollectionField {
                name: required_text(&item, "name", &item_path)?,
                subtype: optional_text(&item, "subtype", &item_path)?.unwrap_or_else(|| "S".into()),
                order,
                read_only: optional_bool(&item, "readOnly", false, &item_path)?,
                hidden: optional_bool(&item, "hidden", false, &item_path)?,
                editable: optional_bool(&item, "editable", false, &item_path)?,
            });
        }
        fields
    };
    Ok(Collection { view, sort, fields })
}

pub(crate) fn field_options_arg(value: &JsValue) -> Result<Vec<ChoiceOption>, JsError> {
    let items = array(value, "options")?;
    let mut options = Vec::with_capacity(items.length() as usize);
    for index in 0..items.length() {
        let item = items.get(index);
        if let Some(text) = item.as_string() {
            options.push(ChoiceOption {
                export: text.clone(),
                display: text,
            });
            continue;
        }
        let path = format!("options[{index}]");
        require_object(&item, &path)?;
        check_keys(&item, &["export", "display"], &path)?;
        let export = required_text(&item, "export", &path)?;
        let display = optional_text(&item, "display", &path)?.unwrap_or_else(|| export.clone());
        options.push(ChoiceOption { export, display });
    }
    Ok(options)
}

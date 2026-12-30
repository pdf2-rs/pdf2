//! Parse the outline array accepted by `setOutlines`.
//!
//! The object shape follows `pdf2 set-outlines`' JSON schema: nested bookmark
//! objects with `title`, optional `destination` (`page`, `view`, `top`,
//! `left`, `zoom`, `rect`), `open`, `bold`, `italic` and `children`. A flat
//! one-based `page` is accepted as shorthand for `{"page": n, "view": "fit"}`.

use pdf2::{DestinationView, NamedDestinationEntry, OutlineDestination, StyledOutlineEntry};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

use super::values::{array_len, field, optional_bool, present_field, require_object};

/// Deepest bookmark tree accepted, matching the library's outline reader and
/// authoring validation.
const MAX_OUTLINE_DEPTH: usize = 64;
/// Most bookmark entries accepted in one tree, matching the library's outline
/// node ceiling.
const MAX_OUTLINE_NODES: usize = 65_536;
const ENTRY_FIELDS: &[&str] = &[
    "title",
    "destination",
    "page",
    "action",
    "open",
    "bold",
    "italic",
    "colour",
    "children",
];
const DESTINATION_FIELDS: &[&str] = &["page", "view", "top", "left", "zoom", "rect"];

/// Decode the outer array of bookmark objects.
pub(crate) fn entries_arg(value: &JsValue) -> Result<Vec<StyledOutlineEntry>, JsError> {
    let array: js_sys::Array = value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new("outlines must be an array of bookmark objects"))?;
    let length = array_len(&array, "outlines", MAX_OUTLINE_NODES)?;
    let mut entries = Vec::with_capacity(length);
    let mut nodes = 0usize;
    for index in 0..length {
        let path = format!("bookmark {}", index + 1);
        entries.push(entry_arg(&array.get(index as u32), &path, 0, &mut nodes)?);
    }
    Ok(entries)
}

fn check_keys(value: &JsValue, allowed: &[&str], path: &str) -> Result<(), JsError> {
    let object: js_sys::Object = value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new(&format!("{path}: expected an object")))?;
    let keys = js_sys::Object::keys(&object);
    for index in 0..keys.length() {
        let key = keys.get(index).as_string().unwrap_or_default();
        if !allowed.contains(&key.as_str()) {
            return Err(JsError::new(&format!("{path}: unknown field `{key}`")));
        }
    }
    Ok(())
}

fn entry_arg(
    value: &JsValue,
    path: &str,
    depth: usize,
    nodes: &mut usize,
) -> Result<StyledOutlineEntry, JsError> {
    if depth > MAX_OUTLINE_DEPTH {
        return Err(JsError::new(&format!(
            "{path}: bookmark tree is nested deeper than {MAX_OUTLINE_DEPTH} levels"
        )));
    }
    *nodes += 1;
    if *nodes > MAX_OUTLINE_NODES {
        return Err(JsError::new(&format!(
            "outlines exceed the {MAX_OUTLINE_NODES} bookmark limit"
        )));
    }
    require_object(value, path)?;
    check_keys(value, ENTRY_FIELDS, path)?;
    let title_field = field(value, "title")?;
    if title_field.is_undefined() {
        return Err(JsError::new(&format!("{path}: missing `title`")));
    }
    let title = title_field
        .as_string()
        .ok_or_else(|| JsError::new(&format!("{path}: `title` must be a string")))?;

    let destination_field = present_field(value, "destination")?;
    let page_field = present_field(value, "page")?;
    if destination_field.is_some() && page_field.is_some() {
        return Err(JsError::new(&format!(
            "{path}: give `destination` or `page`, not both"
        )));
    }
    let destination = if let Some(destination) = destination_field {
        if destination.is_null() {
            None
        } else {
            Some(destination_arg(
                &destination,
                &format!("{path} > destination"),
            )?)
        }
    } else if let Some(page) = page_field {
        if page.is_null() {
            None
        } else {
            Some(OutlineDestination {
                page: page_number(&page, &format!("{path} > page"))? - 1,
                view: DestinationView::Fit,
            })
        }
    } else {
        None
    };

    let action = match present_field(value, "action")? {
        None => None,
        Some(action) if action.is_null() => None,
        Some(action) => Some(crate::editing::action_detail_args::action_step_arg(
            &action,
            &format!("{path} > action"),
        )?),
    };
    let open = optional_bool(value, "open", path)?;
    let bold = optional_bool(value, "bold", path)?;
    let italic = optional_bool(value, "italic", path)?;
    let colour = match present_field(value, "colour")? {
        None => None,
        Some(colour) if colour.is_null() => None,
        Some(colour) => Some(colour_arg(&colour, &format!("{path} > colour"))?),
    };
    let children = match field(value, "children")? {
        field if field.is_undefined() => Vec::new(),
        field => {
            let array: js_sys::Array = field
                .dyn_into()
                .map_err(|_| JsError::new(&format!("{path}: `children` must be an array")))?;
            let remaining = MAX_OUTLINE_NODES.saturating_sub(*nodes);
            let length = array_len(&array, &format!("{path} > `children`"), remaining)?;
            let mut children = Vec::with_capacity(length);
            for index in 0..length {
                children.push(entry_arg(
                    &array.get(index as u32),
                    &format!("{path} > children[{}]", index + 1),
                    depth + 1,
                    nodes,
                )?);
            }
            children
        }
    };

    Ok(StyledOutlineEntry {
        title,
        destination,
        action,
        open,
        bold,
        italic,
        colour,
        children,
    })
}

fn colour_arg(value: &JsValue, path: &str) -> Result<[f64; 3], JsError> {
    let array: js_sys::Array = value.clone().dyn_into().map_err(|_| {
        JsError::new(&format!(
            "{path}: `colour` must be an array of three numbers"
        ))
    })?;
    if array.length() != 3 {
        return Err(JsError::new(&format!(
            "{path}: `colour` must be an array of three numbers"
        )));
    }
    let mut colour = [0.0; 3];
    for (slot, item) in colour.iter_mut().zip(0..3) {
        let number = array
            .get(item)
            .as_f64()
            .filter(|value| value.is_finite() && (0.0..=1.0).contains(value))
            .ok_or_else(|| {
                JsError::new(&format!(
                    "{path}: `colour` components must be finite and in 0..=1"
                ))
            })?;
        *slot = number;
    }
    Ok(colour)
}

pub(crate) fn destination_arg(value: &JsValue, path: &str) -> Result<OutlineDestination, JsError> {
    require_object(value, path)?;
    check_keys(value, DESTINATION_FIELDS, path)?;
    let page = match present_field(value, "page")? {
        Some(page) if !page.is_null() => page_number(&page, path)?,
        _ => return Err(JsError::new(&format!("{path}: missing `page`"))),
    };
    let view_field = present_field(value, "view")?;
    let view = match view_field {
        None => String::from("fit"),
        Some(view) if view.is_null() => {
            return Err(JsError::new(&format!("{path}: `view` must be a string")));
        }
        Some(view) => view
            .as_string()
            .ok_or_else(|| JsError::new(&format!("{path}: `view` must be a string")))?,
    };
    let top = optional_number(value, "top", path)?;
    let left = optional_number(value, "left", path)?;
    let zoom = optional_number(value, "zoom", path)?;
    let rect = match present_field(value, "rect")? {
        None => None,
        Some(rect) => Some(rect_arg(&rect, path)?),
    };
    let view = match view.as_str() {
        "fit" => {
            if top.is_some() || left.is_some() || zoom.is_some() || rect.is_some() {
                return Err(JsError::new(&format!(
                    "{path}: view `fit` takes no extra fields"
                )));
            }
            DestinationView::Fit
        }
        "fit-h" => {
            if left.is_some() || zoom.is_some() || rect.is_some() {
                return Err(JsError::new(&format!(
                    "{path}: view `fit-h` only takes `top`"
                )));
            }
            DestinationView::FitHorizontally(top.flatten())
        }
        "fit-v" => {
            if top.is_some() || zoom.is_some() || rect.is_some() {
                return Err(JsError::new(&format!(
                    "{path}: view `fit-v` only takes `left`"
                )));
            }
            DestinationView::FitVertically(left.flatten())
        }
        "fit-r" => {
            if top.is_some() || left.is_some() || zoom.is_some() {
                return Err(JsError::new(&format!(
                    "{path}: view `fit-r` only takes `rect`"
                )));
            }
            let rect =
                rect.ok_or_else(|| JsError::new(&format!("{path}: view `fit-r` needs `rect`")))?;
            DestinationView::FitRectangle(rect)
        }
        "xyz" => {
            if rect.is_some() {
                return Err(JsError::new(&format!(
                    "{path}: view `xyz` takes `left`, `top` and `zoom`"
                )));
            }
            DestinationView::Xyz {
                left: left.flatten(),
                top: top.flatten(),
                zoom: zoom.flatten(),
            }
        }
        other => {
            return Err(JsError::new(&format!(
                "{path}: unknown view `{other}` (expected fit, fit-h, fit-v, fit-r or xyz)"
            )));
        }
    };
    Ok(OutlineDestination {
        page: page - 1,
        view,
    })
}

pub(crate) fn page_number(value: &JsValue, path: &str) -> Result<usize, JsError> {
    let number = value
        .as_f64()
        .ok_or_else(|| JsError::new(&format!("{path}: `page` must be a positive integer")))?;
    if !number.is_finite() || number < 1.0 || number.fract() != 0.0 || number > usize::MAX as f64 {
        return Err(JsError::new(&format!(
            "{path}: `page` must be a positive integer"
        )));
    }
    Ok(number as usize)
}

fn optional_number(value: &JsValue, key: &str, path: &str) -> Result<Option<Option<f64>>, JsError> {
    match present_field(value, key)? {
        None => Ok(None),
        Some(field) if field.is_null() => Ok(Some(None)),
        Some(field) => {
            let number = field
                .as_f64()
                .filter(|value| value.is_finite())
                .ok_or_else(|| {
                    JsError::new(&format!("{path}: `{key}` must be a finite number or null"))
                })?;
            Ok(Some(Some(number)))
        }
    }
}

/// Decode the named destinations array accepted by `setNamedDestinations`.
///
/// Each entry has a `name` and either a `destination` object shaped like the
/// outline destination (`page`, optional `view` with its coordinates or
/// `rect`) or a flat one-based `page` shorthand for a `/Fit` destination.
pub(crate) fn named_destinations_arg(
    value: &JsValue,
) -> Result<Vec<NamedDestinationEntry>, JsError> {
    let array: js_sys::Array = value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new("named destinations must be an array of objects"))?;
    let length = array_len(&array, "named destinations", 4096)?;
    let mut entries = Vec::with_capacity(length);
    for index in 0..length {
        let path = format!("named destination {}", index + 1);
        let item = array.get(index as u32);
        require_object(&item, &path)?;
        check_keys(&item, &["name", "destination", "page"], &path)?;
        let name = field(&item, "name")?
            .as_string()
            .ok_or_else(|| JsError::new(&format!("{path}: `name` must be a string")))?;
        let destination_field = present_field(&item, "destination")?;
        let page_field = present_field(&item, "page")?;
        if destination_field.is_some() && page_field.is_some() {
            return Err(JsError::new(&format!(
                "{path}: give `destination` or `page`, not both"
            )));
        }
        let destination = if let Some(destination) = destination_field {
            if destination.is_null() {
                return Err(JsError::new(&format!("{path}: missing `destination`")));
            }
            destination_arg(&destination, &format!("{path} > destination"))?
        } else if let Some(page) = page_field {
            if page.is_null() {
                return Err(JsError::new(&format!("{path}: missing `page`")));
            }
            OutlineDestination {
                page: page_number(&page, &format!("{path} > page"))? - 1,
                view: DestinationView::Fit,
            }
        } else {
            return Err(JsError::new(&format!(
                "{path}: missing `destination` or `page`"
            )));
        };
        entries.push(NamedDestinationEntry { name, destination });
    }
    Ok(entries)
}

fn rect_arg(value: &JsValue, path: &str) -> Result<[f64; 4], JsError> {
    let array: js_sys::Array = value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new(&format!("{path}: `rect` must be an array of four numbers")))?;
    if array.length() != 4 {
        return Err(JsError::new(&format!(
            "{path}: `rect` must be an array of four numbers"
        )));
    }
    let mut rect = [0.0; 4];
    for (index, slot) in rect.iter_mut().enumerate() {
        *slot = array
            .get(index as u32)
            .as_f64()
            .filter(|value| value.is_finite())
            .ok_or_else(|| {
                JsError::new(&format!("{path}: `rect` must be an array of four numbers"))
            })?;
    }
    Ok(rect)
}

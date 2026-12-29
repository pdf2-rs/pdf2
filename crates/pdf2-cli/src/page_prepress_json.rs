//! JSON rendering for page `/BoxColorInfo` and `/SeparationInfo` in `pages`.

use pdf2::{BoxColorInfo, BoxStyle, Dictionary, Object, SeparationInfo};

use crate::json;

fn numbers(values: &[f64]) -> String {
    let items = values
        .iter()
        .map(|value| {
            if value.is_finite() {
                format!("{value}")
            } else {
                "null".to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join(",");
    format!("[{items}]")
}

fn box_style(style: &BoxStyle) -> String {
    format!(
        "{{\"color\":{},\"width\":{},\"style\":{},\"dash\":{}}}",
        numbers(&style.color),
        if style.width.is_finite() {
            style.width.to_string()
        } else {
            "null".to_owned()
        },
        json::string(&style.style),
        numbers(&style.dash)
    )
}

fn box_option(style: Option<&BoxStyle>) -> String {
    style.map_or_else(|| "null".to_owned(), box_style)
}

/// Render a page `/BoxColorInfo` dictionary as JSON, or `null`.
pub(crate) fn box_color_info(info: Option<&BoxColorInfo>) -> String {
    let Some(info) = info else {
        return "null".to_owned();
    };
    format!(
        "{{\"mediaBox\":{},\"cropBox\":{},\"bleedBox\":{},\"trimBox\":{},\"artBox\":{}}}",
        box_option(info.media_box.as_ref()),
        box_option(info.crop_box.as_ref()),
        box_option(info.bleed_box.as_ref()),
        box_option(info.trim_box.as_ref()),
        box_option(info.art_box.as_ref()),
    )
}

fn dict_json(dict: &Dictionary, depth: usize) -> String {
    if depth > 64 {
        return "null".to_owned();
    }
    let entries = dict
        .entries()
        .iter()
        .map(|(key, value)| {
            format!(
                "{}:{}",
                json::string(&String::from_utf8_lossy(key)),
                object_json(value, depth + 1)
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    format!("{{{entries}}}")
}

fn object_json(object: &Object, depth: usize) -> String {
    if depth > 64 {
        return "null".to_owned();
    }
    match object {
        Object::Null => "null".to_owned(),
        Object::Boolean(flag) => flag.to_string(),
        Object::Integer(value) => value.to_string(),
        Object::Real(value) if value.is_finite() => format!("{value}"),
        Object::Real(_) => "null".to_owned(),
        Object::String(text) => json::string(&text.text_value()),
        Object::Name(name) => json::string(&String::from_utf8_lossy(name)),
        Object::Array(items) => {
            let values = items
                .iter()
                .map(|item| object_json(item, depth + 1))
                .collect::<Vec<_>>()
                .join(",");
            format!("[{values}]")
        }
        Object::Dictionary(dict) => dict_json(dict, depth + 1),
        Object::Stream(_) | Object::Reference(_) => "null".to_owned(),
    }
}

/// Render a page `/SeparationInfo` dictionary as JSON, or `null`.
pub(crate) fn separation_info(info: Option<&SeparationInfo>) -> String {
    let Some(info) = info else {
        return "null".to_owned();
    };
    let pages = info
        .pages
        .iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let color_space = match &info.color_space {
        Some(items) => {
            let values = items
                .iter()
                .map(|item| object_json(item, 1))
                .collect::<Vec<_>>()
                .join(",");
            format!("[{values}]")
        }
        None => "null".to_owned(),
    };
    format!(
        "{{\"pages\":[{pages}],\"deviceColorant\":{},\"colorSpace\":{color_space}}}",
        json::string(&info.device_colorant)
    )
}

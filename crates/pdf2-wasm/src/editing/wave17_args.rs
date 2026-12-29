//! JavaScript argument parsers for the wave 17 wasm bindings.

use pdf2::{
    ArticleBeadEntry, ArticleThreadEntry, DocumentPartEntry, ObjectId, OptionalContentBaseState,
    OptionalContentConfiguration, OptionalContentCreatorInfo, OptionalContentGroupSpec,
    OptionalContentUsage, OptionalContentUsageState, Rect,
};
use wasm_bindgen::prelude::*;

const MAX_ENTRIES: usize = 4096;

fn get(value: &JsValue, key: &str) -> Result<JsValue, JsError> {
    js_sys::Reflect::get(value, &JsValue::from_str(key))
        .map_err(|_| JsError::new(&format!("reading `{key}`")))
}

fn absent(value: &JsValue) -> bool {
    value.is_undefined() || value.is_null()
}

fn optional_string(value: &JsValue, key: &str) -> Result<Option<String>, JsError> {
    let field = get(value, key)?;
    if absent(&field) {
        return Ok(None);
    }
    field
        .as_string()
        .map(Some)
        .ok_or_else(|| JsError::new(&format!("`{key}` must be a string or null")))
}

fn required_string(value: &JsValue, key: &str) -> Result<String, JsError> {
    let field = get(value, key)?;
    field
        .as_string()
        .ok_or_else(|| JsError::new(&format!("`{key}` must be a string")))
}

fn optional_bool(value: &JsValue, key: &str, default: bool) -> Result<bool, JsError> {
    let field = get(value, key)?;
    if absent(&field) {
        return Ok(default);
    }
    field
        .as_bool()
        .ok_or_else(|| JsError::new(&format!("`{key}` must be true or false")))
}

fn array(value: &JsValue, what: &str) -> Result<js_sys::Array, JsError> {
    if !js_sys::Array::is_array(value) {
        return Err(JsError::new(&format!("`{what}` must be an array")));
    }
    let items: js_sys::Array = value.clone().into();
    if items.length() as usize > MAX_ENTRIES {
        return Err(JsError::new(&format!(
            "`{what}` has more than {MAX_ENTRIES} entries"
        )));
    }
    Ok(items)
}

fn number(value: &JsValue, what: &str) -> Result<f64, JsError> {
    value
        .as_f64()
        .filter(|value| value.is_finite())
        .ok_or_else(|| JsError::new(&format!("{what} must be a finite number")))
}

fn rect(value: &JsValue, path: &str) -> Result<Rect, JsError> {
    let items = array(value, path)?;
    if items.length() != 4 {
        return Err(JsError::new(&format!(
            "{path} must be an array of four numbers"
        )));
    }
    let mut values = [0.0_f64; 4];
    for (index, slot) in values.iter_mut().enumerate() {
        *slot = number(&items.get(index as u32), path)?;
    }
    Ok(Rect::new(values[0], values[1], values[2], values[3]))
}

pub(crate) fn object_id(value: &JsValue, path: &str) -> Result<ObjectId, JsError> {
    if let Some(number) = value.as_f64() {
        if number.fract() != 0.0 || number < 0.0 || number > u32::MAX as f64 {
            return Err(JsError::new(&format!(
                "{path} must be an object id `number generation`"
            )));
        }
        return Ok(ObjectId::new(number as u32, 0));
    }
    let text = value
        .as_string()
        .ok_or_else(|| JsError::new(&format!("{path} must be an object id string")))?;
    let mut parts = text.split_whitespace();
    let number = parts
        .next()
        .and_then(|part| part.parse::<u32>().ok())
        .ok_or_else(|| JsError::new(&format!("{path} must be an object id `number generation`")))?;
    let generation = match parts.next() {
        Some(part) => part.parse::<u16>().map_err(|_| {
            JsError::new(&format!("{path} must be an object id `number generation`"))
        })?,
        None => 0,
    };
    if parts.next().is_some() {
        return Err(JsError::new(&format!(
            "{path} must be an object id `number generation`"
        )));
    }
    Ok(ObjectId::new(number, generation))
}

fn id_array(value: &JsValue, key: &str) -> Result<Vec<ObjectId>, JsError> {
    let field = get(value, key)?;
    if absent(&field) {
        return Ok(Vec::new());
    }
    let items = array(&field, key)?;
    let mut ids = Vec::with_capacity(items.length() as usize);
    for index in 0..items.length() {
        ids.push(object_id(&items.get(index), &format!("{key}[{index}]"))?);
    }
    Ok(ids)
}

fn part_node(value: &JsValue, depth: usize) -> Result<DocumentPartEntry, JsError> {
    if depth > 64 {
        return Err(JsError::new("document parts are nested too deeply"));
    }
    if !value.is_object() {
        return Err(JsError::new(
            "each document part must be an object with optional `children`",
        ));
    }
    let children_value = get(value, "children")?;
    let mut children = Vec::new();
    if !absent(&children_value) {
        let items = array(&children_value, "children")?;
        for index in 0..items.length() {
            children.push(part_node(&items.get(index), depth + 1)?);
        }
    }
    Ok(DocumentPartEntry { children })
}

pub(crate) fn parts(value: &JsValue) -> Result<Vec<DocumentPartEntry>, JsError> {
    let items = array(value, "documentParts")?;
    let mut parts = Vec::with_capacity(items.length() as usize);
    for index in 0..items.length() {
        parts.push(part_node(&items.get(index), 1)?);
    }
    Ok(parts)
}

pub(crate) fn threads(value: &JsValue) -> Result<Vec<ArticleThreadEntry>, JsError> {
    let items = array(value, "threads")?;
    let mut threads = Vec::with_capacity(items.length() as usize);
    for index in 0..items.length() {
        let item = items.get(index);
        if !item.is_object() {
            return Err(JsError::new("each thread must be an object"));
        }
        let beads_value = get(&item, "beads")?;
        let beads_items = array(&beads_value, "beads")?;
        let mut beads = Vec::with_capacity(beads_items.length() as usize);
        for bead_index in 0..beads_items.length() {
            let bead = beads_items.get(bead_index);
            if !bead.is_object() {
                return Err(JsError::new("each bead must be an object"));
            }
            let page = get(&bead, "page")?;
            let page = number(&page, "bead page")?;
            if page.fract() != 0.0 || page < 0.0 || page > usize::MAX as f64 {
                return Err(JsError::new("bead `page` must be a zero-based page index"));
            }
            let rect = rect(&get(&bead, "rect")?, "bead rect")?;
            beads.push(ArticleBeadEntry {
                page: page as usize,
                rect,
            });
        }
        threads.push(ArticleThreadEntry {
            title: optional_string(&item, "title")?,
            author: optional_string(&item, "author")?,
            subject: optional_string(&item, "subject")?,
            keywords: optional_string(&item, "keywords")?,
            beads,
        });
    }
    Ok(threads)
}

pub(crate) fn group_spec(value: &JsValue) -> Result<OptionalContentGroupSpec, JsError> {
    if !value.is_object() {
        return Err(JsError::new(
            "an optional content group spec must be an object",
        ));
    }
    let name = required_string(value, "name")?;
    let intent_value = get(value, "intent")?;
    let mut intent = Vec::new();
    if !absent(&intent_value) {
        let items = array(&intent_value, "intent")?;
        for index in 0..items.length() {
            let item = items.get(index);
            let text = item
                .as_string()
                .ok_or_else(|| JsError::new("`intent` must be an array of strings"))?;
            intent.push(text);
        }
    }
    Ok(OptionalContentGroupSpec {
        name,
        intent,
        visible_by_default: optional_bool(value, "visible", true)?,
    })
}

fn base_state(value: &JsValue, key: &str) -> Result<OptionalContentBaseState, JsError> {
    match optional_string(value, key)?.as_deref() {
        None | Some("ON") => Ok(OptionalContentBaseState::On),
        Some("OFF") => Ok(OptionalContentBaseState::Off),
        Some("Unchanged") => Ok(OptionalContentBaseState::Unchanged),
        Some(other) => Err(JsError::new(&format!("unknown `{key}` value `{other}`"))),
    }
}

pub(crate) fn configurations(
    value: &JsValue,
) -> Result<Vec<OptionalContentConfiguration>, JsError> {
    let items = array(value, "configurations")?;
    let mut out = Vec::with_capacity(items.length() as usize);
    for index in 0..items.length() {
        let item = items.get(index);
        if !item.is_object() {
            return Err(JsError::new(
                "each optional content configuration must be an object",
            ));
        }
        out.push(OptionalContentConfiguration {
            name: required_string(&item, "name")?,
            base_state: base_state(&item, "baseState")?,
            on: id_array(&item, "on")?,
            off: id_array(&item, "off")?,
        });
    }
    Ok(out)
}

pub(crate) fn selected(value: &JsValue) -> Result<Option<String>, JsError> {
    if absent(value) {
        return Ok(None);
    }
    value
        .as_string()
        .map(Some)
        .ok_or_else(|| JsError::new("`selected` must be a string or null"))
}

fn usage_state(value: &JsValue, key: &str) -> Result<OptionalContentUsageState, JsError> {
    match optional_string(value, key)?.as_deref() {
        None | Some("ON") => Ok(OptionalContentUsageState::On),
        Some("OFF") => Ok(OptionalContentUsageState::Off),
        Some(other) => Err(JsError::new(&format!(
            "`{key}` must be ON or OFF, got `{other}`"
        ))),
    }
}

fn creator_info(value: &JsValue) -> Result<OptionalContentCreatorInfo, JsError> {
    if !value.is_object() || js_sys::Array::is_array(value) {
        return Err(JsError::new("`creatorInfo` must be an object or null"));
    }
    let creator = get(value, "creator")?;
    let creator = creator
        .as_string()
        .ok_or_else(|| JsError::new("`creatorInfo.creator` must be a string"))?;
    Ok(OptionalContentCreatorInfo {
        creator,
        producer: optional_string(value, "producer")?,
        creation_date: optional_string(value, "creationDate")?,
    })
}

pub(crate) fn usage(value: &JsValue) -> Result<Option<OptionalContentUsage>, JsError> {
    if absent(value) {
        return Ok(None);
    }
    if !value.is_object() || js_sys::Array::is_array(value) {
        return Err(JsError::new("`usage` must be an object or null"));
    }
    let creator_info_value = get(value, "creatorInfo")?;
    let creator_info = if absent(&creator_info_value) {
        None
    } else {
        Some(creator_info(&creator_info_value)?)
    };
    Ok(Some(OptionalContentUsage {
        view_state: usage_state(value, "viewState")?,
        print_state: usage_state(value, "printState")?,
        export_state: usage_state(value, "exportState")?,
        creator_info,
        language: optional_string(value, "language")?,
        page_element: optional_string(value, "pageElement")?,
    }))
}

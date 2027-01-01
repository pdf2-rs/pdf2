//! The outline (bookmark) tree as JavaScript objects, built from the combined
//! core projection in one walk.

use wasm_bindgen::prelude::*;

use pdf2::OutlineProjectionItem;

use crate::{action_value, set_optional};

fn outline_value(item: &OutlineProjectionItem) -> JsValue {
    let object = js_sys::Object::new();
    set_optional(&object, "title", Some(&item.title));
    let _ = js_sys::Reflect::set(
        &object,
        &JsValue::from_str("open"),
        &JsValue::from_bool(item.open),
    );
    let _ = js_sys::Reflect::set(
        &object,
        &JsValue::from_str("bold"),
        &JsValue::from_bool(item.bold),
    );
    let _ = js_sys::Reflect::set(
        &object,
        &JsValue::from_str("italic"),
        &JsValue::from_bool(item.italic),
    );
    if let Some(colour) = item.colour {
        let array = js_sys::Array::new();
        for component in colour {
            array.push(&JsValue::from_f64(component));
        }
        let _ = js_sys::Reflect::set(&object, &JsValue::from_str("colour"), &array);
    }
    let page = item
        .destination
        .as_ref()
        .and_then(|detail| detail.destination.page)
        .map_or(JsValue::NULL, |page| JsValue::from_f64((page + 1) as f64));
    let _ = js_sys::Reflect::set(&object, &JsValue::from_str("page"), &page);
    let action = item
        .action
        .as_ref()
        .map_or(JsValue::NULL, action_value::action_step_object);
    let _ = js_sys::Reflect::set(&object, &JsValue::from_str("action"), &action);
    action_value::set_view_field(
        &object,
        item.destination.as_ref().map(|detail| &detail.view),
    );
    let children = js_sys::Array::new();
    for child in &item.children {
        children.push(&outline_value(child));
    }
    let _ = js_sys::Reflect::set(&object, &JsValue::from_str("children"), &children);
    object.into()
}

pub(crate) fn outline_tree(document: &pdf2::Document) -> pdf2::Result<JsValue> {
    let items = document.outline_projection()?;
    let array = js_sys::Array::new();
    for item in &items {
        array.push(&outline_value(item));
    }
    Ok(array.into())
}

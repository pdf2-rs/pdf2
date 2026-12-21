//! Action objects shared by `links(index)` and `openAction()`.
//!
//! Every action object carries `action` (the kind) and `target` (the primary
//! destination string/number, or `null` for `/Hide`). Structured details are
//! added beside them: `page` (1-based) and `kind` for destinations; `file`,
//! `newWindow` and `name` for `/GoToR`; `file` and `thread` for `/Thread`;
//! `fields` and `hidden` for `/Hide`; and `name` for `/Named`.

use wasm_bindgen::prelude::*;

use pdf2::{DestinationKind, LinkAction};

fn set(object: &js_sys::Object, key: &str, value: JsValue) {
    let _ = js_sys::Reflect::set(object, &JsValue::from_str(key), &value);
}

fn set_optional(object: &js_sys::Object, key: &str, value: Option<&str>) {
    set(object, key, value.map_or(JsValue::NULL, JsValue::from_str));
}

pub(crate) fn kind_name(kind: DestinationKind) -> &'static str {
    match kind {
        DestinationKind::Fit => "fit",
        DestinationKind::FitHorizontally => "fitHorizontally",
        DestinationKind::FitVertically => "fitVertically",
        DestinationKind::FitRectangle => "fitRectangle",
        DestinationKind::Xyz => "xyz",
        DestinationKind::Unknown => "unknown",
    }
}

fn set_page(object: &js_sys::Object, page: Option<usize>) {
    set(
        object,
        "page",
        page.map_or(JsValue::NULL, |page| JsValue::from_f64((page + 1) as f64)),
    );
}

/// Add the action kind, target and structured details to `object`.
pub(crate) fn set_action_fields(object: &js_sys::Object, action: &LinkAction) {
    match action {
        LinkAction::Uri(uri) => {
            set_optional(object, "action", Some("uri"));
            set_optional(object, "target", Some(uri));
        }
        LinkAction::GoTo(destination) => {
            set_optional(object, "action", Some("goto"));
            set_page(object, destination.page);
            set_optional(object, "kind", Some(kind_name(destination.kind)));
            set(
                object,
                "target",
                destination
                    .page
                    .map_or(JsValue::NULL, |page| JsValue::from_f64((page + 1) as f64)),
            );
        }
        LinkAction::GoToR {
            file,
            destination,
            new_window,
        } => {
            set_optional(object, "action", Some("gotor"));
            set_optional(object, "target", Some(file));
            set_optional(object, "file", Some(file));
            set_page(object, destination.page);
            set_optional(object, "kind", Some(kind_name(destination.kind)));
            set_optional(object, "name", destination.name.as_deref());
            set(object, "newWindow", JsValue::from_bool(*new_window));
        }
        LinkAction::Launch { file } => {
            set_optional(object, "action", Some("launch"));
            set_optional(object, "target", Some(file));
            set_optional(object, "file", Some(file));
        }
        LinkAction::Thread { file, thread } => {
            set_optional(object, "action", Some("thread"));
            set_optional(object, "target", file.as_deref());
            set_optional(object, "file", file.as_deref());
            set_optional(object, "thread", thread.as_deref());
        }
        LinkAction::Hide { fields, hidden } => {
            set_optional(object, "action", Some("hide"));
            set(object, "target", JsValue::NULL);
            let array = js_sys::Array::new();
            for field in fields {
                array.push(&JsValue::from_str(field));
            }
            set(object, "fields", array.into());
            set(object, "hidden", JsValue::from_bool(*hidden));
        }
        LinkAction::Named(name) => {
            set_optional(object, "action", Some("named"));
            set_optional(object, "target", Some(name));
            set_optional(object, "name", Some(name));
        }
        LinkAction::Other(name) => {
            set_optional(object, "action", Some("other"));
            set_optional(object, "target", Some(name));
        }
    }
}

pub(crate) fn action_object(action: &LinkAction) -> JsValue {
    let object = js_sys::Object::new();
    set_action_fields(&object, action);
    object.into()
}

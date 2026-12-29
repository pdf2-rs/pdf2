//! Action objects shared by `links(index)` and `openAction()`.
//!
//! Every action object carries `action` (the kind) and `target` (the primary
//! destination string/number, or `null` for `/Hide`). Structured details are
//! added beside them: `page` (1-based) and `kind` for destinations; `file`,
//! `newWindow` and `name` for `/GoToR`; `file` and `thread` for `/Thread`;
//! `fields` and `hidden` for `/Hide`; and `name` for `/Named`.

use wasm_bindgen::prelude::*;

use pdf2::{Action, ActionDetail, ActionStep, DestinationKind, OcgStateChange};

fn set(object: &js_sys::Object, key: &str, value: JsValue) {
    let _ = js_sys::Reflect::set(object, &JsValue::from_str(key), &value);
}

fn set_optional(object: &js_sys::Object, key: &str, value: Option<&str>) {
    set(object, key, value.map_or(JsValue::NULL, JsValue::from_str));
}

pub(crate) fn view_object(view: &pdf2::DestinationViewDetail) -> JsValue {
    let object = js_sys::Object::new();
    set_optional(&object, "form", Some(&view.form));
    let args = js_sys::Array::new();
    for arg in &view.args {
        args.push(&arg.map_or(JsValue::NULL, JsValue::from_f64));
    }
    set(&object, "args", args.into());
    object.into()
}

/// Add the `view` field for a destination's exact view parameters when known.
pub(crate) fn set_view_field(object: &js_sys::Object, view: Option<&pdf2::DestinationViewDetail>) {
    if let Some(view) = view {
        set(object, "view", view_object(view));
    }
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
pub(crate) fn set_action_fields(object: &js_sys::Object, action: &Action) {
    match action {
        Action::Uri(uri) => {
            set_optional(object, "action", Some("uri"));
            set_optional(object, "target", Some(uri));
        }
        Action::GoTo(destination) => {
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
        Action::GoToR {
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
        Action::Launch { file } => {
            set_optional(object, "action", Some("launch"));
            set_optional(object, "target", Some(file));
            set_optional(object, "file", Some(file));
        }
        Action::Thread { file, thread } => {
            set_optional(object, "action", Some("thread"));
            set_optional(object, "target", file.as_deref());
            set_optional(object, "file", file.as_deref());
            set_optional(object, "thread", thread.as_deref());
        }
        Action::Hide { fields, hidden } => {
            set_optional(object, "action", Some("hide"));
            set(object, "target", JsValue::NULL);
            let array = js_sys::Array::new();
            for field in fields {
                array.push(&JsValue::from_str(field));
            }
            set(object, "fields", array.into());
            set(object, "hidden", JsValue::from_bool(*hidden));
        }
        Action::Named(name) => {
            set_optional(object, "action", Some("named"));
            set_optional(object, "target", Some(name));
            set_optional(object, "name", Some(name));
        }
        Action::Other(name) => {
            set_optional(object, "action", Some("other"));
            set_optional(object, "target", Some(name));
        }
    }
}

pub(crate) fn action_object(action: &Action) -> JsValue {
    let object = js_sys::Object::new();
    set_action_fields(&object, action);
    object.into()
}

fn string_array(values: &[String]) -> js_sys::Array {
    let array = js_sys::Array::new();
    for value in values {
        array.push(&JsValue::from_str(value));
    }
    array
}

fn object_id_text(id: pdf2::ObjectId) -> String {
    format!("{} {}", id.number, id.generation)
}

/// Add the fields of a complete-model action to `object`.
pub(crate) fn set_action_detail_fields(object: &js_sys::Object, action: &ActionDetail) {
    match action {
        ActionDetail::Action(action) => set_action_fields(object, action),
        ActionDetail::SubmitForm {
            file,
            fields,
            flags,
        } => {
            set_optional(object, "action", Some("submitform"));
            set_optional(object, "target", Some(file));
            set_optional(object, "file", Some(file));
            set(object, "fields", string_array(fields).into());
            set(object, "flags", JsValue::from_f64(f64::from(*flags)));
        }
        ActionDetail::ResetForm { fields, flags } => {
            set_optional(object, "action", Some("resetform"));
            set(object, "target", JsValue::NULL);
            set(object, "fields", string_array(fields).into());
            set(object, "flags", JsValue::from_f64(f64::from(*flags)));
        }
        ActionDetail::ImportData { file } => {
            set_optional(object, "action", Some("importdata"));
            set_optional(object, "target", Some(file));
            set_optional(object, "file", Some(file));
        }
        ActionDetail::SetOcgState {
            changes,
            preserve_radio_buttons,
        } => {
            set_optional(object, "action", Some("setocgstate"));
            set(object, "target", JsValue::NULL);
            let array = js_sys::Array::new();
            for change in changes {
                let entry = js_sys::Object::new();
                let (state, id) = match change {
                    OcgStateChange::On(id) => ("on", *id),
                    OcgStateChange::Off(id) => ("off", *id),
                    OcgStateChange::Toggle(id) => ("toggle", *id),
                };
                set_optional(&entry, "state", Some(state));
                set_optional(&entry, "group", Some(&object_id_text(id)));
                array.push(&entry.into());
            }
            set(object, "changes", array.into());
            set(
                object,
                "preserveRadioButtons",
                JsValue::from_bool(*preserve_radio_buttons),
            );
        }
    }
}

/// Add the fields of an action step and its non-empty `/Next` chain to
/// `object`.
pub(crate) fn set_action_step_fields(object: &js_sys::Object, step: &ActionStep) {
    set_action_detail_fields(object, &step.action);
    if step.next.is_empty() {
        return;
    }
    let next = js_sys::Array::new();
    for child in &step.next {
        next.push(&action_step_object(child));
    }
    set(object, "next", next.into());
}

/// Build a JavaScript action object for a step in a `/Next` chain.
pub(crate) fn action_step_object(step: &ActionStep) -> JsValue {
    let object = js_sys::Object::new();
    set_action_step_fields(&object, step);
    object.into()
}

/// Build a JavaScript action object for a complete-model action without `/Next`.
pub(crate) fn action_detail_object(action: &ActionDetail) -> JsValue {
    let object = js_sys::Object::new();
    set_action_detail_fields(&object, action);
    object.into()
}

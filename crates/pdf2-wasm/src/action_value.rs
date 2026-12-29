//! Action objects shared by `links(index)` and `openAction()`.
//!
//! Every action object carries `action` (the kind) and `target` (the primary
//! destination string/number, or `null` for `/Hide`). Structured details are
//! added beside them: `page` (1-based) and `kind` for destinations; `file`,
//! `newWindow` and `name` for `/GoToR`; `file` and `thread` for `/Thread`;
//! `fields` and `hidden` for `/Hide`; and `name` for `/Named`.

use wasm_bindgen::prelude::*;

use pdf2::{
    Action, ActionDetail, DestinationKind, GoToERelationship, GoToETarget, GoToETargetAnnotation,
    GoToETargetPage, OcgStateChange,
};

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

fn goto_e_target_value(target: &GoToETarget) -> JsValue {
    let object = js_sys::Object::new();
    let relationship = match target.relationship {
        GoToERelationship::Parent => "parent",
        GoToERelationship::Child => "child",
    };
    set_optional(&object, "relationship", Some(relationship));
    set_optional(&object, "name", target.name.as_deref());
    match &target.page {
        Some(GoToETargetPage::Page(page)) => {
            set(&object, "page", JsValue::from_f64((page + 1) as f64));
            set(&object, "pageName", JsValue::NULL);
        }
        Some(GoToETargetPage::Named(name)) => {
            set(&object, "page", JsValue::NULL);
            set(&object, "pageName", JsValue::from_str(name));
        }
        None => {
            set(&object, "page", JsValue::NULL);
            set(&object, "pageName", JsValue::NULL);
        }
    }
    match &target.annotation {
        Some(GoToETargetAnnotation::Index(index)) => {
            set(&object, "annotation", JsValue::from_f64((index + 1) as f64));
            set(&object, "annotationName", JsValue::NULL);
        }
        Some(GoToETargetAnnotation::Name(name)) => {
            set(&object, "annotation", JsValue::NULL);
            set(&object, "annotationName", JsValue::from_str(name));
        }
        None => {
            set(&object, "annotation", JsValue::NULL);
            set(&object, "annotationName", JsValue::NULL);
        }
    }
    let nested = target
        .target
        .as_ref()
        .map_or(JsValue::NULL, |target| goto_e_target_value(target));
    set(&object, "target", nested);
    object.into()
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
        ActionDetail::GoToE {
            file,
            destination,
            new_window,
            target,
        } => {
            set_optional(object, "action", Some("gotoe"));
            set_optional(object, "target", Some(file));
            set_optional(object, "file", Some(file));
            set_page(object, destination.page);
            set_optional(object, "kind", Some(kind_name(destination.kind)));
            set_optional(object, "name", destination.name.as_deref());
            set(object, "newWindow", JsValue::from_bool(*new_window));
            set(
                object,
                "targetChain",
                target.as_ref().map_or(JsValue::NULL, goto_e_target_value),
            );
        }
        ActionDetail::GoToDp { part } => {
            set_optional(object, "action", Some("gotodp"));
            let id = object_id_text(*part);
            set_optional(object, "target", Some(&id));
            set_optional(object, "part", Some(&id));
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

/// Build a JavaScript action object for the complete-model action.
pub(crate) fn action_detail_object(action: &ActionDetail) -> JsValue {
    let object = js_sys::Object::new();
    set_action_detail_fields(&object, action);
    object.into()
}

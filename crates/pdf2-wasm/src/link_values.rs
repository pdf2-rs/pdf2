//! JavaScript link objects for `links(index)`: action steps and views.

use pdf2::{Action, ActionDetail, LinkDetailView};
use wasm_bindgen::prelude::*;

use crate::action_value;

/// Build the array `links(index)` returns from one page's link details.
pub(crate) fn links_value(links: Vec<LinkDetailView>) -> JsValue {
    let array = js_sys::Array::new();
    for detail in links {
        let LinkDetailView {
            link,
            local,
            remote,
        } = detail;
        let object = js_sys::Object::new();
        let rect = js_sys::Array::new();
        for value in [link.rect.x0, link.rect.y0, link.rect.x1, link.rect.y1] {
            rect.push(&JsValue::from_f64(value));
        }
        let _ = js_sys::Reflect::set(&object, &JsValue::from_str("rect"), &rect);
        let view = match &link.action.action {
            ActionDetail::Action(Action::GoTo(_)) => local.map(|detail| detail.view),
            ActionDetail::Action(Action::GoToR { .. }) => remote.and_then(|detail| detail.view),
            _ => None,
        };
        action_value::set_action_step_fields(&object, &link.action);
        action_value::set_view_field(&object, view.as_ref());
        crate::set_optional(&object, "contents", link.contents.as_deref());
        array.push(&object);
    }
    array.into()
}

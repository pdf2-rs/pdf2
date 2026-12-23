//! Optional-content `/Usage` view state (`8.11.4.4`).
//!
//! A usage application dictionary may state `/View << /ViewState /OFF >>`,
//! hiding the group or membership dictionary in viewing applications even
//! when the default configuration lists it in `/ON`. Only a direct OCG or
//! OCMD dictionary needs this check in the walker: declared groups carry the
//! resolved visibility in `OptionalContent::groups`.

use pdf2::{Dictionary, Document, Object};

/// Whether `dict` carries `/Usage /View /ViewState /OFF`.
pub(crate) fn hides_view(document: &Document, dict: &Dictionary) -> bool {
    let Some(usage) = dict
        .get(b"Usage")
        .and_then(|value| resolve(document, value))
    else {
        return false;
    };
    let Object::Dictionary(usage) = usage else {
        return false;
    };
    let Some(view) = usage
        .get(b"View")
        .and_then(|value| resolve(document, value))
    else {
        return false;
    };
    let Object::Dictionary(view) = view else {
        return false;
    };
    matches!(
        view.get(b"ViewState").and_then(|value| resolve(document, value)),
        Some(Object::Name(name)) if name.as_slice() == b"OFF"
    )
}

/// Follow indirect references to a dictionary with a bounded depth.
fn resolve(document: &Document, object: &Object) -> Option<Object> {
    let mut current = object.clone();
    for _ in 0..32 {
        match current {
            Object::Reference(id) => current = document.get_object(id).ok()?,
            other => return Some(other),
        }
    }
    None
}

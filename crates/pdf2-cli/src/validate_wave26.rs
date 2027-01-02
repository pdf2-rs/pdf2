//! Wave-26 PDF 2.0 annotation flag clause: reserved `/F` bits (ISO 32000-2
//! §12.5.3, Table 167), declared through one root module so `main.rs` stays
//! under the 500-line source gate.
//!
//! These are base ISO 32000-2 rules shared by every PDF/A profile part
//! (PDF/A-1b/2b/3b/4) and the standalone `pdf2` profile, so they apply
//! wherever a profile is checked. Every walk is bounded in annotations and
//! guards against reference cycles with visited-object sets; values resolve
//! through the document's object cache.

use pdf2::{Dictionary, Document, Object};

use crate::validate::Finding;

#[path = "validate_annotation_flags.rs"]
pub(crate) mod validate_annotation_flags;

/// Most annotations one validation walks on a page.
pub(crate) const MAX_ANNOTATIONS: usize = 4096;

pub(crate) fn resolve(document: &Document, object: &Object) -> Option<Object> {
    match object {
        Object::Reference(id) => document.get_object(*id).ok(),
        other => Some(other.clone()),
    }
}

pub(crate) fn resolve_dict(document: &Document, object: &Object) -> Option<Dictionary> {
    match resolve(document, object)? {
        Object::Dictionary(dict) => Some(dict),
        _ => None,
    }
}

/// Run the wave-26 PDF 2.0 annotation flag clause for every PDF/A profile.
pub(crate) fn wave26_rules(document: &Document) -> Vec<Finding> {
    validate_annotation_flags::annotation_flags_rules(document)
}

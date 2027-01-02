//! Wave-26 PDF 2.0 base clauses: annotation flag bits (ISO 32000-2 §12.5.3,
//! Table 167) and interactive-form field `/Ff` bits (§12.7.3, Tables 227, 229,
//! 231 and 233), declared through one root module so `main.rs` stays under the
//! 500-line source gate.
//!
//! These are base ISO 32000-2 rules shared by every PDF/A profile part
//! (PDF/A-1b/2b/3b/4) and the standalone `pdf2` profile, so they apply
//! wherever a profile is checked. Every walk is bounded in annotations,
//! fields, depth and total work, and guards against reference cycles with
//! visited-object sets; values resolve through the document's object cache.

use pdf2::{Dictionary, Document, Object};

use crate::validate::Finding;

#[path = "validate_annotation_flags.rs"]
pub(crate) mod validate_annotation_flags;

#[path = "validate_form_flags.rs"]
pub(crate) mod validate_form_flags;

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

/// Run the wave-26 PDF 2.0 base clauses for every PDF/A profile.
pub(crate) fn wave26_rules(document: &Document) -> Vec<Finding> {
    let mut findings = validate_annotation_flags::annotation_flags_rules(document);
    findings.extend(validate_form_flags::form_field_flag_rules(document));
    findings
}

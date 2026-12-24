//! Wave-23 PDF 2.0 navigation structure clauses: document outlines, explicit
//! destination arrays, action dictionaries, page transitions and name trees,
//! declared through one root module so `main.rs` stays under the 500-line
//! source gate.
//!
//! These are base ISO 32000-2 rules shared by every PDF/A profile part
//! (PDF/A-1b/2b/3b/4), so they apply wherever a profile is checked. Every walk
//! is bounded in depth and total work and guards against reference cycles with
//! visited-object sets; values resolve through the document's object cache.

use pdf2::{Dictionary, Document, Object};

use crate::validate::Finding;

#[path = "validate_action_dict.rs"]
pub(crate) mod validate_action_dict;
#[path = "validate_destination.rs"]
pub(crate) mod validate_destination;
#[path = "validate_name_tree.rs"]
pub(crate) mod validate_name_tree;
#[path = "validate_outline.rs"]
pub(crate) mod validate_outline;
#[path = "validate_page_transition.rs"]
pub(crate) mod validate_page_transition;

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

pub(crate) fn resolve_name(document: &Document, object: &Object) -> Option<Vec<u8>> {
    match resolve(document, object)? {
        Object::Name(name) => Some(name),
        _ => None,
    }
}

/// Run the wave-23 PDF 2.0 clauses for every PDF/A profile.
pub(crate) fn wave23_rules(document: &Document) -> Vec<Finding> {
    let mut findings = validate_outline::outline_rules(document);
    findings.extend(validate_destination::destination_rules(document));
    findings.extend(validate_action_dict::action_dictionary_rules(document));
    findings.extend(validate_page_transition::page_transition_rules(document));
    findings.extend(validate_name_tree::name_tree_rules(document));
    findings
}

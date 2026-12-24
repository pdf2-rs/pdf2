//! PDF/A-4 permissions-dictionary clause (ISO 19005-4 §6.1.11-1).
//!
//! PDF/A-4 permits only the `/DocMDP` key in a permissions dictionary; the
//! `/UR3` entry allowed by PDF/A-2 and PDF/A-3 is forbidden.

use pdf2::{Document, Object};

use crate::validate::Finding;

fn resolve(document: &Document, object: &Object) -> Option<Object> {
    match object {
        Object::Reference(id) => document.get_object(*id).ok(),
        other => Some(other.clone()),
    }
}

/// Run the PDF/A-4 permissions-dictionary clause.
pub(crate) fn pdfa4_perms_rules(document: &Document) -> Vec<Finding> {
    let Ok(catalog) = document.catalog_dict() else {
        return Vec::new();
    };
    let Some(perms) = catalog.get(b"Perms") else {
        return Vec::new();
    };
    let Some(perms) = resolve(document, perms).and_then(|object| object.as_dict().cloned()) else {
        return Vec::new();
    };
    if !perms.contains_key(b"UR3") {
        return Vec::new();
    }
    vec![Finding {
        check: "pdfa4-perms-docmdp",
        clause: "6.1.11",
        detail: "the catalog /Perms dictionary carries /UR3, which PDF/A-4 forbids (only /DocMDP is permitted)"
            .into(),
    }]
}

//! PDF/A-4 output-intent cardinality clause (ISO 19005-4 §6.2.3-4).
//!
//! The catalog `/OutputIntents` array shall contain at most one PDF/A output
//! intent (an output-intent dictionary whose `/S` is `/GTS_PDFA1`).

use pdf2::{Document, Object};

use crate::validate::Finding;

const MAX_OUTPUT_INTENTS: usize = 4096;

fn resolve(document: &Document, object: &Object) -> Option<Object> {
    match object {
        Object::Reference(id) => document.get_object(*id).ok(),
        other => Some(other.clone()),
    }
}

/// Run the PDF/A-4 output-intent cardinality clause.
pub(crate) fn pdfa4_output_intent_count_rules(document: &Document) -> Vec<Finding> {
    let Ok(catalog) = document.catalog_dict() else {
        return Vec::new();
    };
    let Some(Object::Array(intents)) = catalog.get(b"OutputIntents") else {
        return Vec::new();
    };
    let count = intents
        .iter()
        .take(MAX_OUTPUT_INTENTS)
        .filter(|intent| {
            resolve(document, intent)
                .and_then(|object| object.as_dict().cloned())
                .and_then(|intent| intent.get(b"S").cloned())
                .is_some_and(|subtype| {
                    matches!(resolve(document, &subtype), Some(Object::Name(name)) if name == b"GTS_PDFA1")
                })
        })
        .count();
    if count <= 1 {
        return Vec::new();
    }
    vec![Finding {
        check: "pdfa4-output-intent-count",
        clause: "6.2.3",
        detail: format!(
            "the catalog /OutputIntents array contains {count} PDF/A output intents; PDF/A-4 allows at most one"
        ),
    }]
}

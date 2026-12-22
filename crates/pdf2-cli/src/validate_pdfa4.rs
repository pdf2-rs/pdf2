//! PDF/A-4 catalog and output-intent clauses: permissions dictionaries and
//! the `/DestOutputProfileRef` prohibition.
//!
//! Both checks inspect only dictionaries reached directly from the document
//! catalog or its `/OutputIntents` array, bounded by the document's object
//! graph and the existing output-intent cap.

use pdf2::{Document, Object};

use crate::validate::Finding;

/// Most `/OutputIntents` entries one validation walks.
const MAX_OUTPUT_INTENTS: usize = 4096;

fn resolve(document: &Document, object: &Object) -> Option<Object> {
    match object {
        Object::Reference(id) => document.get_object(*id).ok(),
        other => Some(other.clone()),
    }
}

fn resolve_dict(document: &Document, object: &Object) -> Option<pdf2::Dictionary> {
    match resolve(document, object)? {
        Object::Dictionary(dict) => Some(dict),
        _ => None,
    }
}

/// Run the PDF/A-4 catalog and output-intent rules.
pub(crate) fn pdfa4_catalog_rules(document: &Document) -> Vec<Finding> {
    let mut findings = permissions_dictionary(document);
    findings.extend(output_intent_refs(document));
    findings
}

/// §6.1.11-1 (ISO 19005-4): a permissions dictionary may carry only `/UR3`
/// and `/DocMDP`; any other key is a finding.
fn permissions_dictionary(document: &Document) -> Vec<Finding> {
    let Ok(catalog) = document.catalog_dict() else {
        return Vec::new();
    };
    let Some(perms) = catalog.get(b"Perms") else {
        return Vec::new();
    };
    let Some(perms) = resolve_dict(document, perms) else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    for (key, _) in perms.iter() {
        if !matches!(key, b"UR3" | b"DocMDP") {
            let name = String::from_utf8_lossy(key);
            findings.push(Finding {
                check: "pdfa4-perms",
                clause: "6.1.11",
                detail: format!(
                    "the catalog /Perms dictionary carries `/{name}`, which PDF/A-4 forbids (only /UR3 and /DocMDP are permitted)"
                ),
            });
        }
    }
    findings
}

/// §6.2.3-3 (ISO 19005-4): no output intent dictionary may carry the
/// `/DestOutputProfileRef` key.
fn output_intent_refs(document: &Document) -> Vec<Finding> {
    let Ok(catalog) = document.catalog_dict() else {
        return Vec::new();
    };
    let Some(intents) = catalog.get(b"OutputIntents") else {
        return Vec::new();
    };
    let Some(Object::Array(intents)) = resolve(document, intents) else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    for (index, intent) in intents.iter().take(MAX_OUTPUT_INTENTS).enumerate() {
        let Some(intent) = resolve_dict(document, intent) else {
            continue;
        };
        if intent.contains_key(b"DestOutputProfileRef") {
            findings.push(Finding {
                check: "pdfa-output-intent",
                clause: "6.2.3",
                detail: format!(
                    "output intent {index} carries /DestOutputProfileRef, which PDF/A-4 forbids"
                ),
            });
        }
    }
    findings
}

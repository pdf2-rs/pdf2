//! PDF/A optional-content group dictionary names and intents.
//!
//! ISO 19005-2/3 §6.9 and ISO 19005-4 §6.10: every optional-content group
//! dictionary an `/OCProperties /OCGs` array names shall carry a non-empty
//! `/Name` text string, and its `/Intent`, when present, shall be `/View` or
//! `/Design` (a name or a non-empty array of those names). PDF/A-1 forbids
//! optional content outright, which `validate_structure` reports; this rule is
//! silent for PDF/A-1.

use pdf2::{Document, Object};

use crate::validate::Finding;

const MAX_OCGS: usize = 4096;

fn clause(part: &[u8]) -> &'static str {
    if part == b"4" { "6.10" } else { "6.9" }
}

fn label(part: &[u8]) -> &'static str {
    match part {
        b"2" => "PDF/A-2",
        b"3" => "PDF/A-3",
        _ => "PDF/A-4",
    }
}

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

fn intent_name_valid(name: &[u8]) -> bool {
    name == b"View" || name == b"Design"
}

/// Run the optional-content group name/intent clause for the PDF/A part.
pub(crate) fn ocg_name_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    if part == b"1" {
        return Vec::new();
    }
    let Ok(catalog) = document.catalog_dict() else {
        return Vec::new();
    };
    let Some(properties) = catalog
        .get(b"OCProperties")
        .and_then(|value| resolve_dict(document, value))
    else {
        return Vec::new();
    };
    let Some(Object::Array(ocgs)) = properties
        .get(b"OCGs")
        .and_then(|value| resolve(document, value))
    else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    let clause = clause(part);
    let label = label(part);
    for entry in ocgs.iter().take(MAX_OCGS) {
        let number = match entry {
            Object::Reference(id) => Some(id.number.to_string()),
            _ => None,
        };
        let Some(dict) = resolve_dict(document, entry) else {
            continue;
        };
        let id = number.unwrap_or_else(|| "?".to_owned());
        let name_ok = matches!(
            resolve(document, dict.get(b"Name").unwrap_or(&Object::Null)),
            Some(Object::String(string)) if !string.as_bytes().is_empty()
        );
        if !name_ok {
            findings.push(Finding {
                check: "pdfa-ocg-name",
                clause,
                detail: format!(
                    "optional content group {id} lacks a non-empty /Name text string; {label} requires every OCG to carry one"
                ),
            });
        }
        if let Some(intent) = dict.get(b"Intent") {
            let valid = match resolve(document, intent) {
                Some(Object::Name(name)) => intent_name_valid(&name),
                Some(Object::Array(items)) => {
                    !items.is_empty()
                        && items.iter().all(|item| {
                            matches!(resolve(document, item), Some(Object::Name(name)) if intent_name_valid(&name))
                        })
                }
                Some(Object::Null) | None => true,
                Some(_) => false,
            };
            if !valid {
                findings.push(Finding {
                    check: "pdfa-ocg-name",
                    clause,
                    detail: format!(
                        "optional content group {id} has an invalid /Intent; {label} permits only /View or /Design"
                    ),
                });
            }
        }
    }
    findings
}

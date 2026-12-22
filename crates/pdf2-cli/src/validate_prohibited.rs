//! PDF/A prohibited presentation and catalog features
//! (ISO 19005-2/3 §6.10-§6.11; ISO 19005-4 §6.11-§6.12).
//!
//! PDF/A-2/3 forbid the catalog `/Names /AlternatePresentations` entry, a
//! page `/PresSteps` entry and the catalog `/Requirements` key; PDF/A-4 uses
//! the renumbered §6.11 and §6.12 clauses for the same three prohibitions.

use pdf2::{Dictionary, Document, Object};

use crate::validate::Finding;

fn resolve(document: &Document, object: &Object) -> Option<Object> {
    match object {
        Object::Reference(id) => document.get_object(*id).ok(),
        other => Some(other.clone()),
    }
}

fn resolve_dict(document: &Document, object: &Object) -> Option<Dictionary> {
    match resolve(document, object)? {
        Object::Dictionary(dict) => Some(dict),
        _ => None,
    }
}

fn label(part: &[u8]) -> &'static str {
    match part {
        b"2" => "PDF/A-2",
        b"3" => "PDF/A-3",
        _ => "PDF/A-4",
    }
}

/// Run the prohibited-presentation clauses for the PDF/A part named by `part`.
pub(crate) fn prohibited_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    if part == b"1" {
        return Vec::new();
    }
    let (presentation_clause, requirements_clause) = if part == b"4" {
        ("6.11", "6.12")
    } else {
        ("6.10", "6.11")
    };
    let mut findings = Vec::new();
    let Ok(catalog) = document.catalog_dict() else {
        return findings;
    };
    if let Some(names) = catalog
        .get(b"Names")
        .and_then(|value| resolve_dict(document, value))
        && names.contains_key(b"AlternatePresentations")
    {
        findings.push(Finding {
            check: "pdfa-prohibited",
            clause: presentation_clause,
            detail: format!(
                "the catalog /Names dictionary carries /AlternatePresentations, which {} forbids",
                label(part)
            ),
        });
    }
    if catalog.contains_key(b"Requirements") {
        findings.push(Finding {
            check: "pdfa-prohibited",
            clause: requirements_clause,
            detail: format!(
                "the catalog carries /Requirements, which {} forbids",
                label(part)
            ),
        });
    }
    if let Ok(pages) = document.pages() {
        for (index, page) in pages.iter().enumerate() {
            let Some(id) = page.id else {
                continue;
            };
            let Ok(Object::Dictionary(dict)) = document.get_object(id) else {
                continue;
            };
            if dict.contains_key(b"PresSteps") {
                findings.push(Finding {
                    check: "pdfa-prohibited",
                    clause: presentation_clause,
                    detail: format!(
                        "page {index} carries /PresSteps, which {} forbids",
                        label(part)
                    ),
                });
            }
        }
    }
    findings
}

//! PDF/A annotation dictionary and interactive form field clauses.
//!
//! ISO 19005-1 §6.5.2 / §6.9 and ISO 19005-2/3/4 §6.3.1 / §6.4.1: every
//! annotation in a page's `/Annots` array shall carry a name `/Subtype` and a
//! `/Rect` array of four numbers, and every interactive form field shall
//! resolve an `/FT` field type of `/Btn`, `/Tx`, `/Ch` or `/Sig` (directly or
//! inherited through `/Parent`).
//!
//! Every walk is bounded: annotation arrays stop at [`MAX_ANNOTATIONS`],
//! field trees at [`MAX_PARENT_DEPTH`] and a work budget, with visited-object
//! sets so a cyclic `/Kids` or `/Parent` chain terminates.

use pdf2::{Dictionary, Document, Object};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_ANNOTATIONS: usize = 4096;
const MAX_PARENT_DEPTH: usize = 32;
const MAX_WORK: usize = 4096;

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

fn resolve_name(document: &Document, object: &Object) -> Option<Vec<u8>> {
    match resolve(document, object)? {
        Object::Name(name) => Some(name),
        _ => None,
    }
}

fn is_pdfa1(part: &[u8]) -> bool {
    part == b"1"
}

fn label(part: &[u8]) -> &'static str {
    match part {
        b"1" => "PDF/A-1",
        b"2" => "PDF/A-2",
        b"3" => "PDF/A-3",
        _ => "PDF/A-4",
    }
}

/// Run the annotation-dictionary and form-field clauses for `part`.
pub(crate) fn annotation_field_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let mut findings = annotation_dictionary_rules(document, part);
    findings.extend(form_field_rules(document, part));
    findings
}

fn annotation_dictionary_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
    let clause = if is_pdfa1(part) { "6.5.2" } else { "6.3.1" };
    let mut findings = Vec::new();
    let mut seen = BTreeSet::new();
    for (page_index, page) in pages.iter().enumerate() {
        let Some(id) = page.id else {
            continue;
        };
        let Ok(Object::Dictionary(dict)) = document.get_object(id) else {
            continue;
        };
        let Some(annots) = dict.get(b"Annots") else {
            continue;
        };
        let Some(Object::Array(items)) = resolve(document, annots) else {
            continue;
        };
        for (annot_index, item) in items.iter().take(MAX_ANNOTATIONS).enumerate() {
            if let Object::Reference(id) = item
                && !seen.insert(*id)
            {
                continue;
            }
            let Some(annot) = resolve_dict(document, item) else {
                continue;
            };
            let where_ = format!("page {page_index} annotation {annot_index}");
            let subtype = annot
                .get(b"Subtype")
                .and_then(|value| resolve_name(document, value));
            if subtype.as_deref().is_none_or(|name| name.is_empty()) {
                findings.push(Finding {
                    check: "pdfa-annotation-dict",
                    clause,
                    detail: format!(
                        "{where_}: annotation has no /Subtype name, which {} requires",
                        label(part)
                    ),
                });
            }
            let valid_rect = match annot
                .get(b"Rect")
                .and_then(|value| resolve(document, value))
            {
                Some(Object::Array(items)) => {
                    items.len() == 4
                        && items.iter().all(|item| {
                            resolve(document, item).is_some_and(|value| {
                                matches!(value, Object::Integer(_) | Object::Real(_))
                            })
                        })
                }
                _ => false,
            };
            if !valid_rect {
                findings.push(Finding {
                    check: "pdfa-annotation-dict",
                    clause,
                    detail: format!(
                        "{where_}: annotation has no /Rect array of four numbers, which {} requires",
                        label(part)
                    ),
                });
            }
        }
    }
    findings
}

fn form_field_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let Ok(catalog) = document.catalog_dict() else {
        return Vec::new();
    };
    let Some(acroform) = catalog
        .get(b"AcroForm")
        .and_then(|value| resolve_dict(document, value))
    else {
        return Vec::new();
    };
    let Some(fields) = acroform.get(b"Fields") else {
        return Vec::new();
    };
    let clause = if is_pdfa1(part) { "6.9" } else { "6.4.1" };
    let mut findings = Vec::new();
    let mut seen = BTreeSet::new();
    let mut work = MAX_WORK;
    walk_fields(
        document,
        part,
        clause,
        fields,
        0,
        &mut seen,
        &mut work,
        &mut findings,
    );
    findings
}

#[allow(clippy::too_many_arguments)]
fn walk_fields(
    document: &Document,
    part: &[u8],
    clause: &'static str,
    object: &Object,
    depth: usize,
    seen: &mut BTreeSet<pdf2::ObjectId>,
    work: &mut usize,
    findings: &mut Vec<Finding>,
) {
    if depth > MAX_PARENT_DEPTH || *work == 0 {
        return;
    }
    let items = match resolve(document, object) {
        Some(Object::Array(items)) => items,
        _ => return,
    };
    for item in items.iter() {
        if *work == 0 {
            return;
        }
        if let Object::Reference(id) = item
            && !seen.insert(*id)
        {
            continue;
        }
        let Some(field) = resolve_dict(document, item) else {
            continue;
        };
        *work -= 1;
        let name = field
            .get(b"T")
            .and_then(|value| resolve(document, value))
            .and_then(|value| match value {
                Object::String(text) => Some(String::from_utf8_lossy(text.as_bytes()).into_owned()),
                _ => None,
            });
        let where_ = name.as_deref().map_or_else(
            || "AcroForm field".to_owned(),
            |name| format!("AcroForm field `{name}`"),
        );
        match effective_field_type(document, &field) {
            Some(ft) if matches!(ft.as_slice(), b"Btn" | b"Tx" | b"Ch" | b"Sig") => {}
            Some(ft) => {
                let ft = String::from_utf8_lossy(&ft);
                findings.push(Finding {
                    check: "pdfa-form-field",
                    clause,
                    detail: format!(
                        "{where_}: form field /FT is /{ft}, not one of Btn, Tx, Ch or Sig; {} requires a valid field type",
                        label(part)
                    ),
                });
            }
            None => findings.push(Finding {
                check: "pdfa-form-field",
                clause,
                detail: format!(
                    "{where_}: form field has no /FT field type directly or inherited from its /Parent; {} requires one",
                    label(part)
                ),
            }),
        }
        if let Some(kids) = field.get(b"Kids") {
            walk_fields(
                document,
                part,
                clause,
                kids,
                depth + 1,
                seen,
                work,
                findings,
            );
        }
    }
}

fn effective_field_type(document: &Document, field: &Dictionary) -> Option<Vec<u8>> {
    if let Some(ft) = field
        .get(b"FT")
        .and_then(|value| resolve_name(document, value))
    {
        return Some(ft);
    }
    let mut visited = BTreeSet::new();
    let mut next = field.get(b"Parent").cloned();
    for _ in 0..MAX_PARENT_DEPTH {
        let object = next?;
        if let Object::Reference(id) = object
            && !visited.insert(id)
        {
            return None;
        }
        let parent = resolve_dict(document, &object)?;
        if let Some(ft) = parent
            .get(b"FT")
            .and_then(|value| resolve_name(document, value))
        {
            return Some(ft);
        }
        next = parent.get(b"Parent").cloned();
    }
    None
}

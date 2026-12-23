//! PDF/A-2/3 digital-signature clauses (ISO 19005-2/3 §6.4.3-1).
//!
//! A signature dictionary's `/ByteRange` must cover the entire file except the
//! signature value itself: the first range starts at byte zero and the last
//! range ends at the end of the file.

use pdf2::{Dictionary, Document, Object, ObjectId};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_FIELDS: usize = 4096;
const MAX_FIELD_DEPTH: usize = 16;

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

/// Run the signature `ByteRange` clause for PDF/A-2/3.
pub(crate) fn signature_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    if part != b"2" && part != b"3" {
        return Vec::new();
    }
    let Ok(catalog) = document.catalog_dict() else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    let mut checked: BTreeSet<ObjectId> = BTreeSet::new();
    if let Some(acro) = catalog
        .get(b"AcroForm")
        .and_then(|value| resolve_dict(document, value))
        && let Some(fields) = acro.get(b"Fields")
    {
        let mut budget = MAX_FIELDS;
        let mut seen = BTreeSet::new();
        walk_fields(
            document,
            fields,
            None,
            0,
            &mut budget,
            &mut seen,
            &mut checked,
            &mut findings,
        );
    }
    findings
}

#[allow(clippy::too_many_arguments)]
fn walk_fields(
    document: &Document,
    fields: &Object,
    inherited_ft: Option<Vec<u8>>,
    depth: usize,
    budget: &mut usize,
    seen: &mut BTreeSet<ObjectId>,
    checked: &mut BTreeSet<ObjectId>,
    findings: &mut Vec<Finding>,
) {
    if depth > MAX_FIELD_DEPTH || *budget == 0 {
        return;
    }
    let Object::Array(items) = (match resolve(document, fields) {
        Some(object) => object,
        None => return,
    }) else {
        return;
    };
    for item in items.iter() {
        if *budget == 0 {
            break;
        }
        *budget -= 1;
        if let Object::Reference(id) = item
            && !seen.insert(*id)
        {
            continue;
        }
        let Some(field) = resolve_dict(document, item) else {
            continue;
        };
        let field_type = field
            .get(b"FT")
            .and_then(|value| match resolve(document, value)? {
                Object::Name(name) => Some(name),
                _ => None,
            })
            .or_else(|| inherited_ft.clone());
        if field_type.as_deref() == Some(b"Sig")
            && let Some(value) = field.get(b"V")
        {
            match value {
                Object::Reference(id) => {
                    if checked.insert(*id)
                        && let Some(dict) = resolve_dict(document, value)
                    {
                        check_signature(document, &dict, findings);
                    }
                }
                _ => {
                    if let Some(dict) = resolve_dict(document, value) {
                        check_signature(document, &dict, findings);
                    }
                }
            }
        }
        if let Some(kids) = field.get(b"Kids") {
            walk_fields(
                document,
                kids,
                field_type,
                depth + 1,
                budget,
                seen,
                checked,
                findings,
            );
        }
    }
}

fn check_signature(document: &Document, dict: &Dictionary, findings: &mut Vec<Finding>) {
    let file_len = document.base_bytes().len() as i64;
    let Some(range) = dict.get(b"ByteRange") else {
        findings.push(Finding {
            check: "pdfa-signature",
            clause: "6.4.3",
            detail: "a signature dictionary has no /ByteRange; PDF/A requires it to cover the entire file".into(),
        });
        return;
    };
    let Some(Object::Array(items)) = resolve(document, range) else {
        findings.push(Finding {
            check: "pdfa-signature",
            clause: "6.4.3",
            detail: "a signature dictionary's /ByteRange is not an array".into(),
        });
        return;
    };
    let values: Option<Vec<i64>> = items
        .iter()
        .map(|item| resolve(document, item).and_then(|object| object.as_integer()))
        .collect();
    let Some(values) = values else {
        findings.push(Finding {
            check: "pdfa-signature",
            clause: "6.4.3",
            detail: "a signature dictionary's /ByteRange does not contain four integers".into(),
        });
        return;
    };
    if values.len() != 4 || values.iter().any(|value| *value < 0) {
        findings.push(Finding {
            check: "pdfa-signature",
            clause: "6.4.3",
            detail: format!(
                "a signature dictionary's /ByteRange {values:?} is not four non-negative integers"
            ),
        });
        return;
    }
    let (start1, len1, start2, len2) = (values[0], values[1], values[2], values[3]);
    let end1 = start1.saturating_add(len1);
    let end2 = start2.saturating_add(len2);
    if start1 != 0 || start2 < end1 || end2 != file_len {
        findings.push(Finding {
            check: "pdfa-signature",
            clause: "6.4.3",
            detail: format!(
                "a signature dictionary's /ByteRange {values:?} does not cover the entire file of {file_len} bytes (covered [0,{end1}) and [{start2},{end2}))"
            ),
        });
    }
}

//! PDF/A-2/3 signature `/SubFilter` clause (ISO 19005-2/3 §6.4.3).
//!
//! A signature dictionary's `/SubFilter` shall name one of the detached
//! signature encodings PDF/A accepts: `/adbe.pkcs7.detached` or
//! `/ETSI.CAdES.detached`. Signature fields are reached through the catalog
//! `/AcroForm /Fields` tree with a visited set and a work budget.

use pdf2::{Dictionary, Document, Object, ObjectId};
use std::collections::BTreeSet;

use super::{MAX_FIELD_DEPTH, MAX_FIELDS, label, resolve, resolve_dict, resolve_name};
use crate::validate::Finding;

fn subfilter_ok(name: &[u8]) -> bool {
    matches!(name, b"adbe.pkcs7.detached" | b"ETSI.CAdES.detached")
}

/// Run the signature `/SubFilter` clause for PDF/A-2/3.
pub(crate) fn signature_subfilter_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    if part != b"2" && part != b"3" {
        return Vec::new();
    }
    let Ok(catalog) = document.catalog_dict() else {
        return Vec::new();
    };
    let Some(fields) = catalog
        .get(b"AcroForm")
        .and_then(|value| resolve_dict(document, value))
        .and_then(|acro| acro.get(b"Fields").cloned())
    else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    let mut seen = BTreeSet::new();
    let mut budget = MAX_FIELDS;
    walk_fields(
        document,
        part,
        &fields,
        None,
        0,
        &mut budget,
        &mut seen,
        &mut findings,
    );
    findings
}

#[allow(clippy::too_many_arguments)]
fn walk_fields(
    document: &Document,
    part: &[u8],
    fields: &Object,
    inherited_ft: Option<Vec<u8>>,
    depth: usize,
    budget: &mut usize,
    seen: &mut BTreeSet<ObjectId>,
    findings: &mut Vec<Finding>,
) {
    if depth > MAX_FIELD_DEPTH || *budget == 0 {
        return;
    }
    let Some(Object::Array(items)) = resolve(document, fields) else {
        return;
    };
    for item in &items {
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
            .and_then(|value| resolve_name(document, value))
            .or_else(|| inherited_ft.clone());
        if field_type.as_deref() == Some(b"Sig")
            && let Some(value) = field.get(b"V")
            && let Some(signature) = resolve_dict(document, value)
        {
            check_signature(document, part, &signature, findings);
        }
        if let Some(kids) = field.get(b"Kids") {
            walk_fields(
                document,
                part,
                kids,
                field_type,
                depth + 1,
                budget,
                seen,
                findings,
            );
        }
    }
}

fn check_signature(
    document: &Document,
    part: &[u8],
    signature: &Dictionary,
    findings: &mut Vec<Finding>,
) {
    let subfilter = match signature.get(b"SubFilter") {
        Some(value) => resolve_name(document, value),
        None => None,
    };
    if subfilter.as_deref().is_some_and(subfilter_ok) {
        return;
    }
    let detail = match subfilter {
        Some(name) => format!(
            "a signature dictionary /SubFilter is /{}; {} requires /adbe.pkcs7.detached or /ETSI.CAdES.detached",
            String::from_utf8_lossy(&name),
            label(part)
        ),
        None => format!(
            "a signature dictionary has no /SubFilter name; {} requires /adbe.pkcs7.detached or /ETSI.CAdES.detached",
            label(part)
        ),
    };
    findings.push(Finding {
        check: "pdfa-signature-subfilter",
        clause: "6.4.3",
        detail,
    });
}

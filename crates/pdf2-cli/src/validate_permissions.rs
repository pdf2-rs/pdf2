//! PDF/A-2/3 permissions-dictionary clauses (ISO 19005-2/3 §6.1.12).
//!
//! A permissions dictionary may carry only `/UR3` and `/DocMDP`; when a
//! `/DocMDP` signature is present, its signature reference dictionaries may
//! not carry the obsolete `/DigestLocation`, `/DigestMethod` or `/DigestValue`
//! keys.

use pdf2::{Dictionary, Document, Object};

use crate::validate::Finding;

const MAX_REFERENCES: usize = 64;
const MAX_DOC_MDP_DEPTH: usize = 4;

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

/// Run the permissions-dictionary clauses for PDF/A-2/3 (PDF/A-4 keeps its
/// own `pdfa4-perms` check).
pub(crate) fn permission_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    if part != b"2" && part != b"3" {
        return Vec::new();
    }
    let Ok(catalog) = document.catalog_dict() else {
        return Vec::new();
    };
    let Some(perms) = catalog
        .get(b"Perms")
        .and_then(|value| resolve_dict(document, value))
    else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    for (key, _) in perms.iter() {
        if !matches!(key, b"UR3" | b"DocMDP") {
            let name = String::from_utf8_lossy(key);
            findings.push(Finding {
                check: "pdfa-perms",
                clause: "6.1.12",
                detail: format!(
                    "the catalog /Perms dictionary carries `/{name}`; PDF/A-2/3 permits only /UR3 and /DocMDP"
                ),
            });
        }
    }
    if let Some(doc_mdp) = perms.get(b"DocMDP") {
        doc_mdp_references(document, doc_mdp, 0, &mut findings);
    }
    findings
}

fn doc_mdp_references(
    document: &Document,
    value: &Object,
    depth: usize,
    findings: &mut Vec<Finding>,
) {
    if depth > MAX_DOC_MDP_DEPTH {
        return;
    }
    let Some(dict) = resolve_dict(document, value) else {
        return;
    };
    let Some(references) = dict.get(b"Reference") else {
        return;
    };
    let Some(Object::Array(entries)) = resolve(document, references) else {
        return;
    };
    for (index, entry) in entries.iter().take(MAX_REFERENCES).enumerate() {
        let Some(reference) = resolve_dict(document, entry) else {
            continue;
        };
        for key in [&b"DigestLocation"[..], b"DigestMethod", b"DigestValue"] {
            if reference.contains_key(key) {
                let name = String::from_utf8_lossy(key);
                findings.push(Finding {
                    check: "pdfa-perms",
                    clause: "6.1.12",
                    detail: format!(
                        "the /DocMDP signature reference dictionary {index} carries `/{name}`, which PDF/A-2/3 forbids when /DocMDP is present"
                    ),
                });
            }
        }
    }
}

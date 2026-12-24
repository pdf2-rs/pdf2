//! PDF/A annotation blend-mode clause (ISO 19005-2/3 §6.2.10, ISO 19005-4
//! §6.2.9).
//!
//! An annotation dictionary's `/BM` entry, when present, shall name only blend
//! modes defined in ISO 32000. Annotation arrays stop at a fixed cap and
//! indirect annotations are visited once.

use pdf2::{Document, Object, ObjectId};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_ANNOTATIONS: usize = 4096;

fn resolve(document: &Document, object: &Object) -> Option<Object> {
    match object {
        Object::Reference(id) => document.get_object(*id).ok(),
        other => Some(other.clone()),
    }
}

fn resolve_name(document: &Document, object: &Object) -> Option<Vec<u8>> {
    match resolve(document, object)? {
        Object::Name(name) => Some(name),
        _ => None,
    }
}

/// Run the annotation blend-mode clause for the PDF/A part named by `part`.
pub(crate) fn annotation_blend_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    if part == b"1" {
        return Vec::new();
    }
    let clause = if part == b"4" { "6.2.9" } else { "6.2.10" };
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    let mut seen = BTreeSet::<ObjectId>::new();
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
            let Some(annot) = resolve(document, item).and_then(|object| object.as_dict().cloned())
            else {
                continue;
            };
            let Some(blend) = annot.get(b"BM") else {
                continue;
            };
            let names = match resolve(document, blend) {
                Some(Object::Name(name)) => Some(vec![name]),
                Some(Object::Array(entries)) => {
                    let mut names = Vec::with_capacity(entries.len());
                    for entry in &entries {
                        match resolve_name(document, entry) {
                            Some(name) => names.push(name),
                            None => {
                                names.clear();
                                break;
                            }
                        }
                    }
                    if names.is_empty() { None } else { Some(names) }
                }
                _ => None,
            };
            let valid = names.as_ref().is_some_and(|names| {
                names
                    .iter()
                    .all(|name| crate::validate_objects::blend_name_ok(name))
            });
            if !valid {
                findings.push(Finding {
                    check: "pdfa-annotation-blend",
                    clause,
                    detail: format!(
                        "page {page_index} annotation {annot_index}: /BM is not a blend mode defined in ISO 32000"
                    ),
                });
            }
        }
    }
    findings
}

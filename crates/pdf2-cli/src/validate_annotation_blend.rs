//! PDF/A annotation blend-mode clause (ISO 19005-2/3 §6.2.10, ISO 19005-4
//! §6.2.9).
//!
//! An annotation dictionary's `/BM` entry, when present, shall name only blend
//! modes defined in ISO 32000. Annotation arrays stop at a fixed cap, `/BM`
//! arrays stop at [`MAX_BLEND_ENTRIES`] and indirect annotations are visited
//! once.

use pdf2::{Document, Object, ObjectId};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_ANNOTATIONS: usize = 4096;
/// Most `/BM` entries validated for one annotation; longer arrays are reported
/// and only their first [`MAX_BLEND_ENTRIES`] entries are inspected.
const MAX_BLEND_ENTRIES: usize = 4096;

fn resolve(document: &Document, object: &Object) -> Option<Object> {
    match object {
        Object::Reference(id) => document.get_object(*id).ok(),
        other => Some(other.clone()),
    }
}

fn blend_entry_ok(document: &Document, entry: &Object) -> bool {
    match entry {
        Object::Name(name) => crate::validate_objects::blend_name_ok(name),
        Object::Reference(id) => matches!(
            document.get_object(*id),
            Ok(Object::Name(name)) if crate::validate_objects::blend_name_ok(&name)
        ),
        _ => false,
    }
}

fn check_blend(
    document: &Document,
    blend: &Object,
    clause: &'static str,
    where_: &str,
    findings: &mut Vec<Finding>,
) {
    let invalid = || Finding {
        check: "pdfa-annotation-blend",
        clause,
        detail: format!("{where_}: /BM is not a blend mode defined in ISO 32000"),
    };
    let owned;
    let resolved = match blend {
        Object::Reference(id) => match document.get_object(*id) {
            Ok(object) => {
                owned = object;
                &owned
            }
            Err(_) => {
                findings.push(invalid());
                return;
            }
        },
        other => other,
    };
    match resolved {
        Object::Name(name) => {
            if !crate::validate_objects::blend_name_ok(name) {
                findings.push(invalid());
            }
        }
        Object::Array(entries) => {
            if entries.len() > MAX_BLEND_ENTRIES {
                findings.push(Finding {
                    check: "pdfa-annotation-blend",
                    clause,
                    detail: format!(
                        "{where_}: /BM has {} entries; checking only the first {MAX_BLEND_ENTRIES}",
                        entries.len()
                    ),
                });
            }
            let valid = !entries.is_empty()
                && entries
                    .iter()
                    .take(MAX_BLEND_ENTRIES)
                    .all(|entry| blend_entry_ok(document, entry));
            if !valid {
                findings.push(invalid());
            }
        }
        _ => findings.push(invalid()),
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
            let where_ = format!("page {page_index} annotation {annot_index}");
            check_blend(document, blend, clause, &where_, &mut findings);
        }
    }
    findings
}

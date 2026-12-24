//! PDF/A annotation appearance-stream `/BBox` clause (ISO 19005-2/3/4
//! §6.3.3).
//!
//! Every normal appearance stream — directly or under a button's state
//! dictionary — shall be a Form XObject carrying a `/BBox` array of four
//! numbers. Annotation arrays are capped and indirect annotations are visited
//! once.

use pdf2::{Dictionary, Document, Object};
use std::collections::BTreeSet;

use super::{MAX_ANNOTATIONS, label, resolve, resolve_dict, resolve_name};
use crate::validate::Finding;

const MAX_STATE_ENTRIES: usize = 256;

/// Run the appearance-stream `/BBox` clause for PDF/A-2/3/4.
pub(crate) fn annotation_bbox_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    if part == b"1" {
        return Vec::new();
    }
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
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
            let subtype = annot
                .get(b"Subtype")
                .and_then(|value| resolve_name(document, value))
                .unwrap_or_default();
            let Some(ap) = annot
                .get(b"AP")
                .and_then(|value| resolve_dict(document, value))
            else {
                continue;
            };
            let Some(normal) = ap.get(b"N") else {
                continue;
            };
            let where_ = format!("page {page_index} annotation {annot_index}");
            match resolve(document, normal) {
                Some(Object::Stream(stream)) => {
                    check_bbox(document, part, stream.dict(), &where_, &mut findings);
                }
                Some(Object::Dictionary(states)) if subtype == b"Widget" => {
                    for (_, value) in states.iter().take(MAX_STATE_ENTRIES) {
                        if let Some(Object::Stream(stream)) = resolve(document, value) {
                            check_bbox(document, part, stream.dict(), &where_, &mut findings);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    findings
}

fn check_bbox(
    document: &Document,
    part: &[u8],
    dict: &Dictionary,
    where_: &str,
    findings: &mut Vec<Finding>,
) {
    let valid = match dict.get(b"BBox") {
        Some(value) => {
            matches!(resolve(document, value), Some(Object::Array(items)) if items.len() == 4 && items.iter().all(|item| matches!(resolve(document, item), Some(Object::Integer(_) | Object::Real(_)))))
        }
        None => false,
    };
    if !valid {
        findings.push(Finding {
            check: "pdfa-appearance-bbox",
            clause: "6.3.3",
            detail: format!(
                "{where_}: normal appearance stream has no /BBox array of four numbers, which {} requires",
                label(part)
            ),
        });
    }
}

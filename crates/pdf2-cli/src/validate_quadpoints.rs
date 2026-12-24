//! PDF 2.0 annotation quadrilateral-points clause (ISO 32000-2 §12.5.6.5).
//!
//! A markup annotation's `/QuadPoints` array shall contain a non-zero multiple
//! of eight numbers — four corners per quadrilateral, eight numbers per
//! quadrilateral — each a number. The page and annotation walks are bounded.

use pdf2::{Dictionary, Document, Object};

use crate::validate::Finding;

const CHECK: &str = "pdf2-annotation-quadpoints";
const CLAUSE: &str = "12.5.6.5";
const MAX_ANNOTATIONS: usize = 65_536;
const MAX_POINTS: usize = 65_536;

fn resolve(document: &Document, object: &Object) -> Option<Object> {
    match object {
        Object::Reference(id) => document.get_object(*id).ok(),
        other => Some(other.clone()),
    }
}

fn check_annotation(
    document: &Document,
    page_index: usize,
    annot_index: usize,
    dict: &Dictionary,
    findings: &mut Vec<Finding>,
) {
    let Some(raw) = dict.get(b"QuadPoints") else {
        return;
    };
    let Some(resolved) = resolve(document, raw) else {
        findings.push(Finding {
            check: CHECK,
            clause: CLAUSE,
            detail: format!(
                "page {page_index} annotation {annot_index}: /QuadPoints does not resolve"
            ),
        });
        return;
    };
    let Object::Array(points) = resolved else {
        findings.push(Finding {
            check: CHECK,
            clause: CLAUSE,
            detail: format!(
                "page {page_index} annotation {annot_index}: /QuadPoints is not an array"
            ),
        });
        return;
    };
    if points.is_empty() || points.len() % 8 != 0 {
        findings.push(Finding {
            check: CHECK,
            clause: CLAUSE,
            detail: format!(
                "page {page_index} annotation {annot_index}: /QuadPoints has {} entries; it must be a non-zero multiple of 8",
                points.len()
            ),
        });
        return;
    }
    for (index, point) in points.iter().take(MAX_POINTS).enumerate() {
        if resolve(document, point)
            .and_then(|object| object.as_real())
            .is_none()
        {
            findings.push(Finding {
                check: CHECK,
                clause: CLAUSE,
                detail: format!(
                    "page {page_index} annotation {annot_index}: /QuadPoints entry {index} is not a number"
                ),
            });
            break;
        }
    }
}

/// Run the annotation quadrilateral-points clause.
pub(crate) fn annotation_quadpoint_rules(document: &Document) -> Vec<Finding> {
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    for (page_index, page) in pages.iter().enumerate() {
        let Some(id) = page.id else {
            continue;
        };
        let Ok(object) = document.get_object(id) else {
            continue;
        };
        let Some(page_dict) = object.as_dict() else {
            continue;
        };
        let Some(annots) = page_dict.get(b"Annots") else {
            continue;
        };
        let Some(Object::Array(annots)) = resolve(document, annots) else {
            continue;
        };
        for (annot_index, annot) in annots.iter().take(MAX_ANNOTATIONS).enumerate() {
            let Some(dict) = resolve(document, annot).and_then(|object| object.as_dict().cloned())
            else {
                continue;
            };
            check_annotation(document, page_index, annot_index, &dict, &mut findings);
        }
    }
    findings
}

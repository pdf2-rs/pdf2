//! PDF 2.0 annotation popup-link clause (ISO 32000-2 §12.5.3, Table 166).
//!
//! An annotation's `/Popup` entry, when present, shall be an indirect
//! reference to a Popup annotation, and a Popup annotation shall carry a
//! `/Parent` indirect reference to the annotation it belongs to. Annotation
//! arrays are capped and indirect annotations are visited once.

use pdf2::{Document, Object};
use std::collections::BTreeSet;

use super::{MAX_ANNOTATIONS, resolve, resolve_dict, resolve_name};
use crate::validate::Finding;

fn is_popup(document: &Document, object: &Object) -> bool {
    resolve_dict(document, object)
        .and_then(|dict| dict.get(b"Subtype").cloned())
        .and_then(|value| resolve_name(document, &value))
        .as_deref()
        == Some(b"Popup")
}

/// Run the annotation popup-link clause for PDF/A-2/3/4.
pub(crate) fn annotation_popup_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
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
            let where_ = format!("page {page_index} annotation {annot_index}");
            if let Some(popup) = annot.get(b"Popup")
                && (matches!(resolve(document, popup), Some(Object::Null) | None)
                    || !matches!(popup, Object::Reference(_))
                    || !is_popup(document, popup))
            {
                findings.push(Finding {
                    check: "pdf2-annotation-popup",
                    clause: "12.5.3",
                    detail: format!(
                        "{where_}: /Popup does not reference a Popup annotation, which PDF 2.0 requires"
                    ),
                });
            }
            if subtype == b"Popup" {
                let parent_ok = annot.get(b"Parent").is_some_and(|parent| {
                    matches!(parent, Object::Reference(_))
                        && resolve_dict(document, parent).is_some()
                });
                if !parent_ok {
                    findings.push(Finding {
                        check: "pdf2-annotation-popup",
                        clause: "12.5.3",
                        detail: format!(
                            "{where_}: Popup annotation has no /Parent reference to its annotation, which PDF 2.0 requires"
                        ),
                    });
                }
            }
        }
    }
    findings
}

//! PDF 2.0 annotation opacity clause (ISO 32000-2 §12.5.3, Table 166).
//!
//! An annotation dictionary's constant opacity `/CA`, when present, shall be a
//! number between 0.0 and 1.0 inclusive. PDF/A-2/3/4 permit transparency, so
//! this base PDF 2.0 range rule applies where PDF/A-1 requires `/CA` 1.0.

use pdf2::{Document, Object};
use std::collections::BTreeSet;

use super::{MAX_ANNOTATIONS, resolve, resolve_dict, resolve_number};
use crate::validate::Finding;

/// Run the annotation opacity range clause for PDF/A-2/3/4.
pub(crate) fn annotation_opacity_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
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
            let Some(ca) = annot.get(b"CA") else {
                continue;
            };
            let value = resolve_number(document, ca);
            if value.is_some_and(|value| (0.0..=1.0).contains(&value)) {
                continue;
            }
            let shown = value.map_or_else(|| "not a number".to_owned(), |value| format!("{value}"));
            findings.push(Finding {
                check: "pdf2-annotation-opacity",
                clause: "12.5.3",
                detail: format!(
                    "page {page_index} annotation {annot_index}: /CA is {shown}, outside the 0.0 to 1.0 range PDF 2.0 requires"
                ),
            });
        }
    }
    findings
}

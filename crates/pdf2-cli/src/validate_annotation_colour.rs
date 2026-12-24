//! PDF 2.0 annotation colour clause (ISO 32000-2 §12.5.3, Table 166).
//!
//! An annotation dictionary's `/C` colour entry, when present, shall be an
//! array of at most four numbers, each in the closed range 0.0 to 1.0.
//! Annotation arrays are capped and indirect annotations are visited once.

use pdf2::{Document, Object};
use std::collections::BTreeSet;

use super::{MAX_ANNOTATIONS, resolve, resolve_dict};
use crate::validate::Finding;

const CHECK: &str = "pdf2-annotation-colour";
const CLAUSE: &str = "12.5.3";
const MAX_COLOUR_ENTRIES: usize = 4;
const MAX_SCAN_ENTRIES: usize = 4096;

fn push(findings: &mut Vec<Finding>, where_: &str, detail: String) {
    findings.push(Finding {
        check: CHECK,
        clause: CLAUSE,
        detail: format!("{where_}: {detail}"),
    });
}

fn check_colour(document: &Document, raw: &Object, where_: &str, findings: &mut Vec<Finding>) {
    let Some(resolved) = resolve(document, raw) else {
        push(findings, where_, "/C does not resolve".to_owned());
        return;
    };
    if resolved.is_null() {
        return;
    }
    let Object::Array(items) = resolved else {
        push(findings, where_, "/C is not an array".to_owned());
        return;
    };
    if items.len() > MAX_COLOUR_ENTRIES {
        push(
            findings,
            where_,
            format!(
                "/C has {} entries; it must hold at most four numbers",
                items.len()
            ),
        );
    }
    for (index, item) in items.iter().take(MAX_SCAN_ENTRIES).enumerate() {
        match resolve(document, item).and_then(|object| object.as_real()) {
            Some(value) if (0.0..=1.0).contains(&value) => {}
            Some(value) => push(
                findings,
                where_,
                format!("/C entry {index} is {value}, outside the 0.0 to 1.0 range"),
            ),
            None => push(
                findings,
                where_,
                format!("/C entry {index} is not a number"),
            ),
        }
    }
}

/// Run the annotation colour clause.
pub(crate) fn annotation_colour_rules(document: &Document) -> Vec<Finding> {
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
            if let Some(colour) = annot.get(b"C") {
                let where_ = format!("page {page_index} annotation {annot_index}");
                check_colour(document, colour, &where_, &mut findings);
            }
        }
    }
    findings
}

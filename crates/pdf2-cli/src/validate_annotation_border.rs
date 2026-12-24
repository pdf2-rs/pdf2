//! PDF 2.0 annotation border clause (ISO 32000-2 §12.5.4, Table 168).
//!
//! An annotation's `/Border` array, when present, shall hold three numbers
//! `[h v w]` — horizontal and vertical corner radii and border width — all
//! non-negative, with an optional legacy PDF 1.1 dash array as its fourth
//! entry. Its `/BS` border style dictionary, when present, shall be a
//! dictionary whose `/W` is a non-negative number, `/S` is one of the five
//! standard styles and `/D` is an array of non-negative numbers. Annotation
//! arrays are capped and indirect annotations are visited once.

use pdf2::{Document, Object};
use std::collections::BTreeSet;

use super::{MAX_ANNOTATIONS, resolve, resolve_dict};
use crate::validate::Finding;

const CHECK: &str = "pdf2-annotation-border";
const CLAUSE: &str = "12.5.4";
const BORDER_STYLES: [&[u8]; 5] = [b"S", b"D", b"B", b"I", b"U"];
const MAX_DASH_ENTRIES: usize = 4096;

fn push(findings: &mut Vec<Finding>, where_: &str, detail: String) {
    findings.push(Finding {
        check: CHECK,
        clause: CLAUSE,
        detail: format!("{where_}: {detail}"),
    });
}

fn check_non_negative(
    document: &Document,
    raw: &Object,
    label: &str,
    where_: &str,
    findings: &mut Vec<Finding>,
) {
    match resolve(document, raw) {
        Some(object) => match object.as_real() {
            Some(value) if value.is_finite() && value >= 0.0 => {}
            Some(value) => push(
                findings,
                where_,
                format!("{label} is {value}; it must be non-negative"),
            ),
            None => push(findings, where_, format!("{label} is not a number")),
        },
        None => push(findings, where_, format!("{label} does not resolve")),
    }
}

fn check_dash(
    document: &Document,
    raw: &Object,
    label: &str,
    where_: &str,
    findings: &mut Vec<Finding>,
) {
    let Some(resolved) = resolve(document, raw) else {
        push(findings, where_, format!("{label} does not resolve"));
        return;
    };
    if resolved.is_null() {
        return;
    }
    let Object::Array(items) = resolved else {
        push(findings, where_, format!("{label} is not an array"));
        return;
    };
    if items.len() > MAX_DASH_ENTRIES {
        push(
            findings,
            where_,
            format!(
                "{label} has {} entries; checking only the first {MAX_DASH_ENTRIES}",
                items.len()
            ),
        );
    }
    for (index, item) in items.iter().take(MAX_DASH_ENTRIES).enumerate() {
        match resolve(document, item).and_then(|object| object.as_real()) {
            Some(value) if value.is_finite() && value >= 0.0 => {}
            Some(value) => push(
                findings,
                where_,
                format!("{label} entry {index} is {value}; it must be non-negative"),
            ),
            None => push(
                findings,
                where_,
                format!("{label} entry {index} is not a number"),
            ),
        }
    }
}

fn check_border(document: &Document, raw: &Object, where_: &str, findings: &mut Vec<Finding>) {
    let Some(resolved) = resolve(document, raw) else {
        push(findings, where_, "/Border does not resolve".to_owned());
        return;
    };
    if resolved.is_null() {
        return;
    }
    let Object::Array(items) = resolved else {
        push(findings, where_, "/Border is not an array".to_owned());
        return;
    };
    if !(3..=4).contains(&items.len()) {
        push(
            findings,
            where_,
            format!(
                "/Border has {} entries; it must hold three numbers and an optional dash array",
                items.len()
            ),
        );
    }
    for (index, item) in items.iter().take(3).enumerate() {
        check_non_negative(
            document,
            item,
            &format!("/Border entry {index}"),
            where_,
            findings,
        );
    }
    if let Some(dash) = items.get(3) {
        check_dash(document, dash, "/Border dash pattern", where_, findings);
    }
}

fn check_border_style(
    document: &Document,
    raw: &Object,
    where_: &str,
    findings: &mut Vec<Finding>,
) {
    let Some(resolved) = resolve(document, raw) else {
        push(findings, where_, "/BS does not resolve".to_owned());
        return;
    };
    if resolved.is_null() {
        return;
    }
    let Object::Dictionary(dict) = resolved else {
        push(findings, where_, "/BS is not a dictionary".to_owned());
        return;
    };
    if let Some(width) = dict.get(b"W") {
        match resolve(document, width) {
            Some(Object::Null) => {}
            Some(_) => check_non_negative(document, width, "/BS /W", where_, findings),
            None => push(findings, where_, "/BS /W does not resolve".to_owned()),
        }
    }
    if let Some(style) = dict.get(b"S") {
        match resolve(document, style) {
            Some(Object::Null) => {}
            Some(Object::Name(name)) => {
                if !BORDER_STYLES.contains(&name.as_slice()) {
                    push(
                        findings,
                        where_,
                        format!(
                            "/BS /S is /{}; it must be one of /S, /D, /B, /I or /U",
                            String::from_utf8_lossy(&name)
                        ),
                    );
                }
            }
            Some(_) => push(findings, where_, "/BS /S is not a name".to_owned()),
            None => push(findings, where_, "/BS /S does not resolve".to_owned()),
        }
    }
    if let Some(dash) = dict.get(b"D") {
        check_dash(document, dash, "/BS /D", where_, findings);
    }
}

/// Run the annotation border clause.
pub(crate) fn annotation_border_rules(document: &Document) -> Vec<Finding> {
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
            let where_ = format!("page {page_index} annotation {annot_index}");
            if let Some(border) = annot.get(b"Border") {
                check_border(document, border, &where_, &mut findings);
            }
            if let Some(bs) = annot.get(b"BS") {
                check_border_style(document, bs, &where_, &mut findings);
            }
        }
    }
    findings
}

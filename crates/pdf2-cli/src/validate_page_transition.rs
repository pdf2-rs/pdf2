//! PDF 2.0 page transition clause (ISO 32000-2 §12.4.4, Table 164).
//!
//! A page's `/Trans` dictionary shall name one of the standard presentation
//! transition styles in `/S`, its optional `/D` duration shall be a
//! non-negative number, and its optional `/Dm` direction shall be `/H` or
//! `/V`. The page walk is bounded by the document's page limit.

use pdf2::{Document, Object};

use super::{resolve, resolve_dict, resolve_name};
use crate::validate::Finding;

const CHECK: &str = "pdf2-page-transition";
const CLAUSE: &str = "12.4.4";
const STYLES: &[&[u8]] = &[
    b"Split",
    b"Blinds",
    b"Box",
    b"Wipe",
    b"Dissolve",
    b"Glitter",
    b"R",
    b"Fly",
    b"Push",
    b"Cover",
    b"Uncover",
    b"Fade",
];

fn push(findings: &mut Vec<Finding>, detail: String) {
    findings.push(Finding {
        check: CHECK,
        clause: CLAUSE,
        detail,
    });
}

/// Run the page transition clause.
pub(crate) fn page_transition_rules(document: &Document) -> Vec<Finding> {
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    for (page_index, page) in pages.iter().enumerate() {
        let Some(id) = page.id else {
            continue;
        };
        let Ok(Object::Dictionary(dict)) = document.get_object(id) else {
            continue;
        };
        let Some(trans) = dict.get(b"Trans") else {
            continue;
        };
        let Some(trans) = resolve_dict(document, trans) else {
            push(
                &mut findings,
                format!("page {page_index}: /Trans is not a transition dictionary"),
            );
            continue;
        };
        let where_ = format!("page {page_index} /Trans");
        match trans.get(b"S") {
            None => push(
                &mut findings,
                format!("{where_}: has no /S transition style"),
            ),
            Some(style) => match resolve_name(document, style) {
                Some(name) if STYLES.contains(&name.as_slice()) => {}
                Some(name) => push(
                    &mut findings,
                    format!(
                        "{where_}: /S /{} is not a standard transition style",
                        String::from_utf8_lossy(&name)
                    ),
                ),
                None => push(&mut findings, format!("{where_}: /S is not a name")),
            },
        }
        if let Some(duration) = trans.get(b"D") {
            match resolve(document, duration).and_then(|object| object.as_real()) {
                Some(value) if value >= 0.0 => {}
                Some(value) => push(
                    &mut findings,
                    format!("{where_}: /D is {value}, which is negative"),
                ),
                None => push(&mut findings, format!("{where_}: /D is not a number")),
            }
        }
        if let Some(direction) = trans.get(b"Dm") {
            match resolve_name(document, direction) {
                Some(name) if matches!(name.as_slice(), b"H" | b"V") => {}
                Some(name) => push(
                    &mut findings,
                    format!(
                        "{where_}: /Dm is /{}; it must be /H or /V",
                        String::from_utf8_lossy(&name)
                    ),
                ),
                None => push(&mut findings, format!("{where_}: /Dm is not a name")),
            }
        }
    }
    findings
}

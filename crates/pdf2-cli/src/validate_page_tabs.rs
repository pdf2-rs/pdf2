//! PDF 2.0 page tab-order clause (ISO 32000-2 §7.7.3.3, Table 31).
//!
//! A page dictionary's `/Tabs` entry, when present, shall be a name giving the
//! order in which interactive annotations are traversed: `/R`, `/C`, `/S`,
//! `/A` or `/W`. The page walk is the document's own, bounded page list.

use pdf2::{Document, Object};

use super::resolve;
use crate::validate::Finding;

const CHECK: &str = "pdf2-page-tabs";
const CLAUSE: &str = "7.7.3.3";
const TAB_ORDERS: [&[u8]; 5] = [b"R", b"C", b"S", b"A", b"W"];

fn push(findings: &mut Vec<Finding>, detail: String) {
    findings.push(Finding {
        check: CHECK,
        clause: CLAUSE,
        detail,
    });
}

/// Run the page tab-order clause.
pub(crate) fn page_tabs_rules(document: &Document) -> Vec<Finding> {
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
        let Some(tabs) = dict.get(b"Tabs") else {
            continue;
        };
        match resolve(document, tabs) {
            Some(Object::Null) => {}
            Some(Object::Name(name)) if TAB_ORDERS.contains(&name.as_slice()) => {}
            Some(Object::Name(name)) => push(
                &mut findings,
                format!(
                    "page {page_index} /Tabs is /{}; it must be one of /R, /C, /S, /A or /W",
                    String::from_utf8_lossy(&name)
                ),
            ),
            Some(_) => push(
                &mut findings,
                format!("page {page_index} /Tabs is not a name"),
            ),
            None => push(
                &mut findings,
                format!("page {page_index} /Tabs does not resolve"),
            ),
        }
    }
    findings
}

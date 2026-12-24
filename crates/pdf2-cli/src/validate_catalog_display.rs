//! PDF 2.0 document catalog display clause (ISO 32000-2 §7.7.2, Table 29).
//!
//! The catalog's `/PageLayout` and `/PageMode` entries, when present, shall
//! each be a name from the standard enumerations that control how a viewer
//! lays out and opens the document. Both are read from the object cache.

use pdf2::{Dictionary, Document, Object};

use super::resolve;
use crate::validate::Finding;

const CHECK: &str = "pdf2-catalog-display";
const CLAUSE: &str = "7.7.2";
const PAGE_LAYOUTS: [&[u8]; 6] = [
    b"SinglePage",
    b"OneColumn",
    b"TwoColumnLeft",
    b"TwoColumnRight",
    b"TwoPageLeft",
    b"TwoPageRight",
];
const PAGE_MODES: [&[u8]; 6] = [
    b"UseNone",
    b"UseOutlines",
    b"UseThumbs",
    b"FullScreen",
    b"UseOC",
    b"UseAttachments",
];

fn push(findings: &mut Vec<Finding>, detail: String) {
    findings.push(Finding {
        check: CHECK,
        clause: CLAUSE,
        detail,
    });
}

fn check_name(
    document: &Document,
    catalog: &Dictionary,
    key: &[u8],
    label: &str,
    allowed: &[&[u8]],
    findings: &mut Vec<Finding>,
) {
    let Some(raw) = catalog.get(key) else {
        return;
    };
    let spelled = String::from_utf8_lossy(key);
    match resolve(document, raw) {
        Some(Object::Null) => {}
        Some(Object::Name(name)) if allowed.contains(&name.as_slice()) => {}
        Some(Object::Name(name)) => push(
            findings,
            format!(
                "catalog /{spelled} is /{}, which is not a standard {label}",
                String::from_utf8_lossy(&name)
            ),
        ),
        Some(_) => push(findings, format!("catalog /{spelled} is not a name")),
        None => push(findings, format!("catalog /{spelled} does not resolve")),
    }
}

/// Run the catalog page layout and page mode clause.
pub(crate) fn catalog_display_rules(document: &Document) -> Vec<Finding> {
    let Ok(catalog) = document.catalog_dict() else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    check_name(
        document,
        &catalog,
        b"PageLayout",
        "page layout",
        &PAGE_LAYOUTS,
        &mut findings,
    );
    check_name(
        document,
        &catalog,
        b"PageMode",
        "page mode",
        &PAGE_MODES,
        &mut findings,
    );
    findings
}

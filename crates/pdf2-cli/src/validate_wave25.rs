//! Wave-25 PDF 2.0 display and annotation presentation clauses: annotation
//! borders and colours, page tab order, catalog page layout/mode and viewer
//! preferences, declared through one root module so `main.rs` stays under the
//! 500-line source gate.
//!
//! These are base ISO 32000-2 rules shared by every PDF/A profile part
//! (PDF/A-1b/2b/3b/4), so they apply wherever a profile is checked. Every walk
//! is bounded in annotations and total work and guards against reference
//! cycles with visited-object sets; values resolve through the document's
//! object cache.

use pdf2::{Dictionary, Document, Object};

use crate::validate::Finding;

#[path = "validate_annotation_border.rs"]
pub(crate) mod validate_annotation_border;
#[path = "validate_annotation_colour.rs"]
pub(crate) mod validate_annotation_colour;
#[path = "validate_catalog_display.rs"]
pub(crate) mod validate_catalog_display;
#[path = "validate_page_tabs.rs"]
pub(crate) mod validate_page_tabs;
#[path = "validate_viewer_preferences.rs"]
pub(crate) mod validate_viewer_preferences;

/// Most annotations one validation walks on a page.
pub(crate) const MAX_ANNOTATIONS: usize = 4096;

pub(crate) fn resolve(document: &Document, object: &Object) -> Option<Object> {
    match object {
        Object::Reference(id) => document.get_object(*id).ok(),
        other => Some(other.clone()),
    }
}

pub(crate) fn resolve_dict(document: &Document, object: &Object) -> Option<Dictionary> {
    match resolve(document, object)? {
        Object::Dictionary(dict) => Some(dict),
        _ => None,
    }
}

/// Run the wave-25 PDF 2.0 display and annotation clauses for every PDF/A
/// profile.
pub(crate) fn wave25_rules(document: &Document) -> Vec<Finding> {
    let mut findings = validate_annotation_border::annotation_border_rules(document);
    findings.extend(validate_annotation_colour::annotation_colour_rules(
        document,
    ));
    findings.extend(validate_page_tabs::page_tabs_rules(document));
    findings.extend(validate_catalog_display::catalog_display_rules(document));
    findings.extend(validate_viewer_preferences::viewer_preferences_rules(
        document,
    ));
    findings
}

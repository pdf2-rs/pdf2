//! Wave-22 PDF/A and PDF 2.0 annotation and signature clauses: signature
//! `/SubFilter`, appearance-stream `/BBox`, annotation opacity, popup links
//! and reply relations, declared through one root module so `main.rs` stays
//! under the 500-line source gate.
//!
//! Every walk is bounded: annotation arrays stop at [`MAX_ANNOTATIONS`],
//! field trees at [`MAX_FIELD_DEPTH`] with visited-object sets, and every
//! value is resolved through the document's own object cache.

use pdf2::{Dictionary, Document, Object};

use crate::validate::Finding;

#[path = "validate_annotation_bbox.rs"]
pub(crate) mod validate_annotation_bbox;
#[path = "validate_annotation_opacity.rs"]
pub(crate) mod validate_annotation_opacity;
#[path = "validate_annotation_popup.rs"]
pub(crate) mod validate_annotation_popup;
#[path = "validate_annotation_reply.rs"]
pub(crate) mod validate_annotation_reply;
#[path = "validate_signature_subfilter.rs"]
pub(crate) mod validate_signature_subfilter;

/// Most annotations one validation walks on a page.
pub(crate) const MAX_ANNOTATIONS: usize = 4096;
/// Deepest interactive-form field tree walked.
pub(crate) const MAX_FIELD_DEPTH: usize = 32;
/// Most field dictionaries one validation walks.
pub(crate) const MAX_FIELDS: usize = 4096;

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

pub(crate) fn resolve_name(document: &Document, object: &Object) -> Option<Vec<u8>> {
    match resolve(document, object)? {
        Object::Name(name) => Some(name),
        _ => None,
    }
}

pub(crate) fn resolve_number(document: &Document, object: &Object) -> Option<f64> {
    resolve(document, object)?.as_real()
}

pub(crate) fn label(part: &[u8]) -> &'static str {
    match part {
        b"1" => "PDF/A-1",
        b"2" => "PDF/A-2",
        b"3" => "PDF/A-3",
        _ => "PDF/A-4",
    }
}

/// Run only the wave-22 ISO 32000-2 clauses, without the PDF/A signature and
/// appearance-stream rules that share this module.
pub(crate) fn pdf2_wave22_rules(document: &Document) -> Vec<Finding> {
    let mut findings = validate_annotation_opacity::annotation_opacity_rules(document, b"2");
    findings.extend(validate_annotation_popup::annotation_popup_rules(
        document, b"2",
    ));
    findings.extend(validate_annotation_reply::annotation_reply_rules(
        document, b"2",
    ));
    findings
}

/// Run the wave-22 clauses for the PDF/A part named by `part`.
pub(crate) fn wave22_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    if part == b"1" {
        return Vec::new();
    }
    let mut findings = validate_signature_subfilter::signature_subfilter_rules(document, part);
    findings.extend(validate_annotation_bbox::annotation_bbox_rules(
        document, part,
    ));
    findings.extend(validate_annotation_opacity::annotation_opacity_rules(
        document, part,
    ));
    findings.extend(validate_annotation_popup::annotation_popup_rules(
        document, part,
    ));
    findings.extend(validate_annotation_reply::annotation_reply_rules(
        document, part,
    ));
    findings
}

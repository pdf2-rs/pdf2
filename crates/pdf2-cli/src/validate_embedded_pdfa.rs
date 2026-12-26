//! PDF/A embedded-file compliance: PDF/A-2 §6.8 requires an embedded file to
//! be PDF/A-1 or PDF/A-2; PDF/A-4 §6.9 accepts PDF/A-1, PDF/A-2 or PDF/A-4.
//!
//! Only PDF/A-2 and PDF/A-4 gate this clause (PDF/A-3 permits arbitrary
//! attachments). The walk is a bounded live-object scan; each embedded stream
//! is decoded under a capped budget and opened as a PDF to read its XMP
//! identification.

use pdf2::{Dictionary, Document, Object, XrefEntry};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_OBJECTS: usize = 65_536;
const MAX_FILES: usize = 256;
const MAX_FILE_BYTES: usize = 32 << 20;

fn resolve(document: &Document, object: &Object) -> Option<Object> {
    match object {
        Object::Reference(id) => document.get_object(*id).ok(),
        other => Some(other.clone()),
    }
}

fn resolve_dict(document: &Document, object: &Object) -> Option<Dictionary> {
    match resolve(document, object)? {
        Object::Dictionary(dict) => Some(dict),
        _ => None,
    }
}

fn clause(part: &[u8]) -> &'static str {
    if part == b"2" { "6.8" } else { "6.9" }
}

fn label(part: &[u8]) -> &'static str {
    if part == b"2" { "PDF/A-2" } else { "PDF/A-4" }
}

fn allowed_parts(part: &[u8]) -> &'static [&'static [u8]] {
    if part == b"2" {
        &[b"1", b"2"]
    } else {
        &[b"1", b"2", b"4"]
    }
}

fn identifies_pdfa(bytes: &[u8], allowed: &[&[u8]]) -> bool {
    if !bytes.starts_with(b"%PDF-") {
        return false;
    }
    let Ok(nested) = Document::open(bytes.to_vec()) else {
        return false;
    };
    let Ok(Some(packet)) = nested.metadata() else {
        return false;
    };
    let Some(xml) = crate::validate_xmp_packet::parse(&packet) else {
        return false;
    };
    allowed
        .iter()
        .any(|part| crate::validate_xmp_packet::marker(&xml, "part", part))
}

/// Run the embedded-file compliance clause for the PDF/A part named by `part`.
pub(crate) fn embedded_compliance_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    if part != b"2" && part != b"4" {
        return Vec::new();
    }
    let allowed = allowed_parts(part);
    let limit = document.object_limit().min(MAX_OBJECTS);
    let mut scanned = 0_usize;
    let mut files = 0_usize;
    let mut findings = Vec::new();
    for (number, entry) in document.xref() {
        if *number == 0 || matches!(entry, XrefEntry::Free { .. }) {
            continue;
        }
        if scanned >= limit || files >= MAX_FILES {
            break;
        }
        scanned += 1;
        let Ok(Object::Dictionary(dict)) = document.get_object_by_number(*number) else {
            continue;
        };
        let Some(ef) = dict
            .get(b"EF")
            .and_then(|value| resolve_dict(document, value))
        else {
            continue;
        };
        let mut seen_streams = BTreeSet::new();
        for (key, value) in ef.iter() {
            if files >= MAX_FILES {
                break;
            }
            if let Object::Reference(id) = value
                && !seen_streams.insert(*id)
            {
                continue;
            }
            let Some(Object::Stream(stream)) = resolve(document, value) else {
                continue;
            };
            files += 1;
            let document_limit = document.decoded_limit();
            let cap = document_limit.min(MAX_FILE_BYTES);
            if cap == 0 {
                continue;
            }
            document.set_decoded_limit(cap);
            let decoded = document.decode_stream(&stream);
            document.set_decoded_limit(document_limit);
            let compliant = match decoded {
                Ok(bytes) => identifies_pdfa(&bytes, allowed),
                Err(_) => false,
            };
            if !compliant {
                let key = String::from_utf8_lossy(key);
                let expected = if part == b"2" {
                    "PDF/A-1 or PDF/A-2"
                } else {
                    "PDF/A-1, PDF/A-2 or PDF/A-4"
                };
                findings.push(Finding {
                    check: "pdfa-embedded-compliance",
                    clause: clause(part),
                    detail: format!(
                        "file specification object {number} /EF /{key} is not an embedded {expected} document, which {} requires",
                        label(part)
                    ),
                });
            }
        }
    }
    findings
}

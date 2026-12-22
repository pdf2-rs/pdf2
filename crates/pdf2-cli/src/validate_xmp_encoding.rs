//! PDF/A XMP metadata-stream encoding (ISO 19005-2/3 §6.6.2.1, ISO 19005-4
//! §6.7.2.1): every metadata stream's XMP packet shall be UTF-8.
//!
//! The walk is a bounded linear scan of the live object table. Streams that
//! cannot be decoded are left to the stream/metadata clauses, which report the
//! underlying failure.

use pdf2::{Dictionary, Document, Object, XrefEntry};

use crate::validate::Finding;

const MAX_METADATA_OBJECTS: usize = 65_536;
const MAX_METADATA_STREAMS: usize = 256;

fn resolve(document: &Document, object: &Object) -> Option<Object> {
    match object {
        Object::Reference(id) => document.get_object(*id).ok(),
        other => Some(other.clone()),
    }
}

fn resolve_name(document: &Document, object: &Object) -> Option<Vec<u8>> {
    match resolve(document, object)? {
        Object::Name(name) => Some(name),
        _ => None,
    }
}

fn metadata_clause(part: &[u8]) -> &'static str {
    if part == b"4" { "6.7.2.1" } else { "6.6.2.1" }
}

fn label(part: &[u8]) -> &'static str {
    match part {
        b"2" => "PDF/A-2",
        b"3" => "PDF/A-3",
        _ => "PDF/A-4",
    }
}

fn is_metadata_stream(document: &Document, dict: &Dictionary) -> bool {
    let kind = dict
        .get(b"Type")
        .and_then(|value| resolve_name(document, value));
    let subtype = dict
        .get(b"Subtype")
        .and_then(|value| resolve_name(document, value));
    kind.as_deref() == Some(b"Metadata") || subtype.as_deref() == Some(b"XML")
}

/// Run the XMP UTF-8 encoding clause for the PDF/A part named by `part`.
pub(crate) fn xmp_encoding_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    if part == b"1" {
        return Vec::new();
    }
    let limit = document.object_limit().min(MAX_METADATA_OBJECTS);
    let mut scanned = 0_usize;
    let mut streams = 0_usize;
    let mut findings = Vec::new();
    for (number, entry) in document.xref() {
        if *number == 0 || matches!(entry, XrefEntry::Free { .. }) {
            continue;
        }
        if scanned >= limit || streams >= MAX_METADATA_STREAMS {
            break;
        }
        scanned += 1;
        let Ok(Object::Stream(stream)) = document.get_object_by_number(*number) else {
            continue;
        };
        if !is_metadata_stream(document, stream.dict()) {
            continue;
        }
        streams += 1;
        let Ok(packet) = document.decode_stream(&stream) else {
            continue;
        };
        let invalid_utf8 = std::str::from_utf8(&packet).is_err();
        let has_nul = packet.contains(&0);
        let utf16_bom = packet.starts_with(&[0xFF, 0xFE]) || packet.starts_with(&[0xFE, 0xFF]);
        if invalid_utf8 || has_nul || utf16_bom {
            findings.push(Finding {
                check: "pdfa-xmp-encoding",
                clause: metadata_clause(part),
                detail: format!(
                    "metadata stream object {number} is not UTF-8 encoded, which {} requires for the XMP packet",
                    label(part)
                ),
            });
        }
    }
    findings
}

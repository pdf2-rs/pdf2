//! PDF/A metadata-stream clauses: the catalog `/Metadata` stream dictionary and
//! XMP packet header (`pdfa-metadata-stream`), plus PDF/A-4's `pdfaid:rev`
//! requirement and `pdfaid:conformance` prohibition (`pdfa-xmp`).

use pdf2::{Document, Object};

use crate::validate::Finding;

const MAX_XMP_HEADER: usize = 4096;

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
    match part {
        b"1" => "6.7.2",
        b"2" | b"3" => "6.6.2.1",
        _ => "6.7.2.1",
    }
}

fn xmp_header_clause(part: &[u8]) -> &'static str {
    match part {
        b"1" => "6.7.5",
        b"2" | b"3" => "6.6.2.1",
        _ => "6.7.2.1",
    }
}

/// Run the metadata-stream (all parts) and PDF/A-4 XMP identification rules.
pub(crate) fn metadata_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let mut findings = metadata_stream_rules(document, part);
    if part == b"4" {
        findings.extend(pdfa4_xmp_rules(document));
    }
    findings
}

fn metadata_stream_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let Ok(catalog) = document.catalog_dict() else {
        return Vec::new();
    };
    let Some(metadata) = catalog.get(b"Metadata") else {
        return Vec::new(); // `pdfa_identification` reports a missing packet
    };
    let clause = metadata_clause(part);
    let Some(Object::Stream(stream)) = resolve(document, metadata) else {
        return vec![Finding {
            check: "pdfa-metadata-stream",
            clause,
            detail: "the catalog /Metadata entry is not a stream".into(),
        }];
    };
    let mut findings = Vec::new();
    let dict = stream.dict();
    let kind = dict
        .get(b"Type")
        .and_then(|value| resolve_name(document, value));
    let subtype = dict
        .get(b"Subtype")
        .and_then(|value| resolve_name(document, value));
    if kind.as_deref() != Some(b"Metadata") || subtype.as_deref() != Some(b"XML") {
        findings.push(Finding {
            check: "pdfa-metadata-stream",
            clause,
            detail: format!(
                "the metadata stream dictionary has /Type {:?} and /Subtype {:?}; PDF/A requires /Type /Metadata and /Subtype /XML",
                kind.as_deref().map(String::from_utf8_lossy),
                subtype.as_deref().map(String::from_utf8_lossy)
            ),
        });
    }
    if part == b"1" && dict.contains_key(b"Filter") {
        findings.push(Finding {
            check: "pdfa-metadata-stream",
            clause: "6.7.2",
            detail: "the metadata stream carries a /Filter; PDF/A-1 requires the XMP stream uncompressed".into(),
        });
    }
    match document.metadata() {
        Ok(Some(packet)) => {
            let header_clause = xmp_header_clause(part);
            for attribute in [&b"bytes"[..], b"encoding"] {
                if xmp_header_has_attribute(&packet, attribute) {
                    findings.push(Finding {
                        check: "pdfa-metadata-stream",
                        clause: header_clause,
                        detail: format!(
                            "the XMP packet header uses the `{}` attribute, which PDF/A forbids",
                            String::from_utf8_lossy(attribute)
                        ),
                    });
                }
            }
        }
        Ok(None) => {}
        Err(error) => findings.push(Finding {
            check: "pdfa-metadata-stream",
            clause,
            detail: format!("the metadata stream cannot be decoded: {error}"),
        }),
    }
    findings
}

/// Whether the `<?xpacket ... ?>` header carries attribute `name` followed by
/// `=`. The scan is bounded to the first [`MAX_XMP_HEADER`] bytes of the header.
fn xmp_header_has_attribute(packet: &[u8], name: &[u8]) -> bool {
    let Some(start) = find_subsequence(packet, b"<?xpacket") else {
        return false;
    };
    let rest = &packet[start + b"<?xpacket".len()..];
    let bounded = &rest[..rest.len().min(MAX_XMP_HEADER)];
    let Some(end) = find_subsequence(bounded, b"?>") else {
        return false;
    };
    let header = &bounded[..end];
    let mut index = 0;
    while index < header.len() {
        let Some(offset) = find_subsequence(&header[index..], name) else {
            break;
        };
        let at = index + offset;
        let before_ok = at == 0 || header[at - 1].is_ascii_whitespace();
        let mut after = at + name.len();
        while after < header.len() && header[after].is_ascii_whitespace() {
            after += 1;
        }
        if before_ok && header.get(after) == Some(&b'=') {
            return true;
        }
        index = at + name.len();
    }
    false
}

fn find_subsequence(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn pdfa4_xmp_rules(document: &Document) -> Vec<Finding> {
    let Ok(Some(packet)) = document.metadata() else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    if !crate::validate::xmp_marker(&packet, b"pdfaid:rev", b"2020") {
        findings.push(Finding {
            check: "pdfa-xmp",
            clause: "6.7.3",
            detail: "the PDF/A-4 XMP packet does not declare `pdfaid:rev` 2020".into(),
        });
    }
    if xmp_has_property(&packet, b"pdfaid:conformance") {
        findings.push(Finding {
            check: "pdfa-xmp",
            clause: "6.7.3",
            detail: "base PDF/A-4 must not declare `pdfaid:conformance` (only 4e and 4f do)".into(),
        });
    }
    if !packet
        .windows(b"http://www.aiim.org/pdfa/ns/id/".len())
        .any(|window| window == b"http://www.aiim.org/pdfa/ns/id/")
    {
        findings.push(Finding {
            check: "pdfa-xmp",
            clause: "6.7.3",
            detail: "the PDF/A-4 XMP packet does not declare the PDF/A Identification namespace http://www.aiim.org/pdfa/ns/id/".into(),
        });
    }
    findings
}

/// Whether `packet` names property `name` in either an element `<name ...>` or
/// an attribute `name=`, with a name boundary before it.
fn xmp_has_property(packet: &[u8], name: &[u8]) -> bool {
    if name.is_empty() || packet.len() < name.len() {
        return false;
    }
    let mut index = 0;
    while index + name.len() <= packet.len() {
        if &packet[index..index + name.len()] == name {
            let before_ok = index == 0 || !is_name_byte(packet[index - 1]);
            let after = index + name.len();
            let next = packet.get(after).copied().unwrap_or(b' ');
            let after_ok = matches!(next, b'>' | b'/' | b'=' | b' ');
            if before_ok && after_ok {
                if next == b'=' {
                    return true;
                }
                if next == b'>' || next == b'/' {
                    return true;
                }
                let mut scan = after;
                while scan < packet.len() && packet[scan].is_ascii_whitespace() {
                    scan += 1;
                }
                if matches!(packet.get(scan), Some(b'=' | b'>' | b'/')) {
                    return true;
                }
            }
        }
        index += 1;
    }
    false
}

fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b':' | b'_' | b'-' | b'.')
}

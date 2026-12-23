//! PDF/A XMP identification-schema clauses (ISO 19005-1 §6.7.11; ISO
//! 19005-2/3 §6.6.4; ISO 19005-4 §6.7.3).
//!
//! The PDF/A Identification namespace `http://www.aiim.org/pdfa/ns/id/` shall
//! be bound to the `pdfaid` prefix. The core identification check reads the
//! `pdfaid:part` and `pdfaid:conformance` markers; this check verifies that
//! those markers are in the required namespace and prefix rather than a
//! look-alike namespace or another prefix.

use pdf2::Document;

use crate::validate::Finding;

const PDFA_NAMESPACE: &[u8] = b"http://www.aiim.org/pdfa/ns/id/";

fn clause(part: &[u8]) -> &'static str {
    match part {
        b"1" => "6.7.11",
        b"2" | b"3" => "6.6.4",
        _ => "6.7.3",
    }
}

fn label(part: &[u8]) -> &'static str {
    match part {
        b"1" => "PDF/A-1",
        b"2" => "PDF/A-2",
        b"3" => "PDF/A-3",
        _ => "PDF/A-4",
    }
}

/// A namespace declaration `xmlns:<prefix>="<uri>"` found in an XMP packet.
struct Binding {
    prefix: Vec<u8>,
    uri: Vec<u8>,
}

/// Collect the `xmlns:prefix="uri"` declarations in an XMP packet.
///
/// This is a bounded byte scan for XML namespace declarations, not an XML
/// parser: the packet is already bounded by the library reader, and only the
/// identification namespace bindings are needed.
fn namespace_bindings(packet: &[u8]) -> Vec<Binding> {
    let mut bindings = Vec::new();
    let mut index = 0_usize;
    while index + 6 <= packet.len() {
        if &packet[index..index + 6] != b"xmlns:" {
            index += 1;
            continue;
        }
        if index > 0 {
            let previous = packet[index - 1];
            if previous.is_ascii_alphanumeric() || matches!(previous, b'_' | b'-' | b'.' | b':') {
                index += 1;
                continue;
            }
        }
        let mut cursor = index + 6;
        let prefix_start = cursor;
        while cursor < packet.len()
            && (packet[cursor].is_ascii_alphanumeric()
                || matches!(packet[cursor], b'_' | b'-' | b'.'))
        {
            cursor += 1;
        }
        if cursor == prefix_start {
            index += 6;
            continue;
        }
        let prefix = packet[prefix_start..cursor].to_vec();
        while cursor < packet.len() && packet[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if packet.get(cursor) != Some(&b'=') {
            index = cursor.max(index + 6);
            continue;
        }
        cursor += 1;
        while cursor < packet.len() && packet[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        let quote = match packet.get(cursor) {
            Some(&quote @ (b'\'' | b'"')) => quote,
            _ => {
                index = cursor.max(index + 6);
                continue;
            }
        };
        cursor += 1;
        let uri_start = cursor;
        while cursor < packet.len() && packet[cursor] != quote {
            cursor += 1;
        }
        if cursor >= packet.len() {
            break;
        }
        let uri = packet[uri_start..cursor].to_vec();
        bindings.push(Binding { prefix, uri });
        index = cursor + 1;
    }
    bindings
}

/// Run the identification-schema clause for the PDF/A part named by `part`.
pub(crate) fn identification_schema_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let Ok(Some(packet)) = document.metadata() else {
        return Vec::new();
    };
    let bindings = namespace_bindings(&packet);
    let clause = clause(part);
    let mut findings = Vec::new();
    let correct: Vec<&Binding> = bindings
        .iter()
        .filter(|binding| binding.uri == PDFA_NAMESPACE)
        .collect();
    let pdfaid = bindings.iter().find(|binding| binding.prefix == b"pdfaid");
    let uses_identification =
        panel_has_property(&packet, b"part") || panel_has_property(&packet, b"conformance");
    if pdfaid.is_none() {
        if let Some(other) = correct.first()
            && other.prefix != b"pdfaid"
        {
            findings.push(Finding {
                check: "pdfa-identification-schema",
                clause,
                detail: format!(
                    "the {} XMP packet binds the PDF/A Identification namespace to prefix `{}` rather than `pdfaid`",
                    label(part),
                    String::from_utf8_lossy(&other.prefix)
                ),
            });
        } else if uses_identification {
            findings.push(Finding {
                check: "pdfa-identification-schema",
                clause,
                detail: format!(
                    "the {} XMP packet does not declare the `pdfaid` prefix for the PDF/A Identification namespace",
                    label(part)
                ),
            });
        }
    } else if let Some(binding) = pdfaid
        && binding.uri != PDFA_NAMESPACE
        && (uses_identification || !binding.uri.is_empty())
    {
        findings.push(Finding {
            check: "pdfa-identification-schema",
            clause,
            detail: format!(
                "the {} XMP packet binds prefix `pdfaid` to namespace `{}` instead of http://www.aiim.org/pdfa/ns/id/",
                label(part),
                String::from_utf8_lossy(&binding.uri)
            ),
        });
    }
    if correct.is_empty()
        && !bindings.is_empty()
        && uses_identification
        && pdfaid.is_none()
        && !findings
            .iter()
            .any(|finding| finding.detail.contains("does not declare"))
    {
        findings.push(Finding {
            check: "pdfa-identification-schema",
            clause,
            detail: format!(
                "the {} XMP packet does not declare the PDF/A Identification namespace http://www.aiim.org/pdfa/ns/id/",
                label(part)
            ),
        });
    }
    findings
}

/// Whether the packet mentions a PDF/A identification property (with any
/// prefix) so a missing `pdfaid` binding is only reported on packets that try
/// to identify themselves rather than on unrelated metadata.
fn panel_has_property(packet: &[u8], name: &[u8]) -> bool {
    let mut needle = b":".to_vec();
    needle.extend_from_slice(name);
    let mut cursor = 0;
    while let Some(found) = packet[cursor..]
        .windows(needle.len())
        .position(|window| window == needle)
    {
        let start = cursor + found;
        let after = start + needle.len();
        let boundary = packet.get(after).is_none_or(|byte| !is_name_byte(*byte));
        if start > 0 && boundary {
            return true;
        }
        cursor = after;
    }
    false
}

fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.')
}

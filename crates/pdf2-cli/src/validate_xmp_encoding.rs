//! PDF/A XMP metadata-stream encoding (ISO 19005-2/3 §6.6.2.1, ISO 19005-4
//! §6.7.2.1): every metadata stream's XMP packet shall be UTF-8.
//!
//! The shared bounded walk reports truncation explicitly. Decode failures are
//! left to the syntax rule, which reports the underlying bounded-decode error.

use pdf2::Document;

use crate::validate::Finding;
use crate::validate_xmp::{metadata_walk, stream};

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

/// Run the XMP UTF-8 encoding clause for the PDF/A part named by `part`.
pub(crate) fn xmp_encoding_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    if part == b"1" {
        return Vec::new();
    }
    let walk = metadata_walk(document);
    let mut findings = walk.findings("pdfa-xmp-encoding", metadata_clause(part));
    for number in walk.numbers {
        let Some(stream) = stream(document, number) else {
            continue;
        };
        let Ok(packet) = crate::validate_xmp_packet::decode(document, &stream) else {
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

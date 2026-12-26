//! PDF/A XMP identification-schema clauses (ISO 19005-1 §6.7.11; ISO
//! 19005-2/3 §6.6.4; ISO 19005-4 §6.7.3).
//!
//! The PDF/A Identification namespace `http://www.aiim.org/pdfa/ns/id/` shall
//! be bound to the `pdfaid` prefix. Only actual top-level identification
//! properties are inspected: unused declarations and nested struct fields do
//! not satisfy or trigger this clause.

use pdf2::Document;

use crate::validate::Finding;
use crate::validate_xmp_packet::PDFA_ID;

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

fn prefix(name: &str) -> &str {
    name.split_once(':').map_or("", |(prefix, _)| prefix)
}

/// Run the identification-schema clause for the PDF/A part named by `part`.
pub(crate) fn identification_schema_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let Ok(Some(packet)) = document.metadata() else {
        return Vec::new();
    };
    let Some(xml) = crate::validate_xmp_packet::parse(&packet) else {
        return Vec::new(); // the syntax rule owns malformed packets
    };
    let clause = clause(part);
    let mut findings = Vec::new();
    let mut prefix_reported = false;
    let mut namespace_reported = false;
    for property in crate::validate_xmp_packet::identification_properties(&xml) {
        let lexical_prefix = prefix(property.name());
        if property.namespace() != Some(PDFA_ID) {
            if !namespace_reported {
                findings.push(Finding {
                    check: "pdfa-identification-schema",
                    clause,
                    detail: format!(
                        "the {} XMP packet binds prefix `{}` to namespace `{}` instead of http://www.aiim.org/pdfa/ns/id/",
                        label(part),
                        lexical_prefix,
                        property.namespace().unwrap_or_default()
                    ),
                });
                namespace_reported = true;
            }
            continue;
        }
        if lexical_prefix != "pdfaid" && !prefix_reported {
            findings.push(Finding {
                check: "pdfa-identification-schema",
                clause,
                detail: format!(
                    "the {} XMP packet binds the PDF/A Identification namespace to prefix `{}` rather than `pdfaid`",
                    label(part),
                    lexical_prefix
                ),
            });
            prefix_reported = true;
        }
    }
    findings
}

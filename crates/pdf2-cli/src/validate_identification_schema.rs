//! PDF/A XMP identification-schema clauses (ISO 19005-1 §6.7.11; ISO
//! 19005-2/3 §6.6.4; ISO 19005-4 §6.7.3).
//!
//! The PDF/A Identification namespace `http://www.aiim.org/pdfa/ns/id/` shall
//! be bound to the `pdfaid` prefix. Parsed expanded names and decoded namespace
//! declarations are used, so comments, CDATA and attribute-looking text cannot
//! manufacture a binding or identification property.

use pdf2::Document;
use pdf2::xmp_xml::{Document as XmlDocument, Element, Node};

use crate::validate::Finding;
use crate::validate_xmp_packet::{NamespaceBinding, PDFA_ID};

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

fn identification_name(name: &str, namespace: Option<&str>, local: &str) -> bool {
    matches!(local, "part" | "conformance" | "rev")
        && (namespace == Some(PDFA_ID) || prefix(name) == "pdfaid")
}

fn uses_identification(xml: &XmlDocument<'_>) -> bool {
    fn walk(element: &Element<'_>) -> bool {
        if identification_name(element.name(), element.namespace(), element.local_name()) {
            return true;
        }
        if element.attributes().iter().any(|attribute| {
            identification_name(
                attribute.name(),
                attribute.namespace(),
                attribute.local_name(),
            )
        }) {
            return true;
        }
        element.children().iter().any(|node| match node {
            Node::Element(child) => walk(child),
            Node::Text(_) | Node::CData(_) => false,
        })
    }
    walk(xml.root())
}

/// Run the identification-schema clause for the PDF/A part named by `part`.
pub(crate) fn identification_schema_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let Ok(Some(packet)) = document.metadata() else {
        return Vec::new();
    };
    let Some(xml) = crate::validate_xmp_packet::parse(&packet) else {
        return Vec::new(); // the syntax rule owns malformed packets
    };
    let bindings = crate::validate_xmp_packet::namespace_bindings(&xml);
    let clause = clause(part);
    let mut findings = Vec::new();
    let correct: Vec<&NamespaceBinding> = bindings
        .iter()
        .filter(|binding| binding.uri == PDFA_ID)
        .collect();
    let pdfaid = bindings.iter().find(|binding| binding.prefix == "pdfaid");
    let uses_identification = uses_identification(&xml);
    if pdfaid.is_none() {
        if let Some(other) = correct.first()
            && other.prefix != "pdfaid"
        {
            findings.push(Finding {
                check: "pdfa-identification-schema",
                clause,
                detail: format!(
                    "the {} XMP packet binds the PDF/A Identification namespace to prefix `{}` rather than `pdfaid`",
                    label(part),
                    other.prefix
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
        && binding.uri != PDFA_ID
        && (uses_identification || !binding.uri.is_empty())
    {
        findings.push(Finding {
            check: "pdfa-identification-schema",
            clause,
            detail: format!(
                "the {} XMP packet binds prefix `pdfaid` to namespace `{}` instead of http://www.aiim.org/pdfa/ns/id/",
                label(part),
                binding.uri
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

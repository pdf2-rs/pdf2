//! Shared bounded decode and namespace-aware reads for PDF/A XMP rules.

use pdf2::xmp_xml::{Document as XmlDocument, Property, properties, property_values};
use pdf2::{Document, Stream};

pub(crate) const PDFA_ID: &str = "http://www.aiim.org/pdfa/ns/id/";

pub(crate) fn decode(document: &Document, stream: &Stream) -> pdf2::Result<Vec<u8>> {
    document.decode_stream_with_limit(stream, pdf2::metadata::MAX_XMP_BYTES)
}

pub(crate) fn parse(packet: &[u8]) -> Option<XmlDocument<'_>> {
    pdf2::xmp_xml::parse(packet).ok()
}

pub(crate) fn marker(xml: &XmlDocument<'_>, local: &str, expected: &[u8]) -> bool {
    property_values(xml, PDFA_ID, local)
        .iter()
        .any(|value| value.as_bytes().eq_ignore_ascii_case(expected))
}

fn prefix(name: &str) -> &str {
    name.split_once(':').map_or("", |(prefix, _)| prefix)
}

/// Actual top-level identification properties, including damaged namespace or
/// prefix forms for diagnosis. Unused declarations and nested fields are absent.
pub(crate) fn identification_properties<'a, 'xml>(
    xml: &'a XmlDocument<'xml>,
) -> Vec<Property<'a, 'xml>> {
    properties(xml)
        .into_iter()
        .filter(|property| {
            let property = *property;
            matches!(property.local_name(), "part" | "conformance" | "rev")
                && (property.namespace() == Some(PDFA_ID) || prefix(property.name()) == "pdfaid")
        })
        .collect()
}

//! Shared bounded decode and namespace-aware reads for PDF/A XMP rules.

use pdf2::xmp_xml::{Document as XmlDocument, Element, Node, property_values};
use pdf2::{Document, Stream};

pub(crate) const PDFA_ID: &str = "http://www.aiim.org/pdfa/ns/id/";
const XMLNS: &str = "http://www.w3.org/2000/xmlns/";

pub(crate) struct NamespaceBinding {
    pub(crate) prefix: String,
    pub(crate) uri: String,
}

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

pub(crate) fn namespace_bindings(xml: &XmlDocument<'_>) -> Vec<NamespaceBinding> {
    fn walk(element: &Element<'_>, output: &mut Vec<NamespaceBinding>) {
        for attribute in element.attributes() {
            if attribute.namespace() != Some(XMLNS) {
                continue;
            }
            let prefix = if attribute.name() == "xmlns" {
                ""
            } else if let Some(prefix) = attribute.name().strip_prefix("xmlns:") {
                prefix
            } else {
                continue;
            };
            output.push(NamespaceBinding {
                prefix: prefix.to_owned(),
                uri: attribute.value().to_owned(),
            });
        }
        for node in element.children() {
            if let Node::Element(child) = node {
                walk(child, output);
            }
        }
    }

    let mut output = Vec::new();
    walk(xml.root(), &mut output);
    output
}

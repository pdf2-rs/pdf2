//! Shared PDF/A XMP syntax, metadata-stream and extension-schema checks.
//!
//! Every metadata stream is visited through a bounded object walk. Limit
//! exhaustion is a finding, not a silent omission, and the catalog packet is
//! reserved before the secondary-stream budget is filled.

use pdf2::xmp_xml::{Document as XmlDocument, Element, Node};
use pdf2::{Dictionary, Document, Object, XrefEntry};

use crate::validate::Finding;

const MAX_METADATA_OBJECTS: usize = 65_536;
pub(crate) const MAX_METADATA_STREAMS: usize = 256;
const XMP_META: &str = "adobe:ns:meta/";
const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";

fn resolve_name(document: &Document, object: &Object) -> Option<Vec<u8>> {
    match object {
        Object::Name(name) => Some(name.clone()),
        Object::Reference(id) => match document.get_object(*id).ok()? {
            Object::Name(name) => Some(name),
            _ => None,
        },
        _ => None,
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

enum WalkLimit {
    Objects { scanned: usize, limit: usize },
    Streams { limit: usize },
}

pub(crate) struct MetadataWalk {
    pub(crate) numbers: Vec<u32>,
    limit: Option<WalkLimit>,
}

impl MetadataWalk {
    pub(crate) fn findings(&self, check: &'static str, clause: &'static str) -> Vec<Finding> {
        let detail = match &self.limit {
            Some(WalkLimit::Objects { scanned, limit }) => format!(
                "metadata walk stopped after {scanned} live objects at the {limit} object limit; later metadata streams were not validated"
            ),
            Some(WalkLimit::Streams { limit }) => format!(
                "metadata walk reached the {limit} metadata-stream limit; additional streams were not validated and the catalog packet was retained when present"
            ),
            None => return Vec::new(),
        };
        vec![Finding {
            check,
            clause,
            detail,
        }]
    }
}

/// Collect metadata streams, reserving one slot for the catalog packet. The
/// returned limit describes any work not visited; it is never silently dropped.
pub(crate) fn metadata_walk(document: &Document) -> MetadataWalk {
    let catalog_number = document.catalog_dict().ok().and_then(|catalog| {
        catalog.get(b"Metadata").and_then(|object| match object {
            Object::Reference(id) => Some(id.number),
            _ => None,
        })
    });
    let limit = document.object_limit().min(MAX_METADATA_OBJECTS);
    let secondary_limit = MAX_METADATA_STREAMS - usize::from(catalog_number.is_some());
    let mut numbers = Vec::new();
    let mut scanned = 0_usize;
    let mut walk_limit = None;
    for (number, entry) in document.xref() {
        if *number == 0 || matches!(entry, XrefEntry::Free { .. }) {
            continue;
        }
        if scanned >= limit {
            walk_limit = Some(WalkLimit::Objects { scanned, limit });
            break;
        }
        scanned += 1;
        if catalog_number == Some(*number) {
            continue;
        }
        let Ok(Object::Stream(stream)) = document.get_object_by_number(*number) else {
            continue;
        };
        if !is_metadata_stream(document, stream.dict()) {
            continue;
        }
        if numbers.len() >= secondary_limit {
            walk_limit = Some(WalkLimit::Streams {
                limit: MAX_METADATA_STREAMS,
            });
            break;
        }
        numbers.push(*number);
    }
    if let Some(number) = catalog_number {
        numbers.push(number);
    }
    numbers.sort_unstable();
    MetadataWalk {
        numbers,
        limit: walk_limit,
    }
}

pub(crate) fn stream(document: &Document, number: u32) -> Option<pdf2::Stream> {
    match document.get_object_by_number(number).ok()? {
        Object::Stream(stream) => Some(stream),
        _ => None,
    }
}

pub(crate) fn syntax_clause(part: &[u8]) -> &'static str {
    match part {
        b"1" => "6.7.9-1",
        b"2" | b"3" => "6.6.2.1-4",
        _ => "6.7.2.1-4",
    }
}

fn xml_whitespace(text: &str) -> bool {
    text.chars()
        .all(|character| matches!(character, ' ' | '\t' | '\r' | '\n'))
}

fn container_text(element: &Element<'_>) -> bool {
    element.children().iter().any(|node| match node {
        Node::Text(text) | Node::CData(text) => !xml_whitespace(text),
        Node::Element(_) => false,
    })
}

/// Implemented XMP package scope: an `x:xmpmeta` expanded name, exactly one
/// `rdf:RDF` child, and no non-whitespace character data at either container
/// level. This is deliberately not a claim of complete RDF/schema conformance.
fn serialization_error(xml: &XmlDocument<'_>) -> Option<String> {
    let root = xml.root();
    if root.namespace() != Some(XMP_META) || root.local_name() != "xmpmeta" {
        return Some(format!(
            "document element {:?} is not x:xmpmeta in {XMP_META}",
            root.name()
        ));
    }
    if container_text(root) {
        return Some("x:xmpmeta contains non-whitespace character data".into());
    }
    let children: Vec<_> = root
        .children()
        .iter()
        .filter_map(|node| match node {
            Node::Element(element) => Some(element),
            Node::Text(_) | Node::CData(_) => None,
        })
        .collect();
    if children.len() != 1
        || children[0].namespace() != Some(RDF)
        || children[0].local_name() != "RDF"
    {
        return Some("x:xmpmeta must contain exactly one rdf:RDF element".into());
    }
    if container_text(children[0]) {
        return Some("rdf:RDF contains non-whitespace character data".into());
    }
    None
}

fn syntax_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let walk = metadata_walk(document);
    let mut findings = walk.findings("pdfa-xmp-syntax", syntax_clause(part));
    for number in walk.numbers {
        let Some(stream) = stream(document, number) else {
            findings.push(Finding {
                check: "pdfa-xmp-syntax",
                clause: syntax_clause(part),
                detail: format!("metadata stream object {number} cannot be read as a stream"),
            });
            continue;
        };
        let result = crate::validate_xmp_packet::decode(document, &stream)
            .map_err(|error| error.to_string())
            .and_then(|packet| {
                let xml = pdf2::xmp_xml::parse(&packet).map_err(|error| error.to_string())?;
                serialization_error(&xml).map_or(Ok(()), Err)
            });
        if let Err(error) = result {
            findings.push(Finding {
                check: "pdfa-xmp-syntax",
                clause: syntax_clause(part),
                detail: format!(
                    "metadata stream object {number} is not well-formed XMP/RDF within the 1 MiB decoded limit: {error}"
                ),
            });
        }
    }
    findings
}

fn pdfa1_filter_rules(document: &Document) -> Vec<Finding> {
    let walk = metadata_walk(document);
    let mut findings = walk.findings("pdfa-metadata-stream", "6.7.2-2");
    for number in walk.numbers {
        let Some(stream) = stream(document, number) else {
            continue;
        };
        if stream.dict().contains_key(b"Filter") {
            findings.push(Finding {
                check: "pdfa-metadata-stream",
                clause: "6.7.2-2",
                detail: format!(
                    "metadata stream object {number} carries a /Filter; PDF/A-1 requires every metadata stream to be uncompressed"
                ),
            });
        }
    }
    findings
}

/// Run XMP rules for one PDF/A part. PDF/A-4 deliberately receives syntax only;
/// it has no PDF/A extension-schema container clause.
pub(crate) fn xmp_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let mut findings = syntax_rules(document, part);
    if part == b"1" {
        findings.extend(pdfa1_filter_rules(document));
    }
    if part != b"4" {
        findings.extend(extension::extension_rules(document, part));
    }
    findings
}

#[path = "validate_xmp_extension.rs"]
mod extension;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn object_limit_is_explicit_and_cannot_drop_the_catalog() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/pdfa2b-clean-xmp-syntax.pdf");
        let document =
            Document::open(std::fs::read(path).expect("read fixture")).expect("open fixture");
        document.set_object_limit(1);
        let walk = metadata_walk(&document);
        assert_eq!(walk.numbers, vec![7]);
        let findings = walk.findings("pdfa-xmp-syntax", "6.6.2.1-4");
        assert_eq!(findings.len(), 1);
        assert!(findings[0].detail.contains("object limit"));
    }
}

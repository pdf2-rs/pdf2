//! Shared PDF/A XMP syntax, metadata-stream and extension-schema checks.
//!
//! Every metadata stream is visited through the document's bounded object
//! table. XML parsing is the library's bounded `xmp_xml` read model, so the
//! editor and validator accept and reject the same packet syntax.

use pdf2::{Dictionary, Document, Object, XrefEntry};

use crate::validate::Finding;

const MAX_METADATA_OBJECTS: usize = 65_536;
const MAX_METADATA_STREAMS: usize = 256;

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

/// Object numbers of all metadata streams, including the catalog packet even
/// when its dictionary is damaged enough that the type-based walk misses it.
fn metadata_stream_numbers(document: &Document) -> Vec<u32> {
    let limit = document.object_limit().min(MAX_METADATA_OBJECTS);
    let mut numbers = Vec::new();
    let mut scanned = 0_usize;
    for (number, entry) in document.xref() {
        if *number == 0 || matches!(entry, XrefEntry::Free { .. }) {
            continue;
        }
        if scanned >= limit || numbers.len() >= MAX_METADATA_STREAMS {
            break;
        }
        scanned += 1;
        let Ok(Object::Stream(stream)) = document.get_object_by_number(*number) else {
            continue;
        };
        if is_metadata_stream(document, stream.dict()) {
            numbers.push(*number);
        }
    }
    if let Ok(catalog) = document.catalog_dict()
        && let Some(Object::Reference(id)) = catalog.get(b"Metadata")
        && !numbers.contains(&id.number)
        && numbers.len() < MAX_METADATA_STREAMS
    {
        numbers.push(id.number);
    }
    numbers.sort_unstable();
    numbers
}

fn stream(document: &Document, number: u32) -> Option<pdf2::Stream> {
    match document.get_object_by_number(number).ok()? {
        Object::Stream(stream) => Some(stream),
        _ => None,
    }
}

fn syntax_clause(part: &[u8]) -> &'static str {
    match part {
        b"1" => "6.7.9-1",
        b"2" | b"3" => "6.6.2.1-4",
        _ => "6.7.2.1-4",
    }
}

fn syntax_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for number in metadata_stream_numbers(document) {
        let Some(stream) = stream(document, number) else {
            continue;
        };
        let result = document
            .decode_stream(&stream)
            .map_err(|error| error.to_string())
            .and_then(|packet| {
                pdf2::xmp_xml::parse(&packet)
                    .map(|_| ())
                    .map_err(|error| error.to_string())
            });
        if let Err(error) = result {
            findings.push(Finding {
                check: "pdfa-xmp-syntax",
                clause: syntax_clause(part),
                detail: format!(
                    "metadata stream object {number} is not well-formed XMP XML: {error}"
                ),
            });
        }
    }
    findings
}

fn pdfa1_filter_rules(document: &Document) -> Vec<Finding> {
    let mut findings = Vec::new();
    for number in metadata_stream_numbers(document) {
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

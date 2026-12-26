//! Bounded preservation of unmodelled XMP properties during structured edits.
//!
//! The existing packet is kept as XML source, not rebuilt through a schema. Only
//! modeled properties that are direct children or attributes of `rdf:Description`
//! are removed; a fresh canonical description carries their replacement values.
//! Everything else is copied byte-for-byte. DTDs, invalid UTF-8, excessive
//! nesting and malformed XML are refused rather than risking data loss.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::error::{Error, Result};
use crate::metadata::{self, MAX_XMP_BYTES, MetadataExtras, MetadataFields};
use crate::xmp_xml::{self, Element, Node};

/// Replace modeled values while retaining all other source markup.
pub(crate) fn render(
    fields: &MetadataFields,
    extras: &MetadataExtras,
    existing: &[u8],
) -> Result<Vec<u8>> {
    if existing.len() > MAX_XMP_BYTES {
        return Err(Error::TooMany {
            what: "XMP metadata bytes",
            limit: MAX_XMP_BYTES,
        });
    }
    let text = core::str::from_utf8(existing).map_err(|_| malformed())?;
    let (part, conformance) = metadata::pdfa_identification(existing);
    let canonical = metadata::render(fields, extras, part.as_deref(), conformance.as_deref())?;
    let canonical = core::str::from_utf8(&canonical).map_err(|_| malformed())?;
    let description = canonical_description(canonical)?;
    let edits = preservation_edits(text, description)?;
    let output = apply(text, edits)?;
    if output.len() > MAX_XMP_BYTES {
        return Err(Error::TooMany {
            what: "XMP metadata bytes",
            limit: MAX_XMP_BYTES,
        });
    }
    Ok(output)
}

fn malformed() -> Error {
    Error::malformed("XMP XML")
}

fn canonical_description(packet: &str) -> Result<&str> {
    let start = packet.find("<rdf:Description").ok_or_else(malformed)?;
    let close = "</rdf:Description>";
    let end = packet[start..]
        .find(close)
        .map(|offset| start + offset + close.len())
        .ok_or_else(malformed)?;
    Ok(&packet[start..end])
}

struct Edit {
    start: usize,
    end: usize,
    replacement: Option<String>,
}

impl Edit {
    fn remove(start: usize, end: usize) -> Self {
        Self {
            start,
            end,
            replacement: None,
        }
    }

    fn insert(at: usize, replacement: String) -> Self {
        Self {
            start: at,
            end: at,
            replacement: Some(replacement),
        }
    }
}

fn preservation_edits(text: &str, canonical: &str) -> Result<Vec<Edit>> {
    let document = xmp_xml::parse_for_preservation(text.as_bytes())?;
    let mut edits = Vec::new();
    let mut inserted = false;
    walk(
        document.root(),
        None,
        false,
        canonical,
        &mut inserted,
        &mut edits,
    );
    if !inserted {
        return Err(malformed());
    }
    Ok(edits)
}

fn walk(
    element: &Element<'_>,
    parent: Option<&Element<'_>>,
    hidden: bool,
    canonical: &str,
    inserted: &mut bool,
    edits: &mut Vec<Edit>,
) {
    let description_parent = parent.is_some_and(|parent| parent.name() == "rdf:Description");
    let remove = !hidden && description_parent && modeled(element.name());
    if !hidden && element.name() == "rdf:Description" {
        for attribute in element.attributes() {
            if modeled(attribute.name()) {
                edits.push(Edit::remove(attribute.start(), attribute.end()));
            }
        }
    }
    if !hidden && element.name() == "rdf:RDF" && !*inserted {
        if let Some(slash) = element.slash() {
            edits.push(Edit {
                start: slash,
                end: element.open_end(),
                replacement: Some(format!(">{canonical}</rdf:RDF>\n")),
            });
        } else {
            edits.push(Edit::insert(element.open_end(), format!("{canonical}\n")));
        }
        *inserted = true;
    }
    if remove {
        edits.push(Edit::remove(element.start(), element.end()));
        return;
    }
    for child in element.children() {
        if let Node::Element(child) = child {
            walk(child, Some(element), hidden, canonical, inserted, edits);
        }
    }
}

fn modeled(name: &str) -> bool {
    matches!(
        name,
        "dc:title"
            | "dc:creator"
            | "dc:description"
            | "dc:subject"
            | "dc:language"
            | "pdf:Producer"
            | "xmp:CreateDate"
            | "xmp:ModifyDate"
            | "pdfaid:part"
            | "pdfaid:conformance"
    )
}

fn apply(text: &str, mut edits: Vec<Edit>) -> Result<Vec<u8>> {
    edits.sort_by_key(|edit| edit.start);
    let bytes = text.as_bytes();
    let mut output = Vec::with_capacity(bytes.len());
    let mut cursor = 0;
    for edit in edits {
        if edit.start < cursor || edit.end < edit.start || edit.end > bytes.len() {
            return Err(malformed());
        }
        output.extend_from_slice(&bytes[cursor..edit.start]);
        if let Some(replacement) = &edit.replacement {
            output.extend_from_slice(replacement.as_bytes());
        }
        cursor = edit.end;
    }
    output.extend_from_slice(&bytes[cursor..]);
    Ok(output)
}

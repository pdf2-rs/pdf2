//! PDF/A file-structure clauses beyond the header and trailer: stream
//! dictionaries/filters (`pdfa-stream`) and optional content configuration
//! (`pdfa-optional-content`).
//!
//! The stream walk is bounded by the document's object limit and a fixed cap;
//! filter chains are capped; optional-content configuration arrays are capped
//! and resolved through the document's own object cache.

use pdf2::{Dictionary, Document, Object, XrefEntry};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_XREF_OBJECTS: usize = 65_536;
const MAX_FILTER_ENTRIES: usize = 64;
const MAX_CONFIG_ENTRIES: usize = 4096;

fn resolve(document: &Document, object: &Object) -> Option<Object> {
    match object {
        Object::Reference(id) => document.get_object(*id).ok(),
        other => Some(other.clone()),
    }
}

fn resolve_dict(document: &Document, object: &Object) -> Option<Dictionary> {
    match resolve(document, object)? {
        Object::Dictionary(dict) => Some(dict),
        _ => None,
    }
}

fn resolve_name(document: &Document, object: &Object) -> Option<Vec<u8>> {
    match resolve(document, object)? {
        Object::Name(name) => Some(name),
        _ => None,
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

/// Run the stream and optional-content clauses for the PDF/A part named by
/// `part` (`b"1"`, `b"2"`, `b"3"` or `b"4"`).
pub(crate) fn structure_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let mut findings = stream_rules(document, part);
    findings.extend(optional_content_rules(document, part));
    findings
}

/// Standard ISO 32000 filter names (including short aliases).
const STANDARD_FILTERS: &[&[u8]] = &[
    b"ASCIIHexDecode",
    b"AHx",
    b"ASCII85Decode",
    b"A85",
    b"LZWDecode",
    b"LZW",
    b"FlateDecode",
    b"Fl",
    b"RunLengthDecode",
    b"RL",
    b"CCITTFaxDecode",
    b"CCF",
    b"JBIG2Decode",
    b"DCTDecode",
    b"DCT",
    b"JPXDecode",
    b"Crypt",
];

fn stream_external_clause(part: &[u8]) -> &'static str {
    match part {
        b"1" => "6.1.7",
        b"2" | b"3" => "6.1.7.1",
        _ => "6.1.6.1",
    }
}

fn filter_clause(part: &[u8]) -> &'static str {
    match part {
        b"1" => "6.1.10",
        b"2" | b"3" => "6.1.7.2",
        _ => "6.1.6.2",
    }
}

fn stream_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let mut findings = Vec::new();
    let external_clause = stream_external_clause(part);
    let filter_clause = filter_clause(part);
    let mut scanned = 0_usize;
    let limit = document.object_limit().min(MAX_XREF_OBJECTS);
    for (number, entry) in document.xref() {
        if *number == 0 || matches!(entry, XrefEntry::Free { .. }) {
            continue;
        }
        if scanned >= limit {
            break;
        }
        scanned += 1;
        let Ok(Object::Stream(stream)) = document.get_object_by_number(*number) else {
            continue;
        };
        let dict = stream.dict();
        let mut external = Vec::new();
        for key in [&b"F"[..], b"FFilter", b"FDecodeParms"] {
            if dict.contains_key(key) {
                external.push(format!("/{}", String::from_utf8_lossy(key)));
            }
        }
        if !external.is_empty() {
            findings.push(Finding {
                check: "pdfa-stream",
                clause: external_clause,
                detail: format!(
                    "stream object {number} carries external-file key(s) {} which {} forbids",
                    external.join(", "),
                    label(part)
                ),
            });
        }
        if let Some(filter) = dict.get(b"Filter") {
            match resolve(document, filter) {
                Some(Object::Name(name)) => {
                    check_filter(
                        document,
                        dict,
                        part,
                        *number,
                        &[name],
                        true,
                        filter_clause,
                        &mut findings,
                    );
                }
                Some(Object::Array(items)) => {
                    let mut names = Vec::new();
                    let mut invalid = false;
                    for item in items.iter().take(MAX_FILTER_ENTRIES) {
                        match resolve(document, item) {
                            Some(Object::Name(name)) => names.push(name),
                            _ => {
                                invalid = true;
                                break;
                            }
                        }
                    }
                    if invalid {
                        findings.push(Finding {
                            check: "pdfa-stream",
                            clause: filter_clause,
                            detail: format!(
                                "stream object {number} has a /Filter array with a non-name entry"
                            ),
                        });
                    } else if !names.is_empty() {
                        check_filter(
                            document,
                            dict,
                            part,
                            *number,
                            &names,
                            false,
                            filter_clause,
                            &mut findings,
                        );
                    }
                }
                _ => findings.push(Finding {
                    check: "pdfa-stream",
                    clause: filter_clause,
                    detail: format!(
                        "stream object {number} has a /Filter that is not a name or an array of names"
                    ),
                }),
            }
        }
    }
    findings
}

#[allow(clippy::too_many_arguments)]
fn check_filter(
    document: &Document,
    dict: &Dictionary,
    part: &[u8],
    number: u32,
    names: &[Vec<u8>],
    single: bool,
    clause: &'static str,
    findings: &mut Vec<Finding>,
) {
    for (index, name) in names.iter().enumerate() {
        let lower = name.as_slice();
        if matches!(lower, b"LZWDecode" | b"LZW") {
            findings.push(Finding {
                check: "pdfa-stream",
                clause,
                detail: format!(
                    "stream object {number} uses the LZWDecode filter, which {} forbids",
                    label(part)
                ),
            });
            continue;
        }
        if part == b"1" {
            continue; // PDF/A-1's profile only names LZWDecode.
        }
        if !STANDARD_FILTERS.contains(&lower) {
            findings.push(Finding {
                check: "pdfa-stream",
                clause,
                detail: format!(
                    "stream object {number} uses filter /{} which is not defined in ISO 32000",
                    String::from_utf8_lossy(name)
                ),
            });
            continue;
        }
        if lower == b"Crypt" && !crypt_identity(document, dict, index, single) {
            findings.push(Finding {
                check: "pdfa-stream",
                clause,
                detail: format!(
                    "stream object {number} uses the Crypt filter without /Name /Identity"
                ),
            });
        }
    }
}

/// Whether the `/DecodeParms` entry for filter `index` names the `/Identity`
/// crypt filter.
fn crypt_identity(document: &Document, dict: &Dictionary, index: usize, single: bool) -> bool {
    let Some(parms) = dict.get(b"DecodeParms") else {
        return false;
    };
    let Some(parms) = resolve(document, parms) else {
        return false;
    };
    let dict = match parms {
        Object::Dictionary(parms) if single => Some(parms),
        Object::Array(items) => items
            .get(index)
            .and_then(|item| resolve(document, item))
            .and_then(|item| match item {
                Object::Dictionary(parms) => Some(parms),
                _ => None,
            }),
        _ => None,
    };
    let Some(dict) = dict else {
        return false;
    };
    dict.get(b"Name")
        .and_then(|value| resolve_name(document, value))
        .is_some_and(|name| name == b"Identity")
}

fn optional_content_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let Ok(catalog) = document.catalog_dict() else {
        return Vec::new();
    };
    let Some(properties) = catalog.get(b"OCProperties") else {
        return Vec::new();
    };
    if part == b"1" {
        return vec![Finding {
            check: "pdfa-optional-content",
            clause: "6.1.13",
            detail: "the catalog contains /OCProperties, which PDF/A-1 forbids".into(),
        }];
    }
    let clause = if part == b"4" { "6.10" } else { "6.9" };
    let Some(properties) = resolve_dict(document, properties) else {
        return vec![Finding {
            check: "pdfa-optional-content",
            clause,
            detail: "the catalog /OCProperties is not a dictionary".into(),
        }];
    };
    let mut configs = Vec::new();
    if let Some(default) = properties.get(b"D")
        && let Some(dict) = resolve_dict(document, default)
    {
        configs.push(dict);
    }
    if let Some(entries) = properties.get(b"Configs")
        && let Some(Object::Array(items)) = resolve(document, entries)
    {
        for item in items.iter().take(MAX_CONFIG_ENTRIES) {
            if let Some(dict) = resolve_dict(document, item) {
                configs.push(dict);
            }
        }
    }
    let mut findings = Vec::new();
    let mut names: BTreeSet<Vec<u8>> = BTreeSet::new();
    for (index, config) in configs.iter().enumerate() {
        if part != b"4" && config.contains_key(b"AS") {
            findings.push(Finding {
                check: "pdfa-optional-content",
                clause,
                detail: format!(
                    "optional content configuration {index} carries /AS, which {} forbids",
                    label(part)
                ),
            });
        }
        let name = config
            .get(b"Name")
            .and_then(|value| resolve(document, value));
        match name {
            Some(Object::String(text)) if !text.as_bytes().is_empty() => {
                if !names.insert(text.into_bytes()) {
                    findings.push(Finding {
                        check: "pdfa-optional-content",
                        clause,
                        detail: format!(
                            "optional content configuration {index} repeats an /Name; names shall be unique"
                        ),
                    });
                }
            }
            _ => findings.push(Finding {
                check: "pdfa-optional-content",
                clause,
                detail: format!("optional content configuration {index} has no non-empty /Name"),
            }),
        }
    }
    findings
}

//! PDF/A profile clauses added beside the shared object-model checks:
//! output-intent profile sanity, device colour-space use, PDF/A-4 font
//! embedding, PDF/A-1b `/Info`–XMP consistency and embedded-file prohibition.
//!
//! Every walk is bounded: output intents and resources inherit the document's
//! object limits, content scanning stops after [`MAX_CONTENT_TOKENS`] tokens
//! per page, and the XMP packet was already bounded by the library reader.

use pdf2::{Dictionary, Document, Object};
use std::collections::BTreeSet;

use crate::validate::Finding;

/// Resolve one direct or indirect object through the document.
fn resolve(document: &Document, object: &Object) -> Option<Object> {
    match object {
        Object::Reference(id) => document.get_object(*id).ok(),
        other => Some(other.clone()),
    }
}

/// The ICC header's required `/N` when the bytes carry an ICC header, or
/// `None` when the bytes do not start with an ICC profile header.
///
/// The header's colour-space signature at bytes 16–19 fixes the number of
/// components: `GRAY` 1, `RGB ` 3, `CMYK` 4. An unsupported signature yields
/// `Some(None)` so the caller can report it.
fn icc_header_components(bytes: &[u8]) -> Option<Option<i64>> {
    if bytes.len() < 40 || &bytes[36..40] != b"acsp" {
        return None;
    }
    match &bytes[16..20] {
        b"GRAY" => Some(Some(1)),
        b"RGB " => Some(Some(3)),
        b"CMYK" => Some(Some(4)),
        _ => Some(None),
    }
}

/// The `/N` of a profile stream dictionary, resolving an indirect value.
fn profile_n(document: &Document, dict: &Dictionary) -> Option<i64> {
    match dict.get(b"N")? {
        Object::Integer(value) => Some(*value),
        Object::Reference(id) => match document.get_object(*id).ok()? {
            Object::Integer(value) => Some(value),
            _ => None,
        },
        _ => None,
    }
}

/// §6.2.2 (PDF/A-1) and §6.2.3 (PDF/A-2/3/4): each output intent's
/// `/DestOutputProfile` must resolve to a non-empty ICC profile stream with a
/// valid `/N` matching the profile's colour-space header when one is present.
pub(crate) fn output_intent_profiles(document: &Document, clause: &'static str) -> Vec<Finding> {
    let mut findings = Vec::new();
    let Ok(catalog) = document.catalog() else {
        return findings;
    };
    let Some(catalog) = catalog.as_dict() else {
        return findings;
    };
    let Some(Object::Array(intents)) = catalog.get(b"OutputIntents") else {
        return findings;
    };
    for (index, intent) in intents.iter().enumerate() {
        let Some(intent) = resolve(document, intent).and_then(|object| object.as_dict().cloned())
        else {
            continue; // the output-intent dictionary check owns this
        };
        let Some(entry) = intent.get(b"DestOutputProfile") else {
            continue; // the output-intent check owns a missing profile key
        };
        let Some(profile) = resolve(document, entry) else {
            findings.push(Finding {
                check: "pdfa-output-intent-profile",
                clause,
                detail: format!("output intent {index}'s /DestOutputProfile does not resolve"),
            });
            continue;
        };
        let Object::Stream(stream) = profile else {
            findings.push(Finding {
                check: "pdfa-output-intent-profile",
                clause,
                detail: format!("output intent {index}'s /DestOutputProfile is not a stream"),
            });
            continue;
        };
        let bytes = match document.decode_stream(&stream) {
            Ok(bytes) => bytes,
            Err(error) => {
                findings.push(Finding {
                    check: "pdfa-output-intent-profile",
                    clause,
                    detail: format!(
                        "output intent {index}'s /DestOutputProfile cannot be decoded: {error}"
                    ),
                });
                continue;
            }
        };
        if bytes.is_empty() {
            findings.push(Finding {
                check: "pdfa-output-intent-profile",
                clause,
                detail: format!("output intent {index}'s /DestOutputProfile stream is empty"),
            });
        }
        let n = profile_n(document, stream.dict());
        if !matches!(n, Some(1 | 3 | 4)) {
            findings.push(Finding {
                check: "pdfa-output-intent-profile",
                clause,
                detail: format!(
                    "output intent {index}'s /DestOutputProfile has missing or invalid /N {}; expected 1 (GRAY), 3 (RGB) or 4 (CMYK)",
                    n.map_or_else(|| "none".to_owned(), |value| value.to_string())
                ),
            });
        }
        if let Some(header) = icc_header_components(&bytes) {
            match header {
                Some(expected) if n == Some(expected) => {}
                Some(expected) => findings.push(Finding {
                    check: "pdfa-output-intent-profile",
                    clause,
                    detail: format!(
                        "output intent {index}'s /DestOutputProfile /N is {:?} but its ICC header colour space requires /N {expected}",
                        n
                    ),
                }),
                None => findings.push(Finding {
                    check: "pdfa-output-intent-profile",
                    clause,
                    detail: format!(
                        "output intent {index}'s /DestOutputProfile ICC header names an unsupported colour space"
                    ),
                }),
            }
        }
    }
    findings
}

/// The extra shared clauses for PDF/A-1b/2b/3b: profile sanity plus the
/// PDF/A-1b embedded-file and `/Info`–XMP synchronization rules.
pub(crate) fn shared_extras(document: &Document, part: &[u8]) -> Vec<Finding> {
    let clause = if part == b"1" { "6.2.2" } else { "6.2.3" };
    let mut findings = output_intent_profiles(document, clause);
    if part == b"1" {
        findings.extend(pdfa1b_no_embedded_files(document));
        findings.extend(crate::validate_info::pdfa1b_info_sync(document));
    }
    findings.extend(crate::validate_objects::object_restrictions(document, part));
    findings.extend(crate::validate_actions::action_annotation_rules(
        document, part,
    ));
    findings.extend(crate::validate_structure::structure_rules(document, part));
    findings.extend(crate::validate_metadata::metadata_rules(document, part));
    findings.extend(crate::validate_embedded::embedded_file_rules(
        document, part,
    ));
    findings
}

/// The extra PDF/A-4 clauses: font embedding and output-intent profile sanity.
pub(crate) fn pdfa4_extras(document: &Document) -> Vec<Finding> {
    let mut findings = pdfa4_fonts(document);
    findings.extend(output_intent_profiles(document, "6.2.3"));
    findings.extend(crate::validate_objects::object_restrictions(document, b"4"));
    findings.extend(crate::validate_actions::action_annotation_rules(
        document, b"4",
    ));
    findings.extend(crate::validate_structure::structure_rules(document, b"4"));
    findings.extend(crate::validate_metadata::metadata_rules(document, b"4"));
    findings.extend(crate::validate_embedded::embedded_file_rules(
        document, b"4",
    ));
    findings
}

/// §6.1.11 (PDF/A-1b): the catalog `/Names` dictionary shall not contain
/// `/EmbeddedFiles`; PDF/A-1 forbids embedded files outright.
pub(crate) fn pdfa1b_no_embedded_files(document: &Document) -> Vec<Finding> {
    let Ok(catalog) = document.catalog() else {
        return Vec::new();
    };
    let Some(catalog) = catalog.as_dict() else {
        return Vec::new();
    };
    let Some(names) = catalog.get(b"Names") else {
        return Vec::new();
    };
    let Some(Object::Dictionary(names)) = resolve(document, names) else {
        return Vec::new();
    };
    if names.get(b"EmbeddedFiles").is_none() {
        return Vec::new();
    }
    vec![Finding {
        check: "pdfa-embedded-files",
        clause: "6.1.11",
        detail: "the catalog /Names dictionary has an /EmbeddedFiles entry, which PDF/A-1b forbids"
            .into(),
    }]
}

/// §6.2.10.4.1 (PDF/A-4): the font programs for all fonts used for rendering
/// shall be embedded (rule 6.2.10.4.1-1). Type 3 and Type 0 fonts are exempt
/// from this test condition (composite fonts have their own clauses), and a
/// simple font whose descriptor carries `/FontFile`, `/FontFile2` or
/// `/FontFile3` resolving to a stream is embedded.
pub(crate) fn pdfa4_fonts(document: &Document) -> Vec<Finding> {
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    let mut seen = BTreeSet::new();
    for page in &pages {
        let Some(resources) = &page.resources else {
            continue;
        };
        let Some(Object::Dictionary(fonts)) = resources.get(b"Font") else {
            continue;
        };
        for (name, font) in fonts.iter() {
            if !seen.insert(name.to_vec()) {
                continue;
            }
            let Some(font) = resolve(document, font).and_then(|object| object.as_dict().cloned())
            else {
                continue;
            };
            let subtype = font.get(b"Subtype").and_then(Object::as_name);
            if matches!(subtype, Some(b"Type3") | Some(b"Type0")) {
                continue;
            }
            if !font_has_program(document, &font) {
                let name = String::from_utf8_lossy(name);
                findings.push(Finding {
                    check: "pdfa-font",
                    clause: "6.2.10.4.1",
                    detail: format!(
                        "font `/{name}` has no embedded program (/FontFile, /FontFile2 or /FontFile3)"
                    ),
                });
            }
        }
    }
    findings
}

fn font_has_program(document: &Document, font: &Dictionary) -> bool {
    let Some(descriptor) = font.get(b"FontDescriptor") else {
        return false;
    };
    let Some(descriptor) =
        resolve(document, descriptor).and_then(|object| object.as_dict().cloned())
    else {
        return false;
    };
    let keys: [&[u8]; 3] = [b"FontFile", b"FontFile2", b"FontFile3"];
    keys.iter().any(|key| match descriptor.get(key) {
        Some(Object::Reference(id)) => matches!(document.get_object(*id), Ok(Object::Stream(_))),
        Some(Object::Stream(_)) => true,
        _ => false,
    })
}

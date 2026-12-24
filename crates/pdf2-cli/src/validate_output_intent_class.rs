//! PDF/A output-intent ICC profile device-class clause (ISO 19005-2/3 §6.2.3,
//! ISO 19005-4 §6.2.3).
//!
//! The profile stream named by an output intent's `/DestOutputProfile` shall be
//! an output (`prtr`) or monitor (`mntr`) profile. Only profiles that actually
//! carry an ICC header (`acsp`) are classified here; malformed streams are
//! reported by the shared profile check. Decoding is charged against the
//! document's decoded-byte budget across the whole intent array.

use pdf2::{Document, Object};

use crate::validate::Finding;

const MAX_OUTPUT_INTENTS: usize = 4096;

fn resolve(document: &Document, object: &Object) -> Option<Object> {
    match object {
        Object::Reference(id) => document.get_object(*id).ok(),
        other => Some(other.clone()),
    }
}

/// Run the output-intent ICC device-class clause for `part`.
pub(crate) fn output_intent_class_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let Ok(catalog) = document.catalog_dict() else {
        return Vec::new();
    };
    let Some(Object::Array(intents)) = catalog.get(b"OutputIntents") else {
        return Vec::new();
    };
    let clause = if part == b"1" { "6.2.2" } else { "6.2.3" };
    let document_limit = document.decoded_limit();
    let mut decode_budget = document_limit;
    let mut findings = Vec::new();
    for (index, intent) in intents.iter().take(MAX_OUTPUT_INTENTS).enumerate() {
        let Some(intent) = resolve(document, intent).and_then(|object| object.as_dict().cloned())
        else {
            continue;
        };
        let Some(profile) = intent.get(b"DestOutputProfile") else {
            continue; // the shared output-intent profile check owns this
        };
        let Some(Object::Stream(stream)) = resolve(document, profile) else {
            continue; // and this
        };
        if decode_budget == 0 {
            break;
        }
        let per_stream = decode_budget.min(document_limit);
        document.set_decoded_limit(per_stream);
        let decoded = document.decode_stream(&stream);
        document.set_decoded_limit(document_limit);
        let bytes = match decoded {
            Ok(bytes) => bytes,
            Err(_) => {
                decode_budget = 0;
                continue;
            }
        };
        decode_budget = decode_budget.saturating_sub(bytes.len());
        if bytes.len() < 40 || &bytes[36..40] != b"acsp" {
            continue;
        }
        let device = &bytes[12..16];
        if !matches!(device, b"prtr" | b"mntr") {
            findings.push(Finding {
                check: "pdfa-output-intent-class",
                clause,
                detail: format!(
                    "output intent {index}'s /DestOutputProfile ICC header names device class `{}`; PDF/A requires an output (`prtr`) or monitor (`mntr`) profile",
                    String::from_utf8_lossy(device)
                ),
            });
        }
    }
    findings
}

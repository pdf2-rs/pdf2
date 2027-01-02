//! `intents`: catalog `/OutputIntents` and their `/DestOutputProfileRef`
//! dictionaries (§14.11.2, §14.11.5 Table 402).

use std::io::Write as _;

use pdf2::{ObjectId, OutputIntentProfileRef};

use crate::args::{Failure, Run};
use crate::commands::{at, display, open, option_json};
use crate::json;
use crate::term;

fn object_text(id: ObjectId) -> String {
    format!("{} {}", id.number, id.generation)
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn string_array(values: &[String]) -> String {
    values
        .iter()
        .map(|value| json::string(value))
        .collect::<Vec<_>>()
        .join(",")
}

fn profile_ref_json(reference: &OutputIntentProfileRef) -> String {
    let checksum = reference
        .checksum
        .as_deref()
        .map_or_else(|| "null".to_owned(), |bytes| json::string(&hex(bytes)));
    let icc_version = reference
        .icc_version
        .as_deref()
        .map_or_else(|| "null".to_owned(), |bytes| json::string(&hex(bytes)));
    format!(
        "{{\"checksum\":{checksum},\"colorantTable\":[{}],\"iccVersion\":{icc_version},\"profileCS\":{},\"profileName\":{},\"urls\":[{}]}}",
        string_array(&reference.colorant_table),
        option_json(reference.profile_cs.as_deref()),
        option_json(reference.profile_name.as_deref()),
        string_array(&reference.urls),
    )
}

/// `intents`: the catalog's `/OutputIntents` array.
pub fn intents(run: &Run) -> Result<(), Failure> {
    let document = open(run)?;
    let entries = document.output_intents().map_err(|error| at(run, error))?;
    let references = document
        .output_intent_profile_refs()
        .map_err(|error| at(run, error))?;
    if run.json {
        let items: Vec<String> = entries
            .iter()
            .enumerate()
            .map(|(index, intent)| {
                let profile = match intent.destination_profile {
                    Some(id) => json::string(&object_text(id)),
                    None => "null".to_owned(),
                };
                let profile_ref = references
                    .get(index)
                    .and_then(|reference| reference.as_ref())
                    .map_or_else(|| "null".to_owned(), profile_ref_json);
                format!(
                    "{{\"subtype\":{},\"outputConditionIdentifier\":{},\"outputCondition\":{},\"registryName\":{},\"info\":{},\"destinationProfile\":{profile},\"profileRef\":{profile_ref}}}",
                    json::string(&intent.subtype),
                    option_json(intent.output_condition_identifier.as_deref()),
                    option_json(intent.output_condition.as_deref()),
                    option_json(intent.registry_name.as_deref()),
                    option_json(intent.info.as_deref()),
                )
            })
            .collect();
        println!(
            "{{\"file\":{},\"intents\":[{}]}}",
            json::string(&display(run)),
            items.join(",")
        );
    } else {
        let mut out = json::buffer_stdout();
        for (index, intent) in entries.iter().enumerate() {
            let mut parts = vec![term::term_safe(&intent.subtype)];
            for (label, value) in [
                ("identifier", intent.output_condition_identifier.as_deref()),
                ("condition", intent.output_condition.as_deref()),
                ("registry", intent.registry_name.as_deref()),
                ("info", intent.info.as_deref()),
            ] {
                if let Some(value) = value {
                    parts.push(format!("{label}: {}", term::safe(value)));
                }
            }
            if let Some(profile) = intent.destination_profile {
                parts.push(format!("profile: {}", object_text(profile)));
            }
            if let Some(reference) = references.get(index).and_then(|entry| entry.as_ref()) {
                let urls = reference.urls.join(", ");
                parts.push(format!("profileRef: {}", term::safe(&urls)));
            }
            let _ = writeln!(out, "{}", parts.join(", "));
        }
    }
    Ok(())
}

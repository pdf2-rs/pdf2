//! Catalog `/OutputIntents` (§14.11.2).

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, PdfString};

/// One output intent dictionary from the catalog's `/OutputIntents` array
/// (§14.11.2).
#[derive(Debug, Clone, PartialEq)]
pub struct OutputIntent {
    /// `/S`, e.g. `GTS_PDFA1`, `GTS_PDFX`, `ISO_PDFE1`.
    pub subtype: String,
    /// `/OutputConditionIdentifier`
    pub output_condition_identifier: Option<String>,
    /// `/OutputCondition`
    pub output_condition: Option<String>,
    /// `/RegistryName`
    pub registry_name: Option<String>,
    /// `/Info`
    pub info: Option<String>,
    /// The indirect `/DestOutputProfile` stream id, when present.
    pub destination_profile: Option<ObjectId>,
}

/// One output intent to author in the catalog's `/OutputIntents` array
/// (§14.11.2).
///
/// Mirrors [`OutputIntent`] plus an optional ICC profile to embed as the
/// indirect `/DestOutputProfile` stream and its `/N` component count.
#[derive(Debug, Clone, PartialEq)]
pub struct OutputIntentEntry {
    /// `/S`, e.g. `GTS_PDFA1`, `GTS_PDFX`, `ISO_PDFE1`.
    pub subtype: String,
    /// `/OutputConditionIdentifier`
    pub output_condition_identifier: Option<String>,
    /// `/OutputCondition`
    pub output_condition: Option<String>,
    /// `/RegistryName`
    pub registry_name: Option<String>,
    /// `/Info`
    pub info: Option<String>,
    /// ICC profile bytes embedded as `/DestOutputProfile` when present.
    pub profile: Option<Vec<u8>>,
    /// `/N` for the profile stream: 1 (GRAY), 3 (RGB) or 4 (CMYK).
    pub profile_components: Option<i64>,
}

pub(crate) fn check_authoring_name(value: &str, what: &'static str) -> Result<()> {
    if value.is_empty() || value.as_bytes().contains(&0) {
        return Err(Error::malformed(what));
    }
    if value.len() > caps::MAX_TEXT_BYTES {
        return Err(Error::TooMany {
            what,
            limit: caps::MAX_TEXT_BYTES,
        });
    }
    Ok(())
}

fn check_authoring_text(value: Option<&str>) -> Result<()> {
    if let Some(text) = value {
        caps::check_text(text)?;
    }
    Ok(())
}

/// Largest `/DestOutputProfile` stream an authoring entry may embed.
pub(crate) const MAX_OUTPUT_PROFILE_BYTES: usize = 16 << 20;

/// Validate every entry before any builder or overlay mutation.
pub(crate) fn validate_output_intents(entries: &[OutputIntentEntry]) -> Result<()> {
    if entries.len() > 4096 {
        return Err(Error::TooMany {
            what: "/OutputIntents entries",
            limit: 4096,
        });
    }
    for entry in entries {
        check_authoring_name(&entry.subtype, "an output intent /S must not be empty")?;
        check_authoring_text(entry.output_condition_identifier.as_deref())?;
        check_authoring_text(entry.output_condition.as_deref())?;
        check_authoring_text(entry.registry_name.as_deref())?;
        check_authoring_text(entry.info.as_deref())?;
        match (&entry.profile, entry.profile_components) {
            (Some(bytes), Some(components)) => {
                if bytes.is_empty() {
                    return Err(Error::malformed(
                        "an output intent profile must not be empty",
                    ));
                }
                if bytes.len() > MAX_OUTPUT_PROFILE_BYTES {
                    return Err(Error::TooMany {
                        what: "an output intent profile",
                        limit: MAX_OUTPUT_PROFILE_BYTES,
                    });
                }
                if !matches!(components, 1 | 3 | 4) {
                    return Err(Error::malformed(
                        "an output intent profile /N must be 1, 3 or 4",
                    ));
                }
            }
            (Some(_), None) => {
                return Err(Error::malformed(
                    "an output intent profile needs a component count",
                ));
            }
            (None, Some(_)) => {
                return Err(Error::malformed(
                    "a profile component count needs a profile",
                ));
            }
            (None, None) => {}
        }
    }
    Ok(())
}

pub(crate) fn text_object(value: &str) -> Object {
    let mut string = PdfString::literal(Vec::new());
    string.set_text_value(value);
    Object::String(string)
}

/// Build one `/OutputIntent` dictionary with an optional embedded profile
/// stream and optional `/DestOutputProfileRef` dictionary.
pub(crate) fn output_intent_dictionary(
    entry: &OutputIntentEntry,
    profile: Option<ObjectId>,
    profile_ref: Option<&crate::intents_ref_write::OutputIntentProfileRefEntry>,
) -> Object {
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("OutputIntent"));
    dict.insert("S", Object::name(entry.subtype.as_str()));
    if let Some(value) = &entry.output_condition_identifier {
        dict.insert("OutputConditionIdentifier", text_object(value));
    }
    if let Some(value) = &entry.output_condition {
        dict.insert("OutputCondition", text_object(value));
    }
    if let Some(value) = &entry.registry_name {
        dict.insert("RegistryName", text_object(value));
    }
    if let Some(value) = &entry.info {
        dict.insert("Info", text_object(value));
    }
    if let Some(id) = profile {
        dict.insert("DestOutputProfile", Object::reference(id));
    }
    if let Some(reference) = profile_ref {
        dict.insert(
            "DestOutputProfileRef",
            crate::intents_ref_write::output_intent_profile_ref_dictionary(reference),
        );
    }
    Object::Dictionary(dict)
}

/// Parse an `/OutputIntents` value, returning `None` for null.
///
/// Shared by the catalog reader and the per-page override reader so both
/// enforce the same entry caps, dictionary shape and field decoding.
pub(crate) fn parse_output_intents(
    document: &Document,
    value: &Object,
) -> Result<Option<Vec<OutputIntent>>> {
    if let Object::Array(items) = value
        && items.len() > 4096
    {
        return Err(Error::TooMany {
            what: "/OutputIntents entries",
            limit: 4096,
        });
    }
    let Some(resolved) = document.resolve_shallow(Some(value))? else {
        return Ok(None);
    };
    let Object::Array(items) = resolved else {
        if matches!(resolved, Object::Null) {
            return Ok(None);
        }
        return Err(Error::malformed("/OutputIntents must be an array"));
    };
    if items.len() > 4096 {
        return Err(Error::TooMany {
            what: "/OutputIntents entries",
            limit: 4096,
        });
    }
    let string = |dict: &Dictionary, key: &[u8]| -> Result<Option<String>> {
        let Some(value) = dict.get(key) else {
            return Ok(None);
        };
        match document.resolve_shallow(Some(value))? {
            Some(Object::String(text)) => Ok(Some(crate::caps::text(&text)?)),
            _ => Ok(None),
        }
    };
    let mut intents = Vec::with_capacity(items.len());
    for item in items {
        let Some(Object::Dictionary(dict)) = document.resolve_shallow(Some(&item))? else {
            return Err(Error::malformed(
                "an /OutputIntents entry must be a dictionary",
            ));
        };
        if dict.entries().len() > 4096 {
            return Err(Error::TooMany {
                what: "/OutputIntents entry dictionary entries",
                limit: 4096,
            });
        }
        let subtype =
            match document.resolve_shallow(Some(dict.get(b"S").unwrap_or(&Object::Null)))? {
                Some(Object::Name(name)) => crate::caps::bytes(&name)?,
                _ => String::new(),
            };
        let destination_profile = dict
            .get(b"DestOutputProfile")
            .and_then(Object::as_reference);
        intents.push(OutputIntent {
            subtype,
            output_condition_identifier: string(&dict, b"OutputConditionIdentifier")?,
            output_condition: string(&dict, b"OutputCondition")?,
            registry_name: string(&dict, b"RegistryName")?,
            info: string(&dict, b"Info")?,
            destination_profile,
        });
    }
    Ok(Some(intents))
}

impl Document {
    /// The catalog's `/OutputIntents` array (§14.11.2), in declaration order.
    ///
    /// Returns an empty list when the catalog has no `/OutputIntents` entry;
    /// a non-array `/OutputIntents` or a non-dictionary entry is refused.
    pub fn output_intents(&self) -> Result<Vec<OutputIntent>> {
        let root = match self.trailer().get(b"Root") {
            Some(Object::Reference(id)) => *id,
            _ => {
                return Err(Error::Malformed {
                    what: "trailer /Root must be an indirect reference",
                    offset: None,
                });
            }
        };
        let value = self.with_object(root, |object| match object {
            Object::Dictionary(dict) => Ok(dict.get(b"OutputIntents").cloned()),
            _ => Err(Error::Malformed {
                what: "catalog /Root is not a dictionary",
                offset: None,
            }),
        })?;
        let Some(value) = value else {
            return Ok(Vec::new());
        };
        Ok(parse_output_intents(self, &value)?.unwrap_or_default())
    }

    /// `/OutputIntents` subtype names in declaration order.
    pub fn output_intent_subtypes(&self) -> Result<Vec<String>> {
        Ok(self
            .output_intents()?
            .into_iter()
            .map(|intent| intent.subtype)
            .collect())
    }

    /// Number of catalog `/OutputIntents` entries.
    pub fn output_intent_count(&self) -> Result<usize> {
        Ok(self.output_intents()?.len())
    }

    /// `/OutputConditionIdentifier` values in declaration order.
    pub fn output_intent_identifiers(&self) -> Result<Vec<Option<String>>> {
        Ok(self
            .output_intents()?
            .into_iter()
            .map(|intent| intent.output_condition_identifier)
            .collect())
    }

    /// `/OutputCondition` strings in declaration order, `None` when absent.
    pub fn output_intent_conditions(&self) -> Result<Vec<Option<String>>> {
        Ok(self
            .output_intents()?
            .into_iter()
            .map(|intent| intent.output_condition)
            .collect())
    }

    /// `/RegistryName` strings in declaration order, `None` when absent.
    pub fn output_intent_registry_names(&self) -> Result<Vec<Option<String>>> {
        Ok(self
            .output_intents()?
            .into_iter()
            .map(|intent| intent.registry_name)
            .collect())
    }

    /// `/Info` strings in declaration order, `None` when absent.
    pub fn output_intent_infos(&self) -> Result<Vec<Option<String>>> {
        Ok(self
            .output_intents()?
            .into_iter()
            .map(|intent| intent.info)
            .collect())
    }

    /// Indirect `/DestOutputProfile` stream ids in declaration order.
    pub fn output_intent_destination_profiles(&self) -> Result<Vec<Option<ObjectId>>> {
        Ok(self
            .output_intents()?
            .into_iter()
            .map(|intent| intent.destination_profile)
            .collect())
    }

    /// Decode an output intent's `/DestOutputProfile` stream, when it has one.
    ///
    /// Returns `None` when `intent.destination_profile` is `None`; a reference
    /// to a non-stream or a filter failure is reported as an error.
    pub fn output_intent_profile(&self, intent: &OutputIntent) -> Result<Option<Vec<u8>>> {
        let Some(id) = intent.destination_profile else {
            return Ok(None);
        };
        let Object::Stream(stream) = self.get_object(id)? else {
            return Err(Error::malformed(
                "an output intent /DestOutputProfile must be a stream",
            ));
        };
        self.decode_stream(&stream).map(Some)
    }
}

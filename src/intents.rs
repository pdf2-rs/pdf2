//! Catalog `/OutputIntents` (§14.11.2).

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};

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

impl Document {
    /// The catalog's `/OutputIntents` array (§14.11.2), in declaration order.
    ///
    /// Returns an empty list when the catalog has no `/OutputIntents` entry;
    /// a non-array `/OutputIntents` or a non-dictionary entry is refused.
    pub fn output_intents(&self) -> Result<Vec<OutputIntent>> {
        let catalog = self.catalog_dict()?;
        let Some(value) = catalog.get(b"OutputIntents") else {
            return Ok(Vec::new());
        };
        if let Object::Array(items) = value
            && items.len() > 4096
        {
            return Err(Error::TooMany {
                what: "/OutputIntents entries",
                limit: 4096,
            });
        }
        let Some(resolved) = self.resolve(Some(value))? else {
            return Ok(Vec::new());
        };
        let Object::Array(items) = resolved else {
            if matches!(resolved, Object::Null) {
                return Ok(Vec::new());
            }
            return Err(Error::malformed("/OutputIntents must be an array"));
        };
        if items.len() > 4096 {
            return Err(Error::TooMany {
                what: "/OutputIntents entries",
                limit: 4096,
            });
        }
        let string = |dict: &crate::object::Dictionary, key: &[u8]| -> Result<Option<String>> {
            let Some(value) = dict.get(key) else {
                return Ok(None);
            };
            match self.resolve(Some(value))? {
                Some(Object::String(text)) => Ok(Some(crate::caps::text(&text)?)),
                _ => Ok(None),
            }
        };
        let mut intents = Vec::with_capacity(items.len());
        for item in items {
            let Some(Object::Dictionary(dict)) = self.resolve(Some(&item))? else {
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
            let subtype = match self.resolve(Some(dict.get(b"S").unwrap_or(&Object::Null)))? {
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
        Ok(intents)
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

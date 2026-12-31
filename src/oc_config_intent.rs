//! Optional content configuration `/Intent` entries (§8.11.4.3).

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};
use crate::optional_content::{MAX_OC_ENTRIES, oc_name};

/// The `/Intent` of an optional content configuration (§8.11.4.3, Table 99).
///
/// `/Intent` is either a single name or an array of names. The standard names
/// are `View`, `Design` and `All`; when the entry is absent or null the default
/// is `View`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionalContentConfigurationIntent {
    /// The intent names, in `/Intent` order. Always `View` by default.
    pub names: Vec<String>,
}

fn default_intent() -> OptionalContentConfigurationIntent {
    OptionalContentConfigurationIntent {
        names: vec![String::from("View")],
    }
}

fn check_intent_len(count: usize) -> Result<()> {
    if count > MAX_OC_ENTRIES {
        return Err(Error::TooMany {
            what: "an optional content configuration /Intent array entries",
            limit: MAX_OC_ENTRIES,
        });
    }
    Ok(())
}

/// Whether `name` is one of the standard configuration intent names.
pub(crate) fn standard_intent(name: &str) -> bool {
    matches!(name, "View" | "Design" | "All")
}

impl Document {
    /// Read the `/Intent` names of the named configuration in
    /// `/OCProperties /Configs` (§8.11.4.3, Table 99).
    ///
    /// `/Intent` may be a name or an array of names; each name must be one of
    /// the standard intents `View`, `Design` or `All`, non-empty and within
    /// the 4096-byte name cap. An absent or null `/Intent` yields `View`. More
    /// than 4096 names and an undeclared configuration name are refused.
    pub fn optional_content_configuration_intent(
        &self,
        name: &str,
    ) -> Result<OptionalContentConfigurationIntent> {
        let (_, config) = self.find_configuration(name)?;
        self.read_config_intent(&config)
    }

    /// Read the `/Intent` names of the default configuration: the
    /// `/OCProperties /D` dictionary, or the `/Configs` entry `/D`'s `/AS`
    /// selects (§8.11.4.3, Table 99).
    ///
    /// Returns `View` when no default configuration exists or its `/Intent` is
    /// absent or null. The same validation and bounds as
    /// [`optional_content_configuration_intent`](Self::optional_content_configuration_intent)
    /// apply.
    pub fn optional_content_default_intent(&self) -> Result<OptionalContentConfigurationIntent> {
        let catalog = self.catalog_dict()?;
        let Some(value) = catalog.get(b"OCProperties") else {
            return Ok(default_intent());
        };
        let resolved = self.resolve_oc(value)?;
        let Object::Dictionary(properties) = resolved else {
            if matches!(resolved, Object::Null) {
                return Ok(default_intent());
            }
            return Err(Error::malformed("/OCProperties must be a dictionary"));
        };
        let Some(config) = self.oc_config(&properties)? else {
            return Ok(default_intent());
        };
        self.read_config_intent(&config)
    }

    fn read_config_intent(
        &self,
        config: &Dictionary,
    ) -> Result<OptionalContentConfigurationIntent> {
        let Some(value) = config.get(b"Intent") else {
            return Ok(default_intent());
        };
        // Refuse an oversized direct array before `resolve_oc` clones it; an
        // indirect array is checked again once resolved.
        if let Object::Array(items) = value {
            check_intent_len(items.len())?;
        }
        let names = match self.resolve_oc(value)? {
            Object::Null => return Ok(default_intent()),
            Object::Name(name) => vec![self.read_intent_name(&name)?],
            Object::Array(items) => {
                check_intent_len(items.len())?;
                if items.is_empty() {
                    return Err(Error::malformed(
                        "an optional content configuration /Intent must not be empty",
                    ));
                }
                let mut names = Vec::with_capacity(items.len());
                for item in &items {
                    match self.resolve_oc(item)? {
                        Object::Name(name) => names.push(self.read_intent_name(&name)?),
                        _ => {
                            return Err(Error::malformed(
                                "an optional content configuration /Intent entry must be a name",
                            ));
                        }
                    }
                }
                names
            }
            _ => {
                return Err(Error::malformed(
                    "an optional content configuration /Intent must be a name or an array of names",
                ));
            }
        };
        Ok(OptionalContentConfigurationIntent { names })
    }

    fn read_intent_name(&self, name: &[u8]) -> Result<String> {
        let intent = oc_name(name)?;
        if intent.is_empty() {
            return Err(Error::malformed(
                "an optional content configuration /Intent name must not be empty",
            ));
        }
        if intent.chars().any(char::is_control) {
            return Err(Error::malformed(
                "an optional content configuration /Intent name must not contain control characters",
            ));
        }
        if !standard_intent(&intent) {
            return Err(Error::malformed(
                "an optional content configuration /Intent must be View, Design or All",
            ));
        }
        Ok(intent)
    }
}

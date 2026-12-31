//! Optional content group specifications and named configurations (§8.11).

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::optional_content::{
    MAX_OC_CONFIG_ENTRIES, MAX_OC_ENTRIES, OptionalContentBaseState, oc_name,
};

/// Specification for creating or updating an optional content group (§8.11.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionalContentGroupSpec {
    /// The group's display name (`/Name`); non-empty and unique.
    pub name: String,
    /// `/Intent` names; empty leaves `View` as the reader's default.
    pub intent: Vec<String>,
    /// Whether the default configuration shows the group.
    pub visible_by_default: bool,
}

/// One named optional content configuration (§8.11.4.3, Table 100).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionalContentConfiguration {
    /// The configuration's `/Name`; non-empty and unique.
    pub name: String,
    /// `/BaseState` of the configuration.
    pub base_state: OptionalContentBaseState,
    /// Group object ids listed in `/ON`.
    pub on: Vec<ObjectId>,
    /// Group object ids listed in `/OFF`.
    pub off: Vec<ObjectId>,
}

impl Document {
    /// Read the named configurations in `/OCProperties /Configs` (§8.11.4.3).
    ///
    /// Returns an empty list when `/Configs` is absent. Each entry must be a
    /// dictionary with a non-empty, bounded string `/Name` and a valid
    /// `/BaseState`; `/ON` and `/OFF` entries must be indirect references to
    /// dictionaries, and more than 4096 configurations or list entries is
    /// refused.
    pub fn optional_content_configurations(&self) -> Result<Vec<OptionalContentConfiguration>> {
        let catalog = self.catalog_dict()?;
        let Some(value) = catalog.get(b"OCProperties") else {
            return Ok(Vec::new());
        };
        let properties = self.resolve_oc(value)?;
        let Object::Dictionary(properties) = properties else {
            if matches!(properties, Object::Null) {
                return Ok(Vec::new());
            }
            return Err(Error::malformed("/OCProperties must be a dictionary"));
        };
        let Some(configs) = properties.get(b"Configs") else {
            return Ok(Vec::new());
        };
        let resolved = self.resolve_oc(configs)?;
        let Object::Array(configs) = resolved else {
            if matches!(resolved, Object::Null) {
                return Ok(Vec::new());
            }
            return Err(Error::malformed("/OCProperties /Configs must be an array"));
        };
        if configs.len() > MAX_OC_ENTRIES {
            return Err(Error::TooMany {
                what: "/OCProperties /Configs entries",
                limit: MAX_OC_ENTRIES,
            });
        }
        let mut out = Vec::with_capacity(configs.len());
        let mut entry_budget = MAX_OC_CONFIG_ENTRIES;
        for config in &configs {
            let Object::Dictionary(dict) = self.resolve_oc(config)? else {
                return Err(Error::malformed(
                    "an optional content configuration must be a dictionary",
                ));
            };
            let Some(name) = dict.get(b"Name") else {
                return Err(Error::malformed(
                    "an optional content configuration needs a /Name",
                ));
            };
            let name = match self.resolve_oc(name)? {
                Object::String(string) => {
                    let text =
                        crate::caps::text_named(&string, "an optional content configuration name")?;
                    if text.is_empty() {
                        return Err(Error::malformed(
                            "an optional content configuration name must not be empty",
                        ));
                    }
                    text
                }
                _ => {
                    return Err(Error::malformed(
                        "an optional content configuration /Name must be a string",
                    ));
                }
            };
            let base_state = match dict.get(b"BaseState") {
                Some(value) => match self.resolve_oc(value)? {
                    Object::Name(name) => match name.as_slice() {
                        b"ON" => OptionalContentBaseState::On,
                        b"OFF" => OptionalContentBaseState::Off,
                        b"Unchanged" => OptionalContentBaseState::Unchanged,
                        _ => {
                            return Err(Error::malformed(
                                "optional content /BaseState must be ON, OFF or Unchanged",
                            ));
                        }
                    },
                    _ => {
                        return Err(Error::malformed(
                            "optional content /BaseState must be a name",
                        ));
                    }
                },
                None => OptionalContentBaseState::On,
            };
            let on = self.oc_config_entries(&dict, b"ON", &mut entry_budget)?;
            let off = self.oc_config_entries(&dict, b"OFF", &mut entry_budget)?;
            out.push(OptionalContentConfiguration {
                name,
                base_state,
                on,
                off,
            });
        }
        Ok(out)
    }

    /// Read the `/Creator` text string of the named configuration in
    /// `/OCProperties /Configs` (§8.11.4.3, Table 100).
    ///
    /// Returns `None` when the configuration has no `/Creator` entry or its
    /// value is null. A `/Creator` that is not a text string, contains
    /// control characters or exceeds 4096 bytes, and an undeclared
    /// configuration name are refused.
    pub fn optional_content_configuration_creator(&self, name: &str) -> Result<Option<String>> {
        let (_, config) = self.find_configuration(name)?;
        self.read_config_creator(&config)
    }

    /// Read the `/Creator` text string of the default configuration: the
    /// `/OCProperties /D` dictionary, or the `/Configs` entry `/D`'s `/AS`
    /// selects (§8.11.4.3, Table 100).
    ///
    /// Returns `None` when no default configuration exists or it has no
    /// `/Creator` entry (or a null value). The same text validation as
    /// [`optional_content_configuration_creator`](Self::optional_content_configuration_creator)
    /// applies.
    pub fn optional_content_default_creator(&self) -> Result<Option<String>> {
        let catalog = self.catalog_dict()?;
        let Some(value) = catalog.get(b"OCProperties") else {
            return Ok(None);
        };
        let resolved = self.resolve_oc(value)?;
        let Object::Dictionary(properties) = resolved else {
            if matches!(resolved, Object::Null) {
                return Ok(None);
            }
            return Err(Error::malformed("/OCProperties must be a dictionary"));
        };
        let Some(config) = self.oc_config(&properties)? else {
            return Ok(None);
        };
        self.read_config_creator(&config)
    }

    fn read_config_creator(&self, config: &Dictionary) -> Result<Option<String>> {
        let Some(value) = config.get(b"Creator") else {
            return Ok(None);
        };
        match self.resolve_oc(value)? {
            Object::Null => Ok(None),
            Object::String(string) => {
                let creator = crate::caps::text(&string)?;
                if creator.chars().any(char::is_control) {
                    return Err(Error::malformed(
                        "an optional content configuration /Creator must not contain control characters",
                    ));
                }
                Ok(Some(creator))
            }
            _ => Err(Error::malformed(
                "an optional content configuration /Creator must be a text string",
            )),
        }
    }

    /// The name selected by `/OCProperties /D /AS`, when present (§8.11.4.3).
    ///
    /// Returns `None` when `/D` or `/D /AS` is absent; a non-dictionary `/D`
    /// or a non-name `/AS` is refused.
    pub fn optional_content_selected_configuration(&self) -> Result<Option<String>> {
        let catalog = self.catalog_dict()?;
        let Some(value) = catalog.get(b"OCProperties") else {
            return Ok(None);
        };
        let properties = self.resolve_oc(value)?;
        let Object::Dictionary(properties) = properties else {
            if matches!(properties, Object::Null) {
                return Ok(None);
            }
            return Err(Error::malformed("/OCProperties must be a dictionary"));
        };
        let Some(default) = properties.get(b"D") else {
            return Ok(None);
        };
        let resolved = self.resolve_oc(default)?;
        let Object::Dictionary(default) = resolved else {
            if matches!(resolved, Object::Null) {
                return Ok(None);
            }
            return Err(Error::malformed("/OCProperties /D must be a dictionary"));
        };
        let Some(selected) = default.get(b"AS") else {
            return Ok(None);
        };
        match self.resolve_oc(selected)? {
            Object::Name(name) => Ok(Some(oc_name(&name)?)),
            Object::String(string) => Ok(Some(string.text_value())),
            _ => Err(Error::malformed("/OCProperties /D /AS must be a name")),
        }
    }
}

//! Optional content configuration `/Intent` authoring (§8.11.4.3).

use alloc::string::String;
use alloc::vec::Vec;

use super::authoring_text::name_bytes;
use super::oc_properties::{load, save, update_default};
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};
use crate::oc_config_intent::{OptionalContentConfigurationIntent, standard_intent};
use crate::optional_content::MAX_OC_ENTRIES;

fn resolve(edit: &MutableDocument, object: &Object) -> Result<Object> {
    let mut current = object.clone();
    let mut path: Vec<u32> = Vec::new();
    loop {
        let Object::Reference(id) = current else {
            return Ok(current);
        };
        if path.contains(&id.number) {
            return Err(Error::malformed("optional content reference cycle"));
        }
        if path.len() >= 32 {
            return Err(Error::malformed(
                "optional content reference chain is too deep",
            ));
        }
        path.push(id.number);
        current = edit.get_object(id)?;
    }
}

fn config_name(edit: &MutableDocument, dict: &Dictionary) -> Result<String> {
    let Some(value) = dict.get(b"Name") else {
        return Err(Error::malformed(
            "an optional content configuration needs a /Name",
        ));
    };
    match resolve(edit, value)? {
        Object::String(string) => {
            let text = string.text_value();
            if text.len() > 4096 {
                return Err(Error::TooMany {
                    what: "an optional content configuration name",
                    limit: 4096,
                });
            }
            Ok(text)
        }
        _ => Err(Error::malformed(
            "an optional content configuration /Name must be a string",
        )),
    }
}

fn validate_intents(intent: &OptionalContentConfigurationIntent) -> Result<Option<Vec<Object>>> {
    if intent.names.is_empty() {
        return Err(Error::form(
            "an optional content configuration /Intent must contain at least one name",
        ));
    }
    if intent.names.len() > MAX_OC_ENTRIES {
        return Err(Error::TooMany {
            what: "an optional content configuration /Intent array entries",
            limit: MAX_OC_ENTRIES,
        });
    }
    let mut names = Vec::with_capacity(intent.names.len());
    for name in &intent.names {
        if name.is_empty() {
            return Err(Error::form(
                "an optional content configuration /Intent name must not be empty",
            ));
        }
        if name.chars().any(char::is_control) {
            return Err(Error::form(
                "an optional content configuration /Intent name must not contain control characters",
            ));
        }
        let bytes = name_bytes(
            name,
            "an optional content configuration /Intent name must not be empty",
        )?;
        if !standard_intent(name) {
            return Err(Error::form(
                "an optional content configuration /Intent must be View, Design or All",
            ));
        }
        names.push(Object::Name(bytes));
    }
    Ok(Some(names))
}

fn apply_intent(dict: &mut Dictionary, intents: Option<&[Object]>) {
    match intents {
        Some([single]) => {
            dict.insert("Intent", single.clone());
        }
        Some(names) => {
            dict.insert("Intent", Object::Array(names.to_vec()));
        }
        None => {
            dict.remove(b"Intent");
        }
    }
}

fn update_config_entries(
    edit: &mut MutableDocument,
    entries: &mut [Object],
    name: &str,
    intents: Option<&[Object]>,
) -> Result<()> {
    let mut found = None;
    for (index, entry) in entries.iter().enumerate() {
        let Object::Dictionary(dict) = resolve(edit, entry)? else {
            return Err(Error::malformed(
                "an optional content configuration must be a dictionary",
            ));
        };
        if config_name(edit, &dict)? == name {
            found = Some(index);
            break;
        }
    }
    let Some(index) = found else {
        return Err(Error::form(
            "the optional content configuration is not declared",
        ));
    };
    match entries[index].clone() {
        Object::Reference(id) => {
            let Object::Dictionary(mut dict) = resolve(edit, &Object::Reference(id))? else {
                return Err(Error::malformed(
                    "an optional content configuration must be a dictionary",
                ));
            };
            apply_intent(&mut dict, intents);
            edit.set_object(id, Object::Dictionary(dict));
        }
        Object::Dictionary(mut dict) => {
            apply_intent(&mut dict, intents);
            entries[index] = Object::Dictionary(dict);
        }
        _ => {
            return Err(Error::malformed(
                "an optional content configuration must be a dictionary",
            ));
        }
    }
    Ok(())
}

fn update_named_configuration(
    edit: &mut MutableDocument,
    properties: &mut Dictionary,
    name: &str,
    intents: Option<&[Object]>,
) -> Result<()> {
    let Some(value) = properties.get(b"Configs").cloned() else {
        return Err(Error::form(
            "the optional content configuration is not declared",
        ));
    };
    match value {
        Object::Array(mut entries) => {
            update_config_entries(edit, &mut entries, name, intents)?;
            properties.insert("Configs", Object::Array(entries));
            Ok(())
        }
        Object::Reference(id) => {
            let resolved = resolve(edit, &Object::Reference(id))?;
            let Object::Array(mut entries) = resolved else {
                if matches!(resolved, Object::Null) {
                    return Err(Error::form(
                        "the optional content configuration is not declared",
                    ));
                }
                return Err(Error::malformed("/OCProperties /Configs must be an array"));
            };
            update_config_entries(edit, &mut entries, name, intents)?;
            edit.set_object(id, Object::Array(entries));
            Ok(())
        }
        Object::Null => Err(Error::form(
            "the optional content configuration is not declared",
        )),
        _ => Err(Error::malformed("/OCProperties /Configs must be an array")),
    }
}

fn validate_config_name(name: &str) -> Result<()> {
    if name.is_empty() {
        return Err(Error::form(
            "an optional content configuration name must not be empty",
        ));
    }
    crate::caps::check_text(name)
}

impl MutableDocument {
    /// Set the `/Intent` of the named configuration in `/OCProperties /Configs`
    /// (§8.11.4.3, Table 99).
    ///
    /// A single name is written as a PDF name and several names as an array of
    /// names; every name must be one of the standard intents `View`, `Design`
    /// or `All`, non-empty, control-free and within the 4096-byte name cap.
    /// Only `/Intent` of the named configuration changes; its other keys, the
    /// indirect configuration object, every other configuration and the `/D`
    /// default configuration are preserved. An empty, unknown or undeclared
    /// configuration name, an empty intent list, too many names and other
    /// invalid names are refused before anything changes.
    pub fn set_optional_content_configuration_intent(
        &mut self,
        name: &str,
        intent: &OptionalContentConfigurationIntent,
    ) -> Result<()> {
        validate_config_name(name)?;
        let intents = validate_intents(intent)?;
        self.atomic(|edit| {
            let Some(mut state) = load(edit)? else {
                return Err(Error::form(
                    "the optional content configuration is not declared",
                ));
            };
            update_named_configuration(edit, &mut state.properties, name, intents.as_deref())?;
            save(edit, state)
        })
    }

    /// Remove `/Intent` from the named configuration in `/OCProperties
    /// /Configs` (§8.11.4.3, Table 99).
    ///
    /// Removing the key restores the standard default intent, `View`. Other
    /// keys of the configuration, every other configuration and the `/D`
    /// default configuration are preserved; an empty, over-long or undeclared
    /// configuration name is refused before anything changes.
    pub fn clear_optional_content_configuration_intent(&mut self, name: &str) -> Result<()> {
        validate_config_name(name)?;
        self.atomic(|edit| {
            let Some(mut state) = load(edit)? else {
                return Err(Error::form(
                    "the optional content configuration is not declared",
                ));
            };
            update_named_configuration(edit, &mut state.properties, name, None)?;
            save(edit, state)
        })
    }

    /// Set the `/Intent` of the `/D` default configuration (§8.11.4.3,
    /// Table 99).
    ///
    /// The same name validation as
    /// [`set_optional_content_configuration_intent`](Self::set_optional_content_configuration_intent)
    /// applies. `/OCGs`, every other key of `/OCProperties` and `/D`, the
    /// indirect `/D` object and the `/Configs` list are preserved; a missing
    /// `/D` is created with `/BaseState /ON`. A document without
    /// `/OCProperties` is refused before anything changes.
    pub fn set_optional_content_default_intent(
        &mut self,
        intent: &OptionalContentConfigurationIntent,
    ) -> Result<()> {
        let intents = validate_intents(intent)?;
        self.atomic(|edit| {
            let Some(mut state) = load(edit)? else {
                return Err(Error::form(
                    "the catalog declares no optional content groups",
                ));
            };
            update_default(edit, &mut state.properties, |_, config| {
                apply_intent(config, intents.as_deref());
                Ok(())
            })?;
            save(edit, state)
        })
    }

    /// Remove `/Intent` from the `/D` default configuration (§8.11.4.3,
    /// Table 99).
    ///
    /// Removing the key restores the standard default intent, `View`. `/OCGs`,
    /// every other key of `/OCProperties` and `/D`, the indirect `/D` object
    /// and the `/Configs` list are preserved; a missing `/D` is created with
    /// `/BaseState /ON`. A document without `/OCProperties` is refused before
    /// anything changes.
    pub fn clear_optional_content_default_intent(&mut self) -> Result<()> {
        self.atomic(|edit| {
            let Some(mut state) = load(edit)? else {
                return Err(Error::form(
                    "the catalog declares no optional content groups",
                ));
            };
            update_default(edit, &mut state.properties, |_, config| {
                config.remove(b"Intent");
                Ok(())
            })?;
            save(edit, state)
        })
    }
}

//! Named optional content configuration authoring (§8.11.4.3).

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::vec::Vec;

use super::oc_properties::{group_ids, load, save};
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::named_destination_write::text_string;
use crate::object::{Dictionary, Object, ObjectId};
use crate::oc_config::OptionalContentConfiguration;
use crate::optional_content::OptionalContentBaseState;

const MAX_CONFIGURATIONS: usize = 4096;

fn state_name(state: OptionalContentBaseState) -> &'static str {
    match state {
        OptionalContentBaseState::On => "ON",
        OptionalContentBaseState::Off => "OFF",
        OptionalContentBaseState::Unchanged => "Unchanged",
    }
}

fn validate_lists(ids: &[ObjectId], other: &[ObjectId], list: &str) -> Result<Vec<Object>> {
    if ids.len() > MAX_CONFIGURATIONS {
        return Err(Error::TooMany {
            what: "an optional content configuration /ON or /OFF array",
            limit: MAX_CONFIGURATIONS,
        });
    }
    let mut seen = BTreeSet::new();
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        if !seen.insert(id.number) {
            return Err(Error::form(format!(
                "optional content group {} is listed twice in /{list}",
                id.number
            )));
        }
        if let Some(other) = other.iter().find(|other| other.number == id.number) {
            return Err(Error::form(format!(
                "optional content group {} cannot be both on and off",
                other.number
            )));
        }
        out.push(Object::Reference(*id));
    }
    Ok(out)
}

fn canonicalize(declared: &[ObjectId], ids: &[ObjectId], list: &str) -> Result<Vec<ObjectId>> {
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        let canonical = declared
            .iter()
            .copied()
            .find(|group| group.number == id.number)
            .ok_or_else(|| {
                Error::form(format!(
                    "optional content group {} in /{list} is not declared",
                    id.number
                ))
            })?;
        out.push(canonical);
    }
    Ok(out)
}

fn configuration_dictionary(
    configuration: &OptionalContentConfiguration,
    on: Vec<Object>,
    off: Vec<Object>,
) -> Result<Dictionary> {
    let mut dict = Dictionary::new();
    dict.insert("Name", text_string(&configuration.name)?);
    dict.insert(
        "BaseState",
        Object::Name(state_name(configuration.base_state).as_bytes().to_vec()),
    );
    if !on.is_empty() {
        dict.insert("ON", Object::Array(on));
    }
    if !off.is_empty() {
        dict.insert("OFF", Object::Array(off));
    }
    Ok(dict)
}

fn set_selected(
    edit: &mut MutableDocument,
    properties: &mut Dictionary,
    selected: Option<&str>,
) -> Result<()> {
    match properties.get(b"D").cloned() {
        Some(Object::Dictionary(mut config)) => {
            match selected {
                Some(name) => {
                    config.insert("AS", Object::name(name.as_bytes()));
                }
                None => {
                    config.remove(b"AS");
                }
            }
            properties.insert("D", Object::Dictionary(config));
            Ok(())
        }
        Some(Object::Reference(id)) => {
            let mut config = edit
                .get_object(id)?
                .as_dict()
                .cloned()
                .ok_or_else(|| Error::malformed("/OCProperties /D must be a dictionary"))?;
            match selected {
                Some(name) => {
                    config.insert("AS", Object::name(name.as_bytes()));
                }
                None => {
                    config.remove(b"AS");
                }
            }
            edit.set_object(id, Object::Dictionary(config));
            Ok(())
        }
        Some(Object::Null) | None => {
            if let Some(name) = selected {
                let mut config = Dictionary::new();
                config.insert("BaseState", Object::name("ON"));
                config.insert("AS", Object::name(name.as_bytes()));
                properties.insert("D", Object::Dictionary(config));
            }
            Ok(())
        }
        Some(_) => Err(Error::malformed("/OCProperties /D must be a dictionary")),
    }
}

impl MutableDocument {
    /// Replace the named configurations in `/OCProperties /Configs` and select
    /// one through `/D /AS` (§8.11.4.3).
    ///
    /// Each configuration is written with `/Name`, `/BaseState`, `/ON` and
    /// `/OFF`; `selected` names the configuration `/D /AS` selects or `None`
    /// clears it. Unrelated entries of `/OCProperties` and `/D` are
    /// preserved. Empty or duplicate names, undeclared group ids, duplicates
    /// or overlaps in `/ON` and `/OFF`, an unknown selected name and more
    /// than 4096 configurations are refused before anything changes.
    pub fn set_optional_content_configurations(
        &mut self,
        configurations: &[OptionalContentConfiguration],
        selected: Option<&str>,
    ) -> Result<()> {
        if configurations.len() > MAX_CONFIGURATIONS {
            return Err(Error::TooMany {
                what: "optional content configurations",
                limit: MAX_CONFIGURATIONS,
            });
        }
        let mut names: Vec<&str> = Vec::with_capacity(configurations.len());
        for configuration in configurations {
            if configuration.name.is_empty() {
                return Err(Error::form(
                    "an optional content configuration name must not be empty",
                ));
            }
            crate::caps::check_text(&configuration.name)?;
            if names.contains(&configuration.name.as_str()) {
                return Err(Error::form(
                    "optional content configurations need unique names",
                ));
            }
            names.push(&configuration.name);
        }
        if let Some(name) = selected {
            if name.is_empty() {
                return Err(Error::form(
                    "a selected optional content configuration name must not be empty",
                ));
            }
            crate::caps::check_text(name)?;
            if !names.contains(&name) {
                return Err(Error::form(
                    "the selected optional content configuration is not declared",
                ));
            }
        }
        if configurations.is_empty() && selected.is_none() {
            let Some(mut state) = load(self)? else {
                return Ok(());
            };
            self.atomic(|edit| {
                state.properties.remove(b"Configs");
                set_selected(edit, &mut state.properties, None)?;
                save(edit, state)
            })?;
            return Ok(());
        }
        self.atomic(|edit| {
            let Some(mut state) = load(edit)? else {
                return Err(Error::form(
                    "the catalog declares no optional content groups",
                ));
            };
            let declared = group_ids(edit, &state.properties)?;
            if declared.is_empty() {
                return Err(Error::form(
                    "the catalog declares no optional content groups",
                ));
            }
            let mut configs = Vec::with_capacity(configurations.len());
            for configuration in configurations {
                let on_ids = canonicalize(&declared, &configuration.on, "ON")?;
                let off_ids = canonicalize(&declared, &configuration.off, "OFF")?;
                let on = validate_lists(&on_ids, &off_ids, "ON")?;
                let off = validate_lists(&off_ids, &on_ids, "OFF")?;
                configs.push(Object::Dictionary(configuration_dictionary(
                    configuration,
                    on,
                    off,
                )?));
            }
            let configs = if configs.is_empty() {
                None
            } else {
                Some(Object::Array(configs))
            };
            match configs {
                Some(configs) => {
                    state.properties.insert("Configs", configs);
                }
                None => {
                    state.properties.remove(b"Configs");
                }
            }
            set_selected(edit, &mut state.properties, selected)?;
            save(edit, state)
        })
    }

    /// Remove `/OCProperties /Configs` and the `/D /AS` selection
    /// (§8.11.4.3).
    pub fn clear_optional_content_configurations(&mut self) -> Result<()> {
        self.set_optional_content_configurations(&[], None)
    }
}

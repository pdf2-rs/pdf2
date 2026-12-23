//! Optional content default configuration authoring (§8.11.4.3).

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::vec::Vec;

use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::optional_content::{OptionalContentBaseState, OptionalContentDefault};

const MAX_OC_AUTHORING_ENTRIES: usize = 4096;

fn state_name(state: OptionalContentBaseState) -> &'static str {
    match state {
        OptionalContentBaseState::On => "ON",
        OptionalContentBaseState::Off => "OFF",
        OptionalContentBaseState::Unchanged => "Unchanged",
    }
}

fn ordered_references(
    ids: &[ObjectId],
    configured: &[ObjectId],
    list: &str,
) -> Result<Vec<Object>> {
    if ids.len() > MAX_OC_AUTHORING_ENTRIES {
        return Err(Error::TooMany {
            what: "an optional content /ON or /OFF array",
            limit: MAX_OC_AUTHORING_ENTRIES,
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
        if let Some(other) = configured.iter().find(|other| other.number == id.number) {
            return Err(Error::form(format!(
                "optional content group {} cannot be both on and off",
                other.number
            )));
        }
        out.push(Object::Reference(*id));
    }
    Ok(out)
}

fn apply_configuration(
    config: &mut Dictionary,
    base_state: OptionalContentBaseState,
    on: Vec<Object>,
    off: Vec<Object>,
) {
    config.insert(
        "BaseState",
        Object::Name(state_name(base_state).as_bytes().to_vec()),
    );
    if on.is_empty() {
        config.remove(b"ON");
    } else {
        config.insert("ON", Object::Array(on));
    }
    if off.is_empty() {
        config.remove(b"OFF");
    } else {
        config.insert("OFF", Object::Array(off));
    }
}

impl MutableDocument {
    /// Replace the `/D` default configuration of the catalog's `/OCProperties`
    /// (§8.11.4.3).
    ///
    /// `/BaseState`, `/ON` and `/OFF` are updated while `/OCGs` and every
    /// other key of `/OCProperties` and `/D` are preserved. Each listed group
    /// id must match a declared `/OCGs` entry, may appear at most once in each
    /// list and may not appear in both; unknown ids, duplicates, overlaps,
    /// more than 4096 entries and a document with no optional content groups
    /// are refused before anything changes.
    pub fn set_optional_content_default(
        &mut self,
        configuration: &OptionalContentDefault,
    ) -> Result<()> {
        let content = self
            .base()
            .optional_content()?
            .ok_or_else(|| Error::form("the catalog declares no optional content groups"))?;
        if content.groups.is_empty() {
            return Err(Error::form(
                "the catalog declares no optional content groups",
            ));
        }
        let canonical = |id: &ObjectId, list: &str| -> Result<ObjectId> {
            content
                .groups
                .iter()
                .find(|group| group.id.number == id.number)
                .map(|group| group.id)
                .ok_or_else(|| {
                    Error::form(format!(
                        "optional content group {} in /{list} is not declared",
                        id.number
                    ))
                })
        };
        let mut on_ids = Vec::with_capacity(configuration.on.len());
        for id in &configuration.on {
            on_ids.push(canonical(id, "ON")?);
        }
        let mut off_ids = Vec::with_capacity(configuration.off.len());
        for id in &configuration.off {
            off_ids.push(canonical(id, "OFF")?);
        }
        let on = ordered_references(&on_ids, &off_ids, "ON")?;
        let off = ordered_references(&off_ids, &on_ids, "OFF")?;

        let root_id = match self.base().trailer().get(b"Root") {
            Some(Object::Reference(id)) => *id,
            _ => return Err(Error::malformed("/Root must be an indirect object")),
        };
        let mut catalog = self
            .get_object(root_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))?;
        let Some(properties_value) = catalog.get(b"OCProperties").cloned() else {
            return Err(Error::form(
                "the catalog declares no optional content groups",
            ));
        };
        match properties_value {
            Object::Reference(properties_id) => {
                let mut properties = self
                    .get_object(properties_id)?
                    .as_dict()
                    .cloned()
                    .ok_or_else(|| Error::malformed("/OCProperties must be a dictionary"))?;
                self.update_default_configuration(
                    &mut properties,
                    configuration.base_state,
                    on,
                    off,
                )?;
                self.set_object(properties_id, Object::Dictionary(properties));
            }
            Object::Dictionary(mut properties) => {
                self.update_default_configuration(
                    &mut properties,
                    configuration.base_state,
                    on,
                    off,
                )?;
                catalog.insert("OCProperties", Object::Dictionary(properties));
                self.set_object(root_id, Object::Dictionary(catalog));
            }
            _ => return Err(Error::malformed("/OCProperties must be a dictionary")),
        }
        Ok(())
    }

    fn update_default_configuration(
        &mut self,
        properties: &mut Dictionary,
        base_state: OptionalContentBaseState,
        on: Vec<Object>,
        off: Vec<Object>,
    ) -> Result<()> {
        match properties.get(b"D").cloned() {
            None | Some(Object::Null) => {
                let mut config = Dictionary::new();
                apply_configuration(&mut config, base_state, on, off);
                properties.insert("D", Object::Dictionary(config));
                Ok(())
            }
            Some(Object::Dictionary(mut config)) => {
                apply_configuration(&mut config, base_state, on, off);
                properties.insert("D", Object::Dictionary(config));
                Ok(())
            }
            Some(Object::Reference(config_id)) => {
                let mut config = self
                    .get_object(config_id)?
                    .as_dict()
                    .cloned()
                    .ok_or_else(|| Error::malformed("/OCProperties /D must be a dictionary"))?;
                apply_configuration(&mut config, base_state, on, off);
                self.set_object(config_id, Object::Dictionary(config));
                Ok(())
            }
            Some(_) => Err(Error::malformed("/OCProperties /D must be a dictionary")),
        }
    }
}

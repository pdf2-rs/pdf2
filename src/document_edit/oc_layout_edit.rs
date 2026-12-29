//! Optional content configuration layout authoring (§8.11.4.3, Table 100).

use alloc::vec::Vec;

use super::oc_properties::{group_ids, load, save, update_default};
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::oc_config_layout::{OcOrderEntry, OptionalContentLayout, OptionalContentListMode};
use crate::oc_config_layout_rules::{canonicalize_layout, validate_layout};
use crate::optional_content::MAX_OC_STRING_BYTES;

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

fn config_name(edit: &MutableDocument, dict: &Dictionary) -> Result<alloc::string::String> {
    let Some(value) = dict.get(b"Name") else {
        return Err(Error::malformed(
            "an optional content configuration needs a /Name",
        ));
    };
    match resolve(edit, value)? {
        Object::String(string) => {
            let text = string.text_value();
            if text.len() > MAX_OC_STRING_BYTES {
                return Err(Error::TooMany {
                    what: "an optional content configuration name",
                    limit: MAX_OC_STRING_BYTES,
                });
            }
            Ok(text)
        }
        _ => Err(Error::malformed(
            "an optional content configuration /Name must be a string",
        )),
    }
}

fn order_object(entries: &[OcOrderEntry]) -> Object {
    let mut out = Vec::with_capacity(entries.len());
    for entry in entries {
        out.push(match entry {
            OcOrderEntry::Group(id) => Object::Reference(*id),
            OcOrderEntry::Array(nested) => order_object(nested),
        });
    }
    Object::Array(out)
}

fn references(ids: &[ObjectId]) -> Object {
    Object::Array(ids.iter().map(|id| Object::Reference(*id)).collect())
}

fn apply_layout(config: &mut Dictionary, layout: &OptionalContentLayout) {
    if layout.order.is_empty() {
        config.remove(b"Order");
    } else {
        config.insert("Order", order_object(&layout.order));
    }
    if layout.rbgroups.is_empty() {
        config.remove(b"RBGroups");
    } else {
        let groups: Vec<Object> = layout
            .rbgroups
            .iter()
            .map(|group| references(group))
            .collect();
        config.insert("RBGroups", Object::Array(groups));
    }
    if layout.locked.is_empty() {
        config.remove(b"Locked");
    } else {
        config.insert("Locked", references(&layout.locked));
    }
    match layout.list_mode {
        OptionalContentListMode::AllPages => {
            config.remove(b"ListMode");
        }
        OptionalContentListMode::VisiblePages => {
            config.insert("ListMode", Object::name("VisiblePages"));
        }
    }
}

fn update_config_entries(
    edit: &mut MutableDocument,
    entries: &mut [Object],
    name: &str,
    layout: &OptionalContentLayout,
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
            apply_layout(&mut dict, layout);
            edit.set_object(id, Object::Dictionary(dict));
        }
        Object::Dictionary(mut dict) => {
            apply_layout(&mut dict, layout);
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
    layout: &OptionalContentLayout,
) -> Result<()> {
    let Some(value) = properties.get(b"Configs").cloned() else {
        return Err(Error::form(
            "the optional content configuration is not declared",
        ));
    };
    match value {
        Object::Array(mut entries) => {
            update_config_entries(edit, &mut entries, name, layout)?;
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
            update_config_entries(edit, &mut entries, name, layout)?;
            edit.set_object(id, Object::Array(entries));
            Ok(())
        }
        Object::Null => Err(Error::form(
            "the optional content configuration is not declared",
        )),
        _ => Err(Error::malformed("/OCProperties /Configs must be an array")),
    }
}

impl MutableDocument {
    /// Write `/Order`, `/RBGroups`, `/Locked` and `/ListMode` into the named
    /// configuration in `/OCProperties /Configs` (§8.11.4.3).
    ///
    /// Only those four keys of the named configuration change; its `/Name`,
    /// `/BaseState`, `/ON`, `/OFF`, `/AS` and any other entries, every other
    /// configuration and the `/D` default configuration are preserved. Group
    /// ids are canonicalized to the declared `/OCGs` generation and must be
    /// declared; duplicates in `/Order` or `/Locked`, overlaps between
    /// `/RBGroups` groups, `/Order` nesting deeper than 64 levels, more than
    /// 4096 layout entries and an unknown configuration name are refused
    /// before anything changes.
    pub fn set_optional_content_configuration_layout(
        &mut self,
        name: &str,
        layout: &OptionalContentLayout,
    ) -> Result<()> {
        if name.is_empty() {
            return Err(Error::form(
                "an optional content configuration name must not be empty",
            ));
        }
        crate::caps::check_text(name)?;
        validate_layout(layout)?;
        self.atomic(|edit| {
            let Some(mut state) = load(edit)? else {
                return Err(Error::form(
                    "the optional content configuration is not declared",
                ));
            };
            let declared = group_ids(edit, &state.properties)?;
            let layout = canonicalize_layout(&declared, layout)?;
            update_named_configuration(edit, &mut state.properties, name, &layout)?;
            save(edit, state)
        })
    }

    /// Write `/Order`, `/RBGroups`, `/Locked` and `/ListMode` into the `/D`
    /// default configuration (§8.11.4.3).
    ///
    /// `/OCGs`, every other key of `/OCProperties` and `/D`, and the `/Configs`
    /// list are preserved. Group ids are canonicalized to the declared `/OCGs`
    /// generation and must be declared; duplicates in `/Order` or `/Locked`,
    /// overlaps between `/RBGroups` groups, `/Order` nesting deeper than 64
    /// levels, more than 4096 layout entries and a document with no optional
    /// content groups are refused before anything changes.
    pub fn set_optional_content_default_layout(
        &mut self,
        layout: &OptionalContentLayout,
    ) -> Result<()> {
        validate_layout(layout)?;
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
            let layout = canonicalize_layout(&declared, layout)?;
            update_default(edit, &mut state.properties, |_, config| {
                apply_layout(config, &layout);
                Ok(())
            })?;
            save(edit, state)
        })
    }
}

//! Optional content configuration usage application authoring (§8.11.4.3,
//! Tables 100 and 101).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::authoring_text::name_bytes;
use super::oc_properties::{group_ids, load, save};
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::oc_usage_application::OptionalContentUsageApplication;
use crate::optional_content::{MAX_OC_CONFIG_ENTRIES, MAX_OC_ENTRIES};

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

fn validate_applications(apps: &[OptionalContentUsageApplication]) -> Result<()> {
    if apps.len() > MAX_OC_ENTRIES {
        return Err(Error::TooMany {
            what: "optional content usage applications",
            limit: MAX_OC_ENTRIES,
        });
    }
    let mut total = 0usize;
    for app in apps {
        if app.event.is_empty() {
            return Err(Error::form(
                "an optional content usage application /Event must not be empty",
            ));
        }
        name_bytes(
            &app.event,
            "an optional content usage application /Event must not be empty or contain NUL",
        )?;
        if app.categories.len() > MAX_OC_ENTRIES {
            return Err(Error::TooMany {
                what: "an optional content usage application /Category array",
                limit: MAX_OC_ENTRIES,
            });
        }
        if app.groups.len() > MAX_OC_ENTRIES {
            return Err(Error::TooMany {
                what: "an optional content usage application /OCGs array",
                limit: MAX_OC_ENTRIES,
            });
        }
        total = total
            .checked_add(app.categories.len())
            .and_then(|total| total.checked_add(app.groups.len()))
            .unwrap_or(usize::MAX);
        if total > MAX_OC_CONFIG_ENTRIES {
            return Err(Error::TooMany {
                what: "optional content usage application list entries",
                limit: MAX_OC_CONFIG_ENTRIES,
            });
        }
        for category in &app.categories {
            if category.is_empty() {
                return Err(Error::form(
                    "an optional content usage application /Category name must not be empty",
                ));
            }
            name_bytes(
                category,
                "an optional content usage application /Category name must not be empty or contain NUL",
            )?;
        }
    }
    Ok(())
}

fn canonicalize_groups(declared: &[ObjectId], ids: &[ObjectId]) -> Result<Vec<ObjectId>> {
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        let canonical = declared
            .iter()
            .copied()
            .find(|group| group.number == id.number)
            .ok_or_else(|| {
                Error::form(format!(
                    "optional content group {} in a usage application is not declared",
                    id.number
                ))
            })?;
        out.push(canonical);
    }
    Ok(out)
}

fn application_dictionary(app: &OptionalContentUsageApplication) -> Object {
    let mut dict = Dictionary::new();
    dict.insert("Event", Object::name(app.event.as_bytes()));
    if !app.categories.is_empty() {
        let categories: Vec<Object> = app
            .categories
            .iter()
            .map(|category| Object::name(category.as_bytes()))
            .collect();
        dict.insert("Category", Object::Array(categories));
    }
    if !app.groups.is_empty() {
        let groups: Vec<Object> = app.groups.iter().map(|id| Object::Reference(*id)).collect();
        dict.insert("OCGs", Object::Array(groups));
    }
    Object::Dictionary(dict)
}

fn apply_usage(dict: &mut Dictionary, apps: Option<&[OptionalContentUsageApplication]>) {
    match apps {
        Some(apps) => {
            let entries: Vec<Object> = apps.iter().map(application_dictionary).collect();
            dict.insert("AS", Object::Array(entries));
        }
        None => {
            dict.remove(b"AS");
        }
    }
}

fn update_config_entries(
    edit: &mut MutableDocument,
    entries: &mut [Object],
    name: &str,
    apps: Option<&[OptionalContentUsageApplication]>,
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
            apply_usage(&mut dict, apps);
            edit.set_object(id, Object::Dictionary(dict));
        }
        Object::Dictionary(mut dict) => {
            apply_usage(&mut dict, apps);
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
    apps: Option<&[OptionalContentUsageApplication]>,
) -> Result<()> {
    let Some(value) = properties.get(b"Configs").cloned() else {
        return Err(Error::form(
            "the optional content configuration is not declared",
        ));
    };
    match value {
        Object::Array(mut entries) => {
            update_config_entries(edit, &mut entries, name, apps)?;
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
            update_config_entries(edit, &mut entries, name, apps)?;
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
    /// Set or clear the `/AS` usage application array of the named
    /// configuration in `/OCProperties /Configs` (§8.11.4.3).
    ///
    /// `Some(apps)` writes each application as a dictionary with `/Event`, an
    /// optional `/Category` array of names and an optional `/OCGs` array of
    /// indirect group references; `None` removes `/AS`. Only `/AS` of the named
    /// configuration changes; its other keys, every other configuration and
    /// the `/D` default configuration are preserved. Empty or oversized event
    /// and category names, empty event names, more than 4096 applications,
    /// more than 4096 category or group entries per application, more than
    /// 65536 list entries in total, undeclared group ids and an unknown
    /// configuration name are refused before anything changes.
    pub fn set_optional_content_usage_applications(
        &mut self,
        config_name: &str,
        apps: Option<&[OptionalContentUsageApplication]>,
    ) -> Result<()> {
        if config_name.is_empty() {
            return Err(Error::form(
                "an optional content configuration name must not be empty",
            ));
        }
        crate::caps::check_text(config_name)?;
        if let Some(apps) = apps {
            validate_applications(apps)?;
        }
        self.atomic(|edit| {
            let Some(mut state) = load(edit)? else {
                return Err(Error::form(
                    "the optional content configuration is not declared",
                ));
            };
            let apps = match apps {
                Some(apps) => {
                    let declared = group_ids(edit, &state.properties)?;
                    let mut canonical = Vec::with_capacity(apps.len());
                    for app in apps {
                        let groups = canonicalize_groups(&declared, &app.groups)?;
                        canonical.push(OptionalContentUsageApplication {
                            event: app.event.clone(),
                            categories: app.categories.clone(),
                            groups,
                        });
                    }
                    Some(canonical)
                }
                None => None,
            };
            update_named_configuration(edit, &mut state.properties, config_name, apps.as_deref())?;
            save(edit, state)
        })
    }
}

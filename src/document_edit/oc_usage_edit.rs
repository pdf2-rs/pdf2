//! Optional-content group `/Usage` authoring (8.11.4.4).

use super::oc_group_edit::find_group;
use super::oc_properties::{group_ids, load};
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::named_destination_write::text_string;
use crate::object::{Dictionary, Object, ObjectId};
use crate::oc_usage::{
    OptionalContentUsage, OptionalContentUsageState, OptionalContentUsageUser,
    OptionalContentUsageUserType,
};
use crate::optional_content::MAX_OC_ENTRIES;

fn state_name(state: OptionalContentUsageState) -> &'static str {
    match state {
        OptionalContentUsageState::On => "ON",
        OptionalContentUsageState::Off => "OFF",
    }
}

fn usage_dictionary(usage: &OptionalContentUsage) -> Result<Dictionary> {
    let mut view = Dictionary::new();
    view.insert("ViewState", Object::name(state_name(usage.view_state)));
    let mut print = Dictionary::new();
    print.insert("PrintState", Object::name(state_name(usage.print_state)));
    let mut export = Dictionary::new();
    export.insert("ExportState", Object::name(state_name(usage.export_state)));
    let mut dict = Dictionary::new();
    dict.insert("View", Object::Dictionary(view));
    dict.insert("Print", Object::Dictionary(print));
    dict.insert("Export", Object::Dictionary(export));
    if let Some(info) = &usage.creator_info {
        let mut creator = Dictionary::new();
        creator.insert("Creator", text_string(&info.creator)?);
        if let Some(producer) = &info.producer {
            creator.insert("Producer", text_string(producer)?);
        }
        if let Some(date) = &info.creation_date {
            creator.insert("CreationDate", text_string(date)?);
        }
        dict.insert("CreatorInfo", Object::Dictionary(creator));
    }
    if let Some(language) = &usage.language {
        dict.insert("Language", text_string(language)?);
    }
    if let Some(page_element) = &usage.page_element {
        dict.insert("PageElement", text_string(page_element)?);
    }
    Ok(dict)
}

fn user_type_name(user_type: OptionalContentUsageUserType) -> &'static str {
    match user_type {
        OptionalContentUsageUserType::Individual => "Ind",
        OptionalContentUsageUserType::Title => "Ttl",
        OptionalContentUsageUserType::Organization => "Org",
    }
}

fn user_dictionary(user: &OptionalContentUsageUser) -> Result<Dictionary> {
    if user.names.is_empty() {
        return Err(Error::form(
            "an optional content usage /User must list at least one name",
        ));
    }
    if user.names.len() > MAX_OC_ENTRIES {
        return Err(Error::TooMany {
            what: "optional content usage /User /Name entries",
            limit: MAX_OC_ENTRIES,
        });
    }
    for name in &user.names {
        if name.is_empty() {
            return Err(Error::form(
                "an optional content usage /User name must not be empty",
            ));
        }
        crate::caps::check_text(name)?;
    }
    let name = match user.names.as_slice() {
        [single] => text_string(single)?,
        names => {
            let mut entries = alloc::vec::Vec::with_capacity(names.len());
            for name in names {
                entries.push(text_string(name)?);
            }
            Object::Array(entries)
        }
    };
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name(user_type_name(user.user_type)));
    dict.insert("Name", name);
    Ok(dict)
}

fn usage_for_edit(edit: &MutableDocument, dict: &Dictionary) -> Result<Option<Dictionary>> {
    let Some(value) = dict.get(b"Usage") else {
        return Ok(None);
    };
    let mut current = value.clone();
    let mut path: alloc::vec::Vec<u32> = alloc::vec::Vec::new();
    loop {
        match current {
            Object::Reference(id) => {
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
            Object::Dictionary(usage) => return Ok(Some(usage)),
            Object::Null => return Ok(None),
            _ => {
                return Err(Error::malformed(
                    "an optional content group /Usage must be a dictionary",
                ));
            }
        }
    }
}

impl MutableDocument {
    /// Set or clear one optional-content group's `/Usage` dictionary
    /// (8.11.4.4).
    ///
    /// The group must be declared in `/OCProperties /OCGs`; an undeclared id
    /// is refused. `Some` writes `/View /ViewState`, `/Print /PrintState`,
    /// `/Export /ExportState`, and the optional `/CreatorInfo`, `/Language`
    /// and `/PageElement` entries; `None` removes `/Usage`. Every other key
    /// of the group dictionary is preserved. Text past the 4096-byte cap and
    /// documents without optional-content groups are refused, and the group
    /// is left unchanged when any entry is refused.
    pub fn set_optional_content_group_usage(
        &mut self,
        id: ObjectId,
        usage: Option<&OptionalContentUsage>,
    ) -> Result<()> {
        let usage = match usage {
            Some(usage) => Some(usage_dictionary(usage)?),
            None => None,
        };
        self.atomic(|edit| {
            let Some(state) = load(edit)? else {
                return Err(Error::form(
                    "the catalog declares no optional content groups",
                ));
            };
            let ids = group_ids(edit, &state.properties)?;
            let canonical = find_group(&ids, id)?;
            let mut dict = edit
                .get_object(canonical)?
                .as_dict()
                .cloned()
                .ok_or_else(|| Error::form("an optional content group must be a dictionary"))?;
            match &usage {
                Some(usage) => {
                    dict.insert("Usage", Object::Dictionary(usage.clone()));
                }
                None => {
                    dict.remove(b"Usage");
                }
            }
            edit.set_object(canonical, Object::Dictionary(dict));
            Ok(())
        })
    }

    /// Set or clear one optional-content group's `/Usage /User` dictionary
    /// (8.11.4.4, Table 100).
    ///
    /// The group must be declared in `/OCProperties /OCGs`; an undeclared id
    /// is refused. `Some` writes `/Type` (`/Ind`, `/Ttl` or `/Org`) and
    /// `/Name` (one name as a text string, several as an array); `None`
    /// removes `/User`. Every other `/Usage` entry and every other key of the
    /// group dictionary is preserved, and `/Usage` is removed when clearing
    /// leaves it empty. An empty name list, empty names, more than 4096 names
    /// and text past the 4096-byte cap are refused before anything changes,
    /// and documents without optional-content groups are refused.
    pub fn set_optional_content_group_usage_user(
        &mut self,
        id: ObjectId,
        user: Option<&OptionalContentUsageUser>,
    ) -> Result<()> {
        let user = match user {
            Some(user) => Some(user_dictionary(user)?),
            None => None,
        };
        self.atomic(|edit| {
            let Some(state) = load(edit)? else {
                return Err(Error::form(
                    "the catalog declares no optional content groups",
                ));
            };
            let ids = group_ids(edit, &state.properties)?;
            let canonical = find_group(&ids, id)?;
            let mut dict = edit
                .get_object(canonical)?
                .as_dict()
                .cloned()
                .ok_or_else(|| Error::form("an optional content group must be a dictionary"))?;
            let usage = usage_for_edit(edit, &dict)?;
            match (usage, &user) {
                (Some(mut usage), Some(user)) => {
                    usage.insert("User", Object::Dictionary(user.clone()));
                    dict.insert("Usage", Object::Dictionary(usage));
                }
                (None, Some(user)) => {
                    let mut usage = Dictionary::new();
                    usage.insert("User", Object::Dictionary(user.clone()));
                    dict.insert("Usage", Object::Dictionary(usage));
                }
                (Some(mut usage), None) => {
                    usage.remove(b"User");
                    if usage.is_empty() {
                        dict.remove(b"Usage");
                    } else {
                        dict.insert("Usage", Object::Dictionary(usage));
                    }
                }
                (None, None) => return Ok(()),
            }
            edit.set_object(canonical, Object::Dictionary(dict));
            Ok(())
        })
    }
}

fn resolve_usage_object(
    edit: &MutableDocument,
    object: &Object,
) -> Result<(Option<ObjectId>, Object)> {
    let mut current = object.clone();
    let mut target = None;
    let mut path = alloc::vec::Vec::new();
    loop {
        let Object::Reference(id) = current else {
            return Ok((target, current));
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
        target = Some(id);
        current = edit.get_object(id)?;
    }
}

fn validate_zoom(zoom: &crate::oc_usage::OptionalContentUsageZoom) -> Result<()> {
    if !zoom.min.is_finite() || zoom.min < 0.0 {
        return Err(Error::malformed(
            "optional content usage /Zoom /min must be a finite non-negative number",
        ));
    }
    if zoom.max.is_nan() || zoom.max < 0.0 {
        return Err(Error::malformed(
            "optional content usage /Zoom /max must be non-negative and finite or infinity",
        ));
    }
    if zoom.min > zoom.max {
        return Err(Error::malformed(
            "optional content usage /Zoom /min must not exceed /max",
        ));
    }
    Ok(())
}

fn zoom_dictionary(zoom: &crate::oc_usage::OptionalContentUsageZoom) -> Result<Dictionary> {
    validate_zoom(zoom)?;
    let mut dict = Dictionary::new();
    dict.insert("min", Object::Real(zoom.min));
    if zoom.max.is_finite() {
        dict.insert("max", Object::Real(zoom.max));
    }
    Ok(dict)
}

impl MutableDocument {
    /// Set or clear one optional-content group's `/Usage /Zoom` magnification
    /// range (§8.11.4.4, Table 100).
    ///
    /// The group must be declared in `/OCProperties /OCGs`; an undeclared id
    /// is refused. `Some` writes `/min` and, when the maximum is finite,
    /// `/max`; a maximum of [`f64::INFINITY`] leaves `/max` absent, which is
    /// the specification default. `None` removes `/Zoom`. Every other key of
    /// the `/Usage` dictionary and of the group dictionary is preserved.
    /// Non-finite `/min`, negative bounds, `/min` greater than `/max`, a
    /// malformed existing `/Usage` dictionary and documents without
    /// optional-content groups are refused before anything changes.
    pub fn set_optional_content_group_usage_zoom(
        &mut self,
        id: ObjectId,
        zoom: Option<&crate::oc_usage::OptionalContentUsageZoom>,
    ) -> Result<()> {
        let zoom = match zoom {
            Some(zoom) => Some(zoom_dictionary(zoom)?),
            None => None,
        };
        self.atomic(|edit| {
            let Some(state) = load(edit)? else {
                return Err(Error::form(
                    "the catalog declares no optional content groups",
                ));
            };
            let ids = group_ids(edit, &state.properties)?;
            let canonical = find_group(&ids, id)?;
            let mut group = edit
                .get_object(canonical)?
                .as_dict()
                .cloned()
                .ok_or_else(|| Error::form("an optional content group must be a dictionary"))?;
            let (usage_id, mut usage) = match group.get(b"Usage").cloned() {
                None => (None, None),
                Some(value) => match resolve_usage_object(edit, &value)? {
                    (_, Object::Null) => (None, None),
                    (id, Object::Dictionary(dict)) => (id, Some(dict)),
                    _ => {
                        return Err(Error::malformed(
                            "an optional content group /Usage must be a dictionary",
                        ));
                    }
                },
            };
            match zoom {
                Some(zoom) => {
                    let mut usage = usage.take().unwrap_or_else(Dictionary::new);
                    usage.insert("Zoom", Object::Dictionary(zoom));
                    if let Some(id) = usage_id {
                        edit.set_object(id, Object::Dictionary(usage));
                    } else {
                        group.insert("Usage", Object::Dictionary(usage));
                        edit.set_object(canonical, Object::Dictionary(group));
                    }
                }
                None => {
                    if let Some(mut usage) = usage.take()
                        && usage.remove(b"Zoom").is_some()
                    {
                        if let Some(id) = usage_id {
                            edit.set_object(id, Object::Dictionary(usage));
                        } else {
                            group.insert("Usage", Object::Dictionary(usage));
                            edit.set_object(canonical, Object::Dictionary(group));
                        }
                    }
                }
            }
            Ok(())
        })
    }
}

//! Optional-content group `/Usage` authoring (8.11.4.4).

use super::oc_group_edit::find_group;
use super::oc_properties::{group_ids, load};
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::named_destination_write::text_string;
use crate::object::{Dictionary, Object, ObjectId};
use crate::oc_usage::{OptionalContentUsage, OptionalContentUsageState};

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
}

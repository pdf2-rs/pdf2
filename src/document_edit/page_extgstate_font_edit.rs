//! Page `/Resources /ExtGState` font selection entry authoring (§8.4.5
//! Table 57).

use alloc::vec;

use crate::document_edit::authoring_text::name_bytes;
use crate::document_edit::page_extgstate_edit::{
    editable_page_resources, existing_state, extgstate_map, resolve_chain, store_resources,
};
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page_extgstate::MAX_EXTGSTATE_ENTRIES;
use crate::page_extgstate_font::{
    ExtGStateFontEntries, extgstate_font, validate_extgstate_font_dictionary,
    validate_extgstate_font_entries,
};

fn validate_font_reference(edit: &MutableDocument, id: ObjectId) -> Result<()> {
    validate_extgstate_font_dictionary(edit, &Object::Reference(id))
}

fn extgstate_map_with_font(edit: &MutableDocument, resources: &Dictionary) -> Result<Dictionary> {
    let states = extgstate_map(edit, resources)?;
    for (_, value) in states.iter() {
        if let Some(Object::Dictionary(state)) = resolve_chain(edit, value)? {
            extgstate_font(edit, &state)?;
        }
    }
    Ok(states)
}

fn existing_state_with_font(
    edit: &MutableDocument,
    states: &Dictionary,
    key: &[u8],
) -> Result<Option<Dictionary>> {
    let Some(state) = existing_state(edit, states, key)? else {
        return Ok(None);
    };
    extgstate_font(edit, &state)?;
    Ok(Some(state))
}

impl MutableDocument {
    /// Set the `/Font [font size]` font selection entry of the named
    /// `/ExtGState` resource on page `index` (§8.4.5 Table 57).
    ///
    /// `name` becomes the `/Resources /ExtGState` key and must be non-empty
    /// and at most 4096 bytes. [`ExtGStateFontEntries`] must supply both a
    /// font dictionary reference and a finite non-negative size, or neither:
    /// both `Some` writes `/Font [font size]`, both `None` removes `/Font`,
    /// and a half-supplied payload is refused. The referenced object must
    /// resolve to a font dictionary (a dictionary with `/Type /Font` or a
    /// `/Subtype` name). Validation happens before the document changes.
    /// Every other key of the named state, other `/ExtGState` entries and
    /// unrelated resources and page entries are preserved. The state,
    /// `/ExtGState` map and `/Resources` are written as page-local copies so
    /// pages sharing resources stay unchanged; a missing `/Resources` or
    /// `/ExtGState` is created. A direct page, an out-of-range index and
    /// malformed existing resources, maps or state entries are refused, and an
    /// `/ExtGState` map at its 4096-entry cap refuses a new name.
    pub fn set_page_ext_gstate_font(
        &mut self,
        index: usize,
        name: &str,
        entries: &ExtGStateFontEntries,
    ) -> Result<()> {
        let key = name_bytes(name, "an /ExtGState resource name must not be empty")?;
        validate_extgstate_font_entries(entries)?;
        if let Some(font) = entries.font {
            validate_font_reference(self, font)?;
        }
        let (page_id, page_dict, resources) = editable_page_resources(self, index)?;
        let mut states = extgstate_map_with_font(self, &resources)?;
        let mut state = match existing_state_with_font(self, &states, &key)? {
            Some(state) => state,
            None => {
                if states.entries().len() >= MAX_EXTGSTATE_ENTRIES {
                    return Err(Error::TooMany {
                        what: "/ExtGState entries",
                        limit: MAX_EXTGSTATE_ENTRIES,
                    });
                }
                Dictionary::new()
            }
        };
        match (entries.font, entries.font_size) {
            (Some(font), Some(size)) => {
                state.insert(
                    "Font",
                    Object::Array(vec![Object::Reference(font), Object::Real(size)]),
                );
            }
            _ => {
                state.remove(b"Font");
            }
        }
        if state.entries().len() > MAX_EXTGSTATE_ENTRIES {
            return Err(Error::TooMany {
                what: "an /ExtGState dictionary's entries",
                limit: MAX_EXTGSTATE_ENTRIES,
            });
        }
        states.insert(key, Object::Dictionary(state));
        store_resources(self, page_id, page_dict, resources, states);
        Ok(())
    }

    /// Clear the `/Font` entry from the named `/ExtGState` resource on page
    /// `index` (§8.4.5 Table 57).
    ///
    /// The name is validated like
    /// [`set_page_ext_gstate_font`](Self::set_page_ext_gstate_font). Every
    /// other key of the state, other `/ExtGState` entries and unrelated
    /// resources and page entries are preserved; the state entry is removed
    /// when no keys remain. An absent resource map, state or entry, or a state
    /// without `/Font`, is left untouched; malformed existing resources, maps
    /// or state entries are refused.
    pub fn clear_page_ext_gstate_font(&mut self, index: usize, name: &str) -> Result<()> {
        let key = name_bytes(name, "an /ExtGState resource name must not be empty")?;
        let (page_id, page_dict, resources) = editable_page_resources(self, index)?;
        let mut states = extgstate_map_with_font(self, &resources)?;
        let Some(mut state) = existing_state_with_font(self, &states, &key)? else {
            return Ok(());
        };
        if state.remove(b"Font").is_none() {
            return Ok(());
        }
        if state.entries().is_empty() {
            states.remove(&key);
        } else {
            states.insert(key, Object::Dictionary(state));
        }
        store_resources(self, page_id, page_dict, resources, states);
        Ok(())
    }
}

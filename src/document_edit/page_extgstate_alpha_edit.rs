//! Page `/Resources /ExtGState` stroking and non-stroking constant alpha
//! entry authoring (§8.4.5 Table 57).

use crate::document_edit::authoring_text::name_bytes;
use crate::document_edit::page_extgstate_edit::{
    editable_page_resources, existing_state, extgstate_map, store_resources,
};
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};
use crate::page_extgstate::{MAX_EXTGSTATE_ENTRIES, extgstate_resolve};
use crate::page_extgstate_alpha::{
    ExtGStateAlphaEntries, extgstate_non_stroking_alpha, extgstate_stroking_alpha,
    validate_extgstate_alpha_entries,
};

fn validated_states(edit: &MutableDocument, resources: &Dictionary) -> Result<Dictionary> {
    let states = extgstate_map(edit, resources)?;
    for (_, value) in states.iter() {
        if let Some(Object::Dictionary(state)) = extgstate_resolve(edit, value)? {
            extgstate_stroking_alpha(edit, &state)?;
            extgstate_non_stroking_alpha(edit, &state)?;
        }
    }
    Ok(states)
}

impl MutableDocument {
    /// Set the `/CA` stroking constant alpha and `/ca` non-stroking constant
    /// alpha of the named `/ExtGState` resource on page `index` (§8.4.5
    /// Table 57).
    ///
    /// `name` becomes the `/Resources /ExtGState` key and must be non-empty
    /// and at most 4096 bytes. A supplied
    /// [`ExtGStateAlphaEntries::stroking_alpha`] or
    /// [`ExtGStateAlphaEntries::non_stroking_alpha`] must be a finite number
    /// between 0 and 1 and is validated before the document changes; `None`
    /// removes that entry while preserving the other one. Every other key of
    /// the named state, other `/ExtGState` entries and unrelated resources and
    /// page entries are preserved. The state, `/ExtGState` map and
    /// `/Resources` are written as page-local copies so pages sharing
    /// resources stay unchanged; a missing `/Resources` or `/ExtGState` is
    /// created. A direct page, an out-of-range index and malformed existing
    /// resources, maps, states or alpha entries are refused, and an
    /// `/ExtGState` map at its 4096-entry cap refuses a new name.
    pub fn set_page_ext_gstate_alpha(
        &mut self,
        index: usize,
        name: &str,
        entries: &ExtGStateAlphaEntries,
    ) -> Result<()> {
        let key = name_bytes(name, "an /ExtGState resource name must not be empty")?;
        validate_extgstate_alpha_entries(entries)?;
        let (page_id, page_dict, resources) = editable_page_resources(self, index)?;
        let mut states = validated_states(self, &resources)?;
        let mut state = match existing_state(self, &states, &key)? {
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
        match entries.stroking_alpha {
            Some(value) => {
                state.insert("CA", Object::Real(value));
            }
            None => {
                state.remove(b"CA");
            }
        }
        match entries.non_stroking_alpha {
            Some(value) => {
                state.insert("ca", Object::Real(value));
            }
            None => {
                state.remove(b"ca");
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

    /// Clear the `/CA` and `/ca` entries from the named `/ExtGState` resource
    /// on page `index` (§8.4.5 Table 57).
    ///
    /// The name is validated like
    /// [`set_page_ext_gstate_alpha`](Self::set_page_ext_gstate_alpha). Every
    /// other key of the state, other `/ExtGState` entries and unrelated
    /// resources and page entries are preserved; the state entry is removed
    /// when no keys remain. An absent resource map, state or entry, or a state
    /// without `/CA` or `/ca`, is left untouched; malformed existing
    /// resources, maps, states or alpha entries are refused.
    pub fn clear_page_ext_gstate_alpha(&mut self, index: usize, name: &str) -> Result<()> {
        let key = name_bytes(name, "an /ExtGState resource name must not be empty")?;
        let (page_id, page_dict, resources) = editable_page_resources(self, index)?;
        let mut states = validated_states(self, &resources)?;
        let Some(mut state) = existing_state(self, &states, &key)? else {
            return Ok(());
        };
        let mut changed = false;
        for field in [b"CA".as_slice(), b"ca".as_slice()] {
            if state.remove(field).is_some() {
                changed = true;
            }
        }
        if !changed && !state.entries().is_empty() {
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

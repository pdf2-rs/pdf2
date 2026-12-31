//! Page `/Resources /ExtGState` blend mode entry authoring
//! (§8.4.5 Table 57).

use crate::document_edit::authoring_text::name_bytes;
use crate::document_edit::page_extgstate_edit::{
    editable_page_resources, existing_state, extgstate_map, store_resources,
};
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};
use crate::page_extgstate::{MAX_EXTGSTATE_ENTRIES, extgstate_resolve};
use crate::page_extgstate_blend::{
    ExtGStateBlendEntries, extgstate_blend, validate_extgstate_blend_entries,
};

fn validated_states(edit: &MutableDocument, resources: &Dictionary) -> Result<Dictionary> {
    let states = extgstate_map(edit, resources)?;
    for (_, value) in states.iter() {
        if let Some(Object::Dictionary(state)) = extgstate_resolve(edit, value)? {
            extgstate_blend(edit, &state)?;
        }
    }
    Ok(states)
}

impl MutableDocument {
    /// Set the `/BM` blend mode of the named `/ExtGState` resource on page
    /// `index` (§8.4.5 Table 57).
    ///
    /// `name` becomes the `/Resources /ExtGState` key and must be non-empty
    /// and at most 4096 bytes. A supplied
    /// [`ExtGStateBlendEntries::blend_mode`] must be one of the sixteen
    /// standard blend mode names and is validated before the document
    /// changes; `None` removes `/BM`. Every other key of the named state,
    /// other `/ExtGState` entries and unrelated resources and page entries
    /// are preserved. The state, `/ExtGState` map and `/Resources` are
    /// written as page-local copies so pages sharing resources stay
    /// unchanged; a missing `/Resources` or `/ExtGState` is created. A direct
    /// page, an out-of-range index and malformed existing resources, maps or
    /// state entries are refused, and an `/ExtGState` map at its 4096-entry
    /// cap refuses a new name.
    pub fn set_page_ext_gstate_blend(
        &mut self,
        index: usize,
        name: &str,
        entries: &ExtGStateBlendEntries,
    ) -> Result<()> {
        let key = name_bytes(name, "an /ExtGState resource name must not be empty")?;
        validate_extgstate_blend_entries(entries)?;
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
        extgstate_blend(self, &state)?;
        match &entries.blend_mode {
            Some(mode) => {
                state.insert("BM", Object::name(mode.as_str()));
            }
            None => {
                state.remove(b"BM");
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

    /// Clear the `/BM` entry from the named `/ExtGState` resource on page
    /// `index` (§8.4.5 Table 57).
    ///
    /// The name is validated like
    /// [`set_page_ext_gstate_blend`](Self::set_page_ext_gstate_blend). Every
    /// other key of the state, other `/ExtGState` entries and unrelated
    /// resources and page entries are preserved; the state entry is removed
    /// when no keys remain. An absent resource map, state or entry, or a
    /// state without `/BM`, is left untouched; malformed existing resources,
    /// maps or state entries are refused.
    pub fn clear_page_ext_gstate_blend(&mut self, index: usize, name: &str) -> Result<()> {
        let key = name_bytes(name, "an /ExtGState resource name must not be empty")?;
        let (page_id, page_dict, resources) = editable_page_resources(self, index)?;
        let mut states = validated_states(self, &resources)?;
        let Some(mut state) = existing_state(self, &states, &key)? else {
            return Ok(());
        };
        if state.remove(b"BM").is_none() {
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

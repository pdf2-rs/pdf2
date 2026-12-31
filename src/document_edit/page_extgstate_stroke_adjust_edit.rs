//! Page `/Resources /ExtGState` automatic stroke adjustment and smoothness
//! tolerance entry authoring (§8.4.5 Table 57).

use crate::document_edit::authoring_text::name_bytes;
use crate::document_edit::page_extgstate_edit::{
    editable_page_resources, existing_state, extgstate_map, store_resources,
};
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};
use crate::page_extgstate::MAX_EXTGSTATE_ENTRIES;
use crate::page_extgstate_stroke_adjust::{
    ExtGStateStrokeAdjustEntries, validate_extgstate_stroke_adjust_entries,
};

impl MutableDocument {
    /// Set the `/SA` automatic stroke adjustment flag and `/SM` smoothness
    /// tolerance of the named `/ExtGState` resource on page `index` (§8.4.5
    /// Table 57).
    ///
    /// `name` becomes the `/Resources /ExtGState` key and must be non-empty
    /// and at most 4096 bytes. A supplied
    /// [`ExtGStateStrokeAdjustEntries::smoothness`] must be a finite number
    /// between 0 and 1 and is validated before the document changes; `None`
    /// removes that entry. Every other key of the named state, other
    /// `/ExtGState` entries and unrelated resources and page entries are
    /// preserved. The state, `/ExtGState` map and `/Resources` are written as
    /// page-local copies so pages sharing resources stay unchanged; a missing
    /// `/Resources` or `/ExtGState` is created. A direct page, an out-of-range
    /// index and malformed existing resources, maps or state entries are
    /// refused, and an `/ExtGState` map at its 4096-entry cap refuses a new
    /// name.
    pub fn set_page_ext_gstate_stroke_adjust(
        &mut self,
        index: usize,
        name: &str,
        entries: &ExtGStateStrokeAdjustEntries,
    ) -> Result<()> {
        let key = name_bytes(name, "an /ExtGState resource name must not be empty")?;
        validate_extgstate_stroke_adjust_entries(entries)?;
        let (page_id, page_dict, resources) = editable_page_resources(self, index)?;
        let mut states = extgstate_map(self, &resources)?;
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
        match entries.stroke_adjust {
            Some(flag) => {
                state.insert("SA", Object::Boolean(flag));
            }
            None => {
                state.remove(b"SA");
            }
        }
        match entries.smoothness {
            Some(value) => {
                state.insert("SM", Object::Real(value));
            }
            None => {
                state.remove(b"SM");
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

    /// Clear the `/SA` and `/SM` entries from the named `/ExtGState` resource
    /// on page `index` (§8.4.5 Table 57).
    ///
    /// The name is validated like
    /// [`set_page_ext_gstate_stroke_adjust`](Self::set_page_ext_gstate_stroke_adjust).
    /// Every other key of the state, other `/ExtGState` entries and unrelated
    /// resources and page entries are preserved; the state entry is removed
    /// when no keys remain. An absent resource map, state or entry, or a state
    /// without `/SA` or `/SM`, is left untouched; malformed existing
    /// resources, maps or state entries are refused.
    pub fn clear_page_ext_gstate_stroke_adjust(&mut self, index: usize, name: &str) -> Result<()> {
        let key = name_bytes(name, "an /ExtGState resource name must not be empty")?;
        let (page_id, page_dict, resources) = editable_page_resources(self, index)?;
        let mut states = extgstate_map(self, &resources)?;
        let Some(mut state) = existing_state(self, &states, &key)? else {
            return Ok(());
        };
        let mut changed = false;
        for field in [b"SA".as_slice(), b"SM".as_slice()] {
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

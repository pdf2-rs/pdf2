//! Page `/Resources /ExtGState` line state entry authoring (§8.4.5 Table 57).

use alloc::vec;
use alloc::vec::Vec;

use crate::caps;
use crate::document_edit::authoring_text::name_bytes;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page_extgstate::{
    MAX_EXTGSTATE_ENTRIES, extgstate_resolve, validate_extgstate_state_entries,
};
use crate::page_extgstate_line::{
    ExtGStateLineEntries, validate_extgstate_line_entries, validate_extgstate_line_state,
};

fn editable_page_resources(
    edit: &MutableDocument,
    index: usize,
) -> Result<(ObjectId, Dictionary, Dictionary)> {
    let page = edit.page(index)?;
    let page_id = page
        .id
        .ok_or_else(|| Error::malformed("a direct page has no object to edit"))?;
    let page_dict = edit
        .get_object(page_id)?
        .as_dict()
        .cloned()
        .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
    let resources = page.resources.clone().unwrap_or_default();
    Ok((page_id, page_dict, resources))
}

fn extgstate_map(edit: &MutableDocument, resources: &Dictionary) -> Result<Dictionary> {
    let Some(value) = resources.get(b"ExtGState") else {
        return Ok(Dictionary::new());
    };
    let states = match extgstate_resolve(edit, value)? {
        None => Dictionary::new(),
        Some(Object::Dictionary(states)) => states,
        Some(_) => {
            return Err(Error::malformed(
                "/Resources /ExtGState must be a dictionary",
            ));
        }
    };
    if states.entries().len() > MAX_EXTGSTATE_ENTRIES {
        return Err(Error::TooMany {
            what: "/ExtGState entries",
            limit: MAX_EXTGSTATE_ENTRIES,
        });
    }
    for (name, value) in states.iter() {
        if name.is_empty() {
            return Err(Error::malformed(
                "an /ExtGState resource name must not be empty",
            ));
        }
        caps::bytes(name)?;
        let state = match extgstate_resolve(edit, value)? {
            None => continue,
            Some(Object::Dictionary(state)) => state,
            Some(_) => {
                return Err(Error::malformed("an /ExtGState entry must be a dictionary"));
            }
        };
        if state.entries().len() > MAX_EXTGSTATE_ENTRIES {
            return Err(Error::TooMany {
                what: "an /ExtGState dictionary's entries",
                limit: MAX_EXTGSTATE_ENTRIES,
            });
        }
        validate_extgstate_state_entries(edit, &state)?;
        validate_extgstate_line_state(edit, &state)?;
    }
    Ok(states)
}

fn existing_state(
    edit: &MutableDocument,
    states: &Dictionary,
    key: &[u8],
) -> Result<Option<Dictionary>> {
    let Some(value) = states.get(key) else {
        return Ok(None);
    };
    let state = match extgstate_resolve(edit, value)? {
        None => return Ok(None),
        Some(Object::Dictionary(state)) => state,
        Some(_) => return Err(Error::malformed("an /ExtGState entry must be a dictionary")),
    };
    if state.entries().len() > MAX_EXTGSTATE_ENTRIES {
        return Err(Error::TooMany {
            what: "an /ExtGState dictionary's entries",
            limit: MAX_EXTGSTATE_ENTRIES,
        });
    }
    validate_extgstate_state_entries(edit, &state)?;
    validate_extgstate_line_state(edit, &state)?;
    Ok(Some(state))
}

fn store_resources(
    edit: &mut MutableDocument,
    page_id: ObjectId,
    mut page_dict: Dictionary,
    mut resources: Dictionary,
    states: Dictionary,
) {
    resources.insert("ExtGState", Object::Dictionary(states));
    page_dict.insert("Resources", Object::Dictionary(resources));
    edit.set_object(page_id, Object::Dictionary(page_dict));
}

fn dash_object(entries: &ExtGStateLineEntries) -> Option<Object> {
    if entries.dash_array.is_none() && entries.dash_phase.is_none() {
        return None;
    }
    let pattern: Vec<Object> = entries
        .dash_array
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .map(|value| Object::Real(*value))
        .collect();
    let phase = entries.dash_phase.unwrap_or(0.0);
    Some(Object::Array(vec![
        Object::Array(pattern),
        Object::Real(phase),
    ]))
}

impl MutableDocument {
    /// Set the `/LW` line width, `/LC` line cap, `/LJ` line join, `/ML` miter
    /// limit and `/D` dash pattern of the named `/ExtGState` resource on page
    /// `index` (§8.4.5 Table 57).
    ///
    /// `name` becomes the `/Resources /ExtGState` key and must be non-empty
    /// and at most 4096 bytes. Every supplied
    /// [`ExtGStateLineEntries`] field is validated before the document
    /// changes: `/LW` must be finite and non-negative, `/LC` and `/LJ`
    /// integers in `0..=2`, `/ML` finite and at least 1, the `/D` dash array
    /// at most 4096 finite non-negative numbers and the `/D` dash phase finite
    /// and non-negative. `None` removes the matching entry; `/D` is written as
    /// an array of the supplied dash array (or an empty array) and phase (or
    /// zero). Every other key of the named state, other `/ExtGState` entries
    /// and unrelated resources and page entries are preserved. The state,
    /// `/ExtGState` map and `/Resources` are written as page-local copies so
    /// pages sharing resources stay unchanged; a missing `/Resources` or
    /// `/ExtGState` is created. A direct page, an out-of-range index and
    /// malformed existing resources, maps or state entries are refused, and an
    /// `/ExtGState` map at its 4096-entry cap refuses a new name.
    pub fn set_page_ext_gstate_line_state(
        &mut self,
        index: usize,
        name: &str,
        entries: &ExtGStateLineEntries,
    ) -> Result<()> {
        let key = name_bytes(name, "an /ExtGState resource name must not be empty")?;
        validate_extgstate_line_entries(entries)?;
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
        match entries.line_width {
            Some(value) => {
                state.insert("LW", Object::Real(value));
            }
            None => {
                state.remove(b"LW");
            }
        }
        match entries.line_cap {
            Some(value) => {
                state.insert("LC", Object::Integer(value));
            }
            None => {
                state.remove(b"LC");
            }
        }
        match entries.line_join {
            Some(value) => {
                state.insert("LJ", Object::Integer(value));
            }
            None => {
                state.remove(b"LJ");
            }
        }
        match entries.miter_limit {
            Some(value) => {
                state.insert("ML", Object::Real(value));
            }
            None => {
                state.remove(b"ML");
            }
        }
        match dash_object(entries) {
            Some(value) => {
                state.insert("D", value);
            }
            None => {
                state.remove(b"D");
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

    /// Clear the `/LW`, `/LC`, `/LJ`, `/ML` and `/D` line state entries from
    /// the named `/ExtGState` resource on page `index` (§8.4.5 Table 57).
    ///
    /// The name is validated like
    /// [`set_page_ext_gstate_line_state`](Self::set_page_ext_gstate_line_state).
    /// Every other key of the state, other `/ExtGState` entries and unrelated
    /// resources and page entries are preserved; the state entry is removed
    /// when no keys remain. An absent resource map, state or entry, or a state
    /// without line state keys, is left untouched; malformed existing
    /// resources, maps or state entries are refused.
    pub fn clear_page_ext_gstate_line_state(&mut self, index: usize, name: &str) -> Result<()> {
        let key = name_bytes(name, "an /ExtGState resource name must not be empty")?;
        let (page_id, page_dict, resources) = editable_page_resources(self, index)?;
        let mut states = extgstate_map(self, &resources)?;
        let Some(mut state) = existing_state(self, &states, &key)? else {
            return Ok(());
        };
        let mut changed = false;
        for field in [
            b"LW".as_slice(),
            b"LC".as_slice(),
            b"LJ".as_slice(),
            b"ML".as_slice(),
            b"D".as_slice(),
        ] {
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

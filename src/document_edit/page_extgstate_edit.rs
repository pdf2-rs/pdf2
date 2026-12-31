//! Page `/Resources /ExtGState` print and colour-state entry authoring
//! (§8.4.2 Table 58).

use crate::caps;
use crate::document_edit::authoring_text::name_bytes;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page_extgstate::{
    ExtGStateBlackPointEntries, ExtGStatePrintEntries, MAX_EXTGSTATE_ENTRIES,
    validate_extgstate_black_point_entries, validate_extgstate_print_entries,
    validate_extgstate_state_entries,
};

const MAX_REFERENCE_DEPTH: usize = 32;

pub(crate) fn resolve_chain(edit: &MutableDocument, value: &Object) -> Result<Option<Object>> {
    let mut current = value.clone();
    for _ in 0..MAX_REFERENCE_DEPTH {
        match current {
            Object::Reference(id) => current = edit.get_object(id)?,
            Object::Null => return Ok(None),
            other => return Ok(Some(other)),
        }
    }
    match current {
        Object::Reference(_) => Err(Error::malformed(
            "an /ExtGState indirect reference chain is too deep",
        )),
        Object::Null => Ok(None),
        other => Ok(Some(other)),
    }
}

pub(crate) fn editable_page_resources(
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

pub(crate) fn extgstate_map(edit: &MutableDocument, resources: &Dictionary) -> Result<Dictionary> {
    let Some(value) = resources.get(b"ExtGState") else {
        return Ok(Dictionary::new());
    };
    let states = match resolve_chain(edit, value)? {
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
        let state = match resolve_chain(edit, value)? {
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
    }
    Ok(states)
}

pub(crate) fn existing_state(
    edit: &MutableDocument,
    states: &Dictionary,
    key: &[u8],
) -> Result<Option<Dictionary>> {
    let Some(value) = states.get(key) else {
        return Ok(None);
    };
    let state = match resolve_chain(edit, value)? {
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
    Ok(Some(state))
}

pub(crate) fn store_resources(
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

impl MutableDocument {
    /// Set the print and colour-state entries of the named `/ExtGState`
    /// resource on page `index` (§8.4.2 Table 58).
    ///
    /// `name` becomes the `/Resources /ExtGState` key and must be non-empty
    /// and at most 4096 bytes. Every supplied [`ExtGStatePrintEntries`] field
    /// is validated before the document changes: `/OPM` must be in `0..=3`
    /// and `/RI` one of `AbsoluteColorimetric`, `RelativeColorimetric`,
    /// `Saturation` or `Perceptual`; `None` removes that entry. Existing
    /// `/TR`, `/TR2`, `/HT` and unrelated keys in the named state, other
    /// `/ExtGState` entries and unrelated resources and page entries are
    /// preserved. The named state, `/ExtGState` map and `/Resources` are
    /// written as page-local copies so pages sharing resources stay unchanged;
    /// a missing `/Resources` or `/ExtGState` is created. A direct page, an
    /// out-of-range index and malformed existing resources, maps or state
    /// entries are refused, and an `/ExtGState` map at its 4096-entry cap
    /// refuses a new name.
    pub fn set_page_ext_gstate_print_state(
        &mut self,
        index: usize,
        name: &str,
        entries: &ExtGStatePrintEntries,
    ) -> Result<()> {
        let key = name_bytes(name, "an /ExtGState resource name must not be empty")?;
        validate_extgstate_print_entries(entries)?;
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
        match entries.overprint_stroke {
            Some(flag) => {
                state.insert("OP", Object::Boolean(flag));
            }
            None => {
                state.remove(b"OP");
            }
        }
        match entries.overprint_fill {
            Some(flag) => {
                state.insert("op", Object::Boolean(flag));
            }
            None => {
                state.remove(b"op");
            }
        }
        match entries.overprint_mode {
            Some(mode) => {
                state.insert("OPM", Object::Integer(mode));
            }
            None => {
                state.remove(b"OPM");
            }
        }
        match &entries.rendering_intent {
            Some(intent) => {
                state.insert("RI", Object::Name(intent.as_bytes().to_vec()));
            }
            None => {
                state.remove(b"RI");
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

    /// Set the `/UseBlackPtComp` black point compensation entry of the named
    /// `/ExtGState` resource on page `index` (§8.4.5 Table 58).
    ///
    /// `name` becomes the `/Resources /ExtGState` key and must be non-empty
    /// and at most 4096 bytes. A supplied
    /// [`ExtGStateBlackPointEntries::use_black_point_compensation`] must be
    /// `ON`, `OFF` or `Default` and is validated before the document changes;
    /// `None` removes the entry. Every other key of the named state, other
    /// `/ExtGState` entries and unrelated resources and page entries are
    /// preserved. The state, `/ExtGState` map and `/Resources` are written as
    /// page-local copies so pages sharing resources stay unchanged; a missing
    /// `/Resources` or `/ExtGState` is created. A direct page, an out-of-range
    /// index and malformed existing resources, maps or state entries are
    /// refused, and an `/ExtGState` map at its 4096-entry cap refuses a new
    /// name.
    pub fn set_page_ext_gstate_black_point_compensation(
        &mut self,
        index: usize,
        name: &str,
        entries: &ExtGStateBlackPointEntries,
    ) -> Result<()> {
        let key = name_bytes(name, "an /ExtGState resource name must not be empty")?;
        validate_extgstate_black_point_entries(entries)?;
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
        match &entries.use_black_point_compensation {
            Some(value) => {
                state.insert("UseBlackPtComp", Object::Name(value.as_bytes().to_vec()));
            }
            None => {
                state.remove(b"UseBlackPtComp");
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

    /// Clear the `/UseBlackPtComp` black point compensation entry from the
    /// named `/ExtGState` resource on page `index` (§8.4.5 Table 58).
    ///
    /// The name is validated like
    /// [`set_page_ext_gstate_black_point_compensation`](Self::set_page_ext_gstate_black_point_compensation).
    /// Every other key of the state, other `/ExtGState` entries and unrelated
    /// resources and page entries are preserved; the state entry is removed
    /// when no keys remain. An absent resource map, state or entry, or a state
    /// without `/UseBlackPtComp`, is left untouched; malformed existing
    /// resources, maps or state entries are refused.
    pub fn clear_page_ext_gstate_black_point_compensation(
        &mut self,
        index: usize,
        name: &str,
    ) -> Result<()> {
        let key = name_bytes(name, "an /ExtGState resource name must not be empty")?;
        let (page_id, page_dict, resources) = editable_page_resources(self, index)?;
        let mut states = extgstate_map(self, &resources)?;
        let Some(mut state) = existing_state(self, &states, &key)? else {
            return Ok(());
        };
        if state.remove(b"UseBlackPtComp").is_none() {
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

    /// Clear the print and colour-state entries (`/OP`, `/op`, `/OPM`, `/RI`)
    /// from the named `/ExtGState` resource on page `index` (§8.4.2 Table 58).
    ///
    /// The name is validated like
    /// [`set_page_ext_gstate_print_state`](Self::set_page_ext_gstate_print_state).
    /// Existing `/TR`, `/TR2`, `/HT` and unrelated keys in the state, other
    /// `/ExtGState` entries and unrelated resources and page entries are
    /// preserved; the state entry is removed when no keys remain. An absent
    /// resource map, state or print field, or a state without print fields, is
    /// left untouched; malformed existing resources, maps or state entries are
    /// refused.
    pub fn clear_page_ext_gstate_print_state(&mut self, index: usize, name: &str) -> Result<()> {
        let key = name_bytes(name, "an /ExtGState resource name must not be empty")?;
        let (page_id, page_dict, resources) = editable_page_resources(self, index)?;
        let mut states = extgstate_map(self, &resources)?;
        let Some(mut state) = existing_state(self, &states, &key)? else {
            return Ok(());
        };
        let mut changed = false;
        for field in [
            b"OP".as_slice(),
            b"op".as_slice(),
            b"OPM".as_slice(),
            b"RI".as_slice(),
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

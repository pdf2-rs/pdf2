//! Page `/Resources /ExtGState` soft-mask entry authoring (§8.4.5 Table 57,
//! §11.6.5.1 Table 143).

use crate::caps;
use crate::document_edit::authoring_text::name_bytes;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page_extgstate::{
    MAX_EXTGSTATE_ENTRIES, extgstate_resolve, validate_extgstate_state_entries,
};
use crate::page_extgstate_soft_mask::{
    ExtGStateSoftMaskEntries, ExtGStateSoftMaskSetting, ExtGStateSoftMaskTransfer,
    extgstate_soft_mask, validate_extgstate_soft_mask_entries,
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
        extgstate_soft_mask(edit, &state)?;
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
    extgstate_soft_mask(edit, &state)?;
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

impl MutableDocument {
    /// Set the `/SMask` soft-mask entry of the named `/ExtGState` resource on
    /// page `index` (§8.4.5 Table 57, §11.6.5.1 Table 143).
    ///
    /// `name` becomes the `/Resources /ExtGState` key and must be non-empty
    /// and at most 4096 bytes. A supplied
    /// [`ExtGStateSoftMaskEntries::soft_mask`] of
    /// [`ExtGStateSoftMaskSetting::None`] writes `/SMask /None`, a
    /// [`ExtGStateSoftMaskSetting::Dictionary`] writes a soft-mask dictionary
    /// whose `/G` must reference an existing form XObject stream, whose
    /// optional `/BC` backdrop has 1, 3 or 4 finite numbers and whose optional
    /// `/TR` is `/Identity` or references a function dictionary or stream; all
    /// of this is validated before the document changes. `None` removes
    /// `/SMask`. Unrelated keys of an existing mask dictionary and of the
    /// named state, other `/ExtGState` entries and unrelated resources and
    /// page entries are preserved. The state, `/ExtGState` map and
    /// `/Resources` are written as page-local copies so pages sharing
    /// resources stay unchanged; a missing `/Resources` or `/ExtGState` is
    /// created. A direct page, an out-of-range index and malformed existing
    /// resources, maps or state entries are refused, and an `/ExtGState` map
    /// or dictionary at its 4096-entry cap refuses an addition.
    pub fn set_page_ext_gstate_soft_mask(
        &mut self,
        index: usize,
        name: &str,
        entries: &ExtGStateSoftMaskEntries,
    ) -> Result<()> {
        let key = name_bytes(name, "an /ExtGState resource name must not be empty")?;
        validate_extgstate_soft_mask_entries(self, entries)?;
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
        match &entries.soft_mask {
            None => {
                state.remove(b"SMask");
            }
            Some(ExtGStateSoftMaskSetting::None) => {
                state.insert("SMask", Object::name("None"));
            }
            Some(ExtGStateSoftMaskSetting::Dictionary(spec)) => {
                let mut mask = match state.get(b"SMask") {
                    Some(value) => match extgstate_resolve(self, value)? {
                        Some(Object::Dictionary(existing)) => existing,
                        _ => Dictionary::new(),
                    },
                    None => Dictionary::new(),
                };
                mask.insert("Type", Object::name("SoftMask"));
                mask.insert("S", Object::name(spec.kind.name()));
                mask.insert("G", Object::Reference(spec.group));
                match &spec.backdrop {
                    Some(backdrop) => {
                        mask.insert(
                            "BC",
                            Object::Array(backdrop.iter().map(|&v| Object::Real(v)).collect()),
                        );
                    }
                    None => {
                        mask.remove(b"BC");
                    }
                }
                match &spec.transfer {
                    Some(ExtGStateSoftMaskTransfer::Identity) => {
                        mask.insert("TR", Object::name("Identity"));
                    }
                    Some(ExtGStateSoftMaskTransfer::Function(id)) => {
                        mask.insert("TR", Object::Reference(*id));
                    }
                    None => {
                        mask.remove(b"TR");
                    }
                }
                if mask.entries().len() > MAX_EXTGSTATE_ENTRIES {
                    return Err(Error::TooMany {
                        what: "an /ExtGState /SMask dictionary's entries",
                        limit: MAX_EXTGSTATE_ENTRIES,
                    });
                }
                state.insert("SMask", Object::Dictionary(mask));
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

    /// Clear the `/SMask` soft-mask entry from the named `/ExtGState`
    /// resource on page `index` (§8.4.5 Table 57).
    ///
    /// The name is validated like
    /// [`set_page_ext_gstate_soft_mask`](Self::set_page_ext_gstate_soft_mask).
    /// Every other key of the state, other `/ExtGState` entries and unrelated
    /// resources and page entries are preserved; the state entry is removed
    /// when no keys remain. An absent resource map, state or `/SMask` entry is
    /// left untouched; malformed existing resources, maps or state entries are
    /// refused.
    pub fn clear_page_ext_gstate_soft_mask(&mut self, index: usize, name: &str) -> Result<()> {
        let key = name_bytes(name, "an /ExtGState resource name must not be empty")?;
        let (page_id, page_dict, resources) = editable_page_resources(self, index)?;
        let mut states = extgstate_map(self, &resources)?;
        let Some(mut state) = existing_state(self, &states, &key)? else {
            return Ok(());
        };
        if state.remove(b"SMask").is_none() {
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

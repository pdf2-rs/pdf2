//! Page `/Resources /ExtGState` black-generation and undercolour-removal
//! function authoring (§8.4.5 Table 57).

use alloc::vec::Vec;

use crate::caps;
use crate::document_edit::authoring_text::name_bytes;
use crate::document_edit::page_extgstate_edit::{
    editable_page_resources, resolve_chain, store_resources,
};
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};
use crate::page_extgstate::{MAX_EXTGSTATE_ENTRIES, validate_extgstate_state_entries};
use crate::page_extgstate_color_functions::{
    ExtGStateColorFunction, ExtGStateColorFunctionEntries,
    validate_extgstate_color_function_entries, validate_extgstate_color_functions,
};

fn extgstate_map(edit: &MutableDocument, resources: &Dictionary) -> Result<Dictionary> {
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
        validate_extgstate_color_functions(edit, &state)?;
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
    validate_extgstate_color_functions(edit, &state)?;
    Ok(Some(state))
}

fn function_object(
    edit: &mut MutableDocument,
    function: &ExtGStateColorFunction,
) -> Result<Object> {
    match function {
        ExtGStateColorFunction::Name(name) => Ok(Object::Name(name_bytes(
            name,
            "an /ExtGState colour function name must not be empty or contain NUL",
        )?)),
        ExtGStateColorFunction::Dictionary(dict) => Ok(Object::Dictionary(dict.clone())),
        ExtGStateColorFunction::Stream(stream) => {
            let mut stream = stream.clone();
            let length = stream.data().len() as i64;
            stream.dict_mut().insert("Length", Object::Integer(length));
            let id = edit.try_add_object(Object::Stream(stream))?;
            Ok(Object::Reference(id))
        }
    }
}

fn function_list_object(
    edit: &mut MutableDocument,
    functions: &[ExtGStateColorFunction],
) -> Result<Object> {
    if functions.len() == 1 {
        return function_object(edit, &functions[0]);
    }
    let mut items = Vec::with_capacity(functions.len());
    for function in functions {
        items.push(function_object(edit, function)?);
    }
    Ok(Object::Array(items))
}

impl MutableDocument {
    /// Set the `/BG`, `/BG2`, `/UCR` and `/UCR2` black-generation and
    /// undercolour-removal functions of the named `/ExtGState` resource on
    /// page `index` (§8.4.5 Table 57).
    ///
    /// `name` becomes the `/Resources /ExtGState` key and must be non-empty
    /// and at most 4096 bytes. Every supplied
    /// [`ExtGStateColorFunctionEntries`] field is validated before the
    /// document changes: a `/BG` or `/BG2` list must be non-empty and hold at
    /// most 4096 functions, `/UCR` and `/UCR2` hold one function, function
    /// names are non-empty, NUL-free and at most 4096 bytes, function
    /// dictionaries and streams hold at most 4096 entries, and the numeric
    /// function arrays, `/FunctionType` and `/N` must hold finite, bounded
    /// values. `None` removes that entry. Existing unrelated keys of the named
    /// state, other `/ExtGState` entries and unrelated resources and page
    /// entries are preserved. A one-element `/BG` or `/BG2` list writes the
    /// function directly; a longer list writes a PDF array. A supplied
    /// function stream is embedded as a fresh indirect stream object. The
    /// named state, `/ExtGState` map and `/Resources` are written as page-local
    /// copies so pages sharing resources stay unchanged; a missing `/Resources`
    /// or `/ExtGState` is created. A direct page, an out-of-range index and
    /// malformed existing resources, maps or state entries are refused, and an
    /// `/ExtGState` map at its 4096-entry cap refuses a new name.
    pub fn set_page_ext_gstate_color_functions(
        &mut self,
        index: usize,
        name: &str,
        entries: &ExtGStateColorFunctionEntries,
    ) -> Result<()> {
        let key = name_bytes(name, "an /ExtGState resource name must not be empty")?;
        self.atomic(|edit| {
            validate_extgstate_color_function_entries(edit, entries)?;
            let (page_id, page_dict, resources) = editable_page_resources(edit, index)?;
            let mut states = extgstate_map(edit, &resources)?;
            let mut state = match existing_state(edit, &states, &key)? {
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
            match &entries.black_generation {
                Some(functions) => {
                    state.insert("BG", function_list_object(edit, functions)?);
                }
                None => {
                    state.remove(b"BG");
                }
            }
            match &entries.black_generation_2 {
                Some(functions) => {
                    state.insert("BG2", function_list_object(edit, functions)?);
                }
                None => {
                    state.remove(b"BG2");
                }
            }
            match &entries.undercolor_removal {
                Some(function) => {
                    state.insert("UCR", function_object(edit, function)?);
                }
                None => {
                    state.remove(b"UCR");
                }
            }
            match &entries.undercolor_removal_2 {
                Some(function) => {
                    state.insert("UCR2", function_object(edit, function)?);
                }
                None => {
                    state.remove(b"UCR2");
                }
            }
            if state.entries().len() > MAX_EXTGSTATE_ENTRIES {
                return Err(Error::TooMany {
                    what: "an /ExtGState dictionary's entries",
                    limit: MAX_EXTGSTATE_ENTRIES,
                });
            }
            states.insert(key, Object::Dictionary(state));
            store_resources(edit, page_id, page_dict, resources, states);
            Ok(())
        })
    }

    /// Clear the `/BG`, `/BG2`, `/UCR` and `/UCR2` entries from the named
    /// `/ExtGState` resource on page `index` (§8.4.5 Table 57).
    ///
    /// The name is validated like
    /// [`set_page_ext_gstate_color_functions`](Self::set_page_ext_gstate_color_functions).
    /// Every other key of the state, other `/ExtGState` entries and unrelated
    /// resources and page entries are preserved; the state entry is removed
    /// when no keys remain. An absent resource map, state or entry set is left
    /// untouched; malformed existing resources, maps or state entries are
    /// refused.
    pub fn clear_page_ext_gstate_color_functions(
        &mut self,
        index: usize,
        name: &str,
    ) -> Result<()> {
        let key = name_bytes(name, "an /ExtGState resource name must not be empty")?;
        self.atomic(|edit| {
            let (page_id, page_dict, resources) = editable_page_resources(edit, index)?;
            let mut states = extgstate_map(edit, &resources)?;
            let Some(mut state) = existing_state(edit, &states, &key)? else {
                return Ok(());
            };
            let mut changed = false;
            for field in [
                b"BG".as_slice(),
                b"BG2".as_slice(),
                b"UCR".as_slice(),
                b"UCR2".as_slice(),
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
            store_resources(edit, page_id, page_dict, resources, states);
            Ok(())
        })
    }
}

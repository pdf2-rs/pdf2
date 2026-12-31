//! Page `/Resources /ExtGState` text-knockout entry (§8.4.5 Table 57).
//!
//! [`Document::page_ext_gstate_text_knockout_states`] reads each named
//! `/ExtGState` resource's `/TK` entry, resolving indirect resource maps,
//! state dictionaries and values with the same entry and name bounds as the
//! other page resource readers.
//! [`ExtGStateTextKnockoutEntries`] is the parallel authoring payload used by
//! [`set_page_ext_gstate_text_knockout`](crate::MutableDocument::set_page_ext_gstate_text_knockout)
//! and
//! [`clear_page_ext_gstate_text_knockout`](crate::MutableDocument::clear_page_ext_gstate_text_knockout).

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};
use crate::page_extgstate::MAX_EXTGSTATE_ENTRIES;

/// Longest chain of indirect references followed for one value.
const MAX_REFERENCE_DEPTH: usize = 32;

/// Text-knockout entry of one named page `/ExtGState` resource
/// (§8.4.5 Table 57).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtGStateTextKnockoutState {
    /// Resource name of the state in `/Resources /ExtGState`.
    pub name: String,
    /// `/TK` text-knockout flag, absent when the entry is missing or null.
    pub text_knockout: Option<bool>,
}

/// Alias for [`ExtGStateTextKnockoutState`].
pub type PageExtGStateTextKnockoutState = ExtGStateTextKnockoutState;

/// Text-knockout entry to write into one named `/ExtGState` resource
/// (§8.4.5 Table 57).
///
/// A `Some` value writes `/TK`; `None` removes it while preserving all other
/// keys of the state dictionary.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExtGStateTextKnockoutEntries {
    /// `/TK` text-knockout flag.
    pub text_knockout: Option<bool>,
}

fn extgstate_resolve<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
) -> Result<Option<Object>> {
    let mut current = value.clone();
    for _ in 0..MAX_REFERENCE_DEPTH {
        match current {
            Object::Reference(id) => current = source.get_object(id)?,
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

fn extgstate_text_knockout<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<Option<bool>> {
    let Some(value) = dict.get(b"TK") else {
        return Ok(None);
    };
    match extgstate_resolve(source, value)? {
        None => Ok(None),
        Some(Object::Boolean(flag)) => Ok(Some(flag)),
        Some(_) => Err(Error::malformed(
            "an /ExtGState /TK entry must be a boolean",
        )),
    }
}

impl Document {
    /// Read the `/TK` text-knockout entry of page `index`'s effective
    /// `/Resources /ExtGState` dictionary (§8.4.5 Table 57).
    ///
    /// Returns one entry per named `/ExtGState` resource in dictionary order,
    /// resolving indirect resource dictionaries, state dictionaries and
    /// values. An absent page `/Resources`, absent or null `/ExtGState`, or a
    /// named entry whose value resolves to null yields no state; a `null`
    /// `/TK` value is reported as absent. A present value must be a boolean.
    /// The same entry, state, name and indirect-chain bounds as
    /// [`page_ext_gstate_print_states`](Self::page_ext_gstate_print_states)
    /// are enforced.
    pub fn page_ext_gstate_text_knockout_states(
        &self,
        index: usize,
    ) -> Result<Vec<ExtGStateTextKnockoutState>> {
        let resources = match self.with_page(index, |page| Ok(page.resources.clone()))? {
            Some(resources) => resources,
            None => return Ok(Vec::new()),
        };
        let Some(extgstate) = resources.get(b"ExtGState") else {
            return Ok(Vec::new());
        };
        let states = match extgstate_resolve(self, extgstate)? {
            None => return Ok(Vec::new()),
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
        let mut result = Vec::with_capacity(states.entries().len());
        for (name, value) in states.iter() {
            if name.is_empty() {
                return Err(Error::malformed(
                    "an /ExtGState resource name must not be empty",
                ));
            }
            let name = caps::bytes(name)?;
            let dict = match extgstate_resolve(self, value)? {
                None => continue,
                Some(Object::Dictionary(dict)) => dict,
                Some(_) => {
                    return Err(Error::malformed("an /ExtGState entry must be a dictionary"));
                }
            };
            if dict.entries().len() > MAX_EXTGSTATE_ENTRIES {
                return Err(Error::TooMany {
                    what: "an /ExtGState dictionary's entries",
                    limit: MAX_EXTGSTATE_ENTRIES,
                });
            }
            result.push(ExtGStateTextKnockoutState {
                name,
                text_knockout: extgstate_text_knockout(self, &dict)?,
            });
        }
        Ok(result)
    }
}

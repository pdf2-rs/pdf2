//! Page `/Resources /ExtGState` alpha-is-shape entry (§8.4.5 Table 57).
//!
//! [`Document::page_ext_gstate_alpha_is_shape_states`] reads each named
//! `/ExtGState` resource's `/AIS` boolean, resolving indirect resource maps,
//! state dictionaries and values with the same entry and name bounds as the
//! other page resource readers. [`ExtGStateAlphaIsShapeEntries`] is the
//! parallel authoring payload used by
//! [`set_page_ext_gstate_alpha_is_shape`](crate::MutableDocument::set_page_ext_gstate_alpha_is_shape)
//! and
//! [`clear_page_ext_gstate_alpha_is_shape`](crate::MutableDocument::clear_page_ext_gstate_alpha_is_shape).

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

/// Most entries in an `/ExtGState` resource dictionary or one state dictionary.
pub(crate) const MAX_EXTGSTATE_ENTRIES: usize = 4096;
/// Longest chain of indirect references followed for one value.
const MAX_REFERENCE_DEPTH: usize = 32;

/// Alpha-is-shape entry of one named page `/ExtGState` resource
/// (§8.4.5 Table 57).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtGStateAlphaIsShapeState {
    /// Resource name of the state in `/Resources /ExtGState`.
    pub name: String,
    /// `/AIS` alpha-is-shape flag, absent when the entry is missing or null.
    pub alpha_is_shape: Option<bool>,
}

/// Alias for [`ExtGStateAlphaIsShapeState`].
pub type PageExtGStateAlphaIsShapeState = ExtGStateAlphaIsShapeState;

/// Alpha-is-shape entry to write into one named `/ExtGState` resource
/// (§8.4.5 Table 57).
///
/// A `Some` value writes `/AIS`; `None` removes it while preserving all other
/// keys of the state dictionary.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExtGStateAlphaIsShapeEntries {
    /// `/AIS` alpha-is-shape flag.
    pub alpha_is_shape: Option<bool>,
}

pub(crate) fn extgstate_resolve<S: ObjectSource + ?Sized>(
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

/// Read and validate the `/AIS` entry of one state dictionary with the same
/// rule the reader uses.
pub(crate) fn extgstate_alpha_is_shape<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<Option<bool>> {
    let Some(value) = dict.get(b"AIS") else {
        return Ok(None);
    };
    match extgstate_resolve(source, value)? {
        None => Ok(None),
        Some(Object::Boolean(flag)) => Ok(Some(flag)),
        Some(_) => Err(Error::malformed(
            "an /ExtGState /AIS entry must be a boolean",
        )),
    }
}

impl Document {
    /// Read the `/AIS` alpha-is-shape entry of page `index`'s effective
    /// `/Resources /ExtGState` dictionary (§8.4.5 Table 57).
    ///
    /// Returns one entry per named `/ExtGState` resource in dictionary order,
    /// resolving indirect resource dictionaries, state dictionaries and
    /// values. An absent page `/Resources`, absent or null `/ExtGState`, or a
    /// named entry whose value resolves to null yields no state; a `null`
    /// `/AIS` value is reported as absent. A present value must be a boolean.
    /// The same entry, state, name and indirect-chain bounds as
    /// [`page_ext_gstate_black_point_states`](Self::page_ext_gstate_black_point_states)
    /// are enforced.
    pub fn page_ext_gstate_alpha_is_shape_states(
        &self,
        index: usize,
    ) -> Result<Vec<ExtGStateAlphaIsShapeState>> {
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
            result.push(ExtGStateAlphaIsShapeState {
                name,
                alpha_is_shape: extgstate_alpha_is_shape(self, &dict)?,
            });
        }
        Ok(result)
    }
}

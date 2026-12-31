//! Page `/Resources /ExtGState` flatness tolerance entry (§8.4.5 Table 57).
//!
//! [`Document::page_ext_gstate_flatness_states`] reads each named
//! `/ExtGState` resource's `/FL` entry, resolving indirect resource maps,
//! state dictionaries and values with the same entry and name bounds as the
//! other page resource readers. [`ExtGStateFlatnessEntries`] is the parallel
//! authoring payload used by
//! [`set_page_ext_gstate_flatness`](crate::MutableDocument::set_page_ext_gstate_flatness)
//! and
//! [`clear_page_ext_gstate_flatness`](crate::MutableDocument::clear_page_ext_gstate_flatness).

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};
use crate::page_extgstate::{MAX_EXTGSTATE_ENTRIES, extgstate_resolve};

/// Flatness tolerance entry of one named page `/ExtGState` resource
/// (§8.4.5 Table 57).
#[derive(Debug, Clone, PartialEq)]
pub struct ExtGStateFlatnessState {
    /// Resource name of the state in `/Resources /ExtGState`.
    pub name: String,
    /// `/FL` flatness tolerance in device pixels, absent when the entry is
    /// missing or null.
    pub flatness: Option<f64>,
}

/// Alias for [`ExtGStateFlatnessState`].
pub type PageExtGStateFlatnessState = ExtGStateFlatnessState;

/// Flatness tolerance entry to write into one named `/ExtGState` resource
/// (§8.4.5 Table 57).
///
/// A `Some` value writes `/FL`; `None` removes it while preserving all other
/// keys of the state dictionary.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExtGStateFlatnessEntries {
    /// `/FL` flatness tolerance, a finite non-negative number in device
    /// pixels; the renderer clamps larger values to 100.
    pub flatness: Option<f64>,
}

/// Validate a flatness tolerance against the finite non-negative rule.
pub(crate) fn validate_flatness(value: f64) -> Result<()> {
    if value.is_finite() && value >= 0.0 {
        Ok(())
    } else {
        Err(Error::malformed(
            "an /ExtGState /FL flatness tolerance must be a finite non-negative number",
        ))
    }
}

/// Validate every field of a flatness payload before the page changes.
pub(crate) fn validate_extgstate_flatness_entries(
    entries: &ExtGStateFlatnessEntries,
) -> Result<()> {
    if let Some(value) = entries.flatness {
        validate_flatness(value)?;
    }
    Ok(())
}

/// Read and validate one state dictionary's `/FL` flatness tolerance.
pub(crate) fn extgstate_flatness<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<Option<f64>> {
    let Some(value) = dict.get(b"FL") else {
        return Ok(None);
    };
    match extgstate_resolve(source, value)? {
        None => Ok(None),
        Some(Object::Real(value)) => {
            validate_flatness(value)?;
            Ok(Some(value))
        }
        Some(Object::Integer(value)) => {
            let value = value as f64;
            validate_flatness(value)?;
            Ok(Some(value))
        }
        Some(_) => Err(Error::malformed(
            "an /ExtGState /FL entry must be a finite non-negative number",
        )),
    }
}

impl Document {
    /// Read the `/FL` flatness tolerance entry of page `index`'s effective
    /// `/Resources /ExtGState` dictionary (§8.4.5 Table 57).
    ///
    /// Returns one entry per named `/ExtGState` resource in dictionary order,
    /// resolving indirect resource dictionaries, state dictionaries and
    /// values. An absent page `/Resources`, absent or null `/ExtGState`, or a
    /// named entry whose value resolves to null yields no state; a `null`
    /// `/FL` value is reported as absent. A present value must be a finite
    /// non-negative number. The same entry, state, name and indirect-chain
    /// bounds as
    /// [`page_ext_gstate_print_states`](Self::page_ext_gstate_print_states)
    /// are enforced.
    pub fn page_ext_gstate_flatness_states(
        &self,
        index: usize,
    ) -> Result<Vec<ExtGStateFlatnessState>> {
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
            result.push(ExtGStateFlatnessState {
                name,
                flatness: extgstate_flatness(self, &dict)?,
            });
        }
        Ok(result)
    }
}

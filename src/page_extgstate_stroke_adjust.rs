//! Page `/Resources /ExtGState` automatic stroke adjustment and smoothness
//! tolerance entries (§8.4.5 Table 57).
//!
//! [`Document::page_ext_gstate_stroke_adjust_states`] reads each named
//! `/ExtGState` resource's `/SA` and `/SM` entries, resolving indirect resource
//! maps, state dictionaries and values with the same entry and name bounds as
//! the other page resource readers. [`ExtGStateStrokeAdjustEntries`] is the
//! parallel authoring payload used by
//! [`set_page_ext_gstate_stroke_adjust`](crate::MutableDocument::set_page_ext_gstate_stroke_adjust)
//! and
//! [`clear_page_ext_gstate_stroke_adjust`](crate::MutableDocument::clear_page_ext_gstate_stroke_adjust).

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};
use crate::page_extgstate::{MAX_EXTGSTATE_ENTRIES, extgstate_bool, extgstate_resolve};

/// Automatic stroke adjustment and smoothness tolerance entries of one named
/// page `/ExtGState` resource (§8.4.5 Table 57).
#[derive(Debug, Clone, PartialEq)]
pub struct ExtGStateStrokeAdjustState {
    /// Resource name of the state in `/Resources /ExtGState`.
    pub name: String,
    /// `/SA` automatic stroke adjustment flag, absent when the entry is
    /// missing or null.
    pub stroke_adjust: Option<bool>,
    /// `/SM` smoothness tolerance, absent when the entry is missing or null.
    pub smoothness: Option<f64>,
}

/// Alias for [`ExtGStateStrokeAdjustState`].
pub type PageExtGStateStrokeAdjustState = ExtGStateStrokeAdjustState;

/// Automatic stroke adjustment and smoothness tolerance entries to write into
/// one named `/ExtGState` resource (§8.4.5 Table 57).
///
/// Each `Some` value writes the matching entry; `None` removes it while
/// preserving existing unrelated state keys.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExtGStateStrokeAdjustEntries {
    /// `/SA` automatic stroke adjustment flag.
    pub stroke_adjust: Option<bool>,
    /// `/SM` smoothness tolerance in `0.0..=1.0`.
    pub smoothness: Option<f64>,
}

/// Validate a smoothness tolerance value.
pub(crate) fn validate_smoothness(value: f64) -> Result<()> {
    if value.is_finite() && (0.0..=1.0).contains(&value) {
        Ok(())
    } else {
        Err(Error::malformed(
            "an /ExtGState /SM smoothness tolerance must be a finite number between 0 and 1",
        ))
    }
}

/// Validate every field of a stroke adjustment payload.
pub(crate) fn validate_extgstate_stroke_adjust_entries(
    entries: &ExtGStateStrokeAdjustEntries,
) -> Result<()> {
    if let Some(value) = entries.smoothness {
        validate_smoothness(value)?;
    }
    Ok(())
}

/// Read and validate the `/SA` automatic stroke adjustment flag.
pub(crate) fn extgstate_stroke_adjust<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<Option<bool>> {
    extgstate_bool(
        source,
        dict,
        b"SA",
        "an /ExtGState /SA entry must be a boolean",
    )
}

/// Read and validate the `/SM` smoothness tolerance number.
pub(crate) fn extgstate_smoothness<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<Option<f64>> {
    let Some(value) = dict.get(b"SM") else {
        return Ok(None);
    };
    match extgstate_resolve(source, value)? {
        None => Ok(None),
        Some(Object::Real(value)) => {
            validate_smoothness(value)?;
            Ok(Some(value))
        }
        Some(Object::Integer(value)) => {
            let value = value as f64;
            validate_smoothness(value)?;
            Ok(Some(value))
        }
        Some(_) => Err(Error::malformed(
            "an /ExtGState /SM entry must be a finite number between 0 and 1",
        )),
    }
}

impl Document {
    /// Read the `/SA` automatic stroke adjustment flag and `/SM` smoothness
    /// tolerance of page `index`'s effective `/Resources /ExtGState`
    /// dictionary (§8.4.5 Table 57).
    ///
    /// Returns one entry per named `/ExtGState` resource in dictionary order,
    /// resolving indirect resource dictionaries, state dictionaries and
    /// values. An absent page `/Resources`, absent or null `/ExtGState`, or a
    /// named entry whose value resolves to null yields no state; a `null`
    /// `/SA` or `/SM` value is reported as absent. A present `/SA` must be a
    /// boolean and a present `/SM` a finite number between 0 and 1. The same
    /// entry, state, name and indirect-chain bounds as
    /// [`page_ext_gstate_print_states`](Self::page_ext_gstate_print_states)
    /// are enforced.
    pub fn page_ext_gstate_stroke_adjust_states(
        &self,
        index: usize,
    ) -> Result<Vec<ExtGStateStrokeAdjustState>> {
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
            result.push(ExtGStateStrokeAdjustState {
                name,
                stroke_adjust: extgstate_stroke_adjust(self, &dict)?,
                smoothness: extgstate_smoothness(self, &dict)?,
            });
        }
        Ok(result)
    }
}

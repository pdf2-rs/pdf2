//! Page `/Resources /ExtGState` stroking and non-stroking constant alpha
//! entries (§8.4.5 Table 57).
//!
//! [`Document::page_ext_gstate_alpha_states`] reads each named `/ExtGState`
//! resource's `/CA` and `/ca` entries, resolving indirect resource maps, state
//! dictionaries and values with the same entry and name bounds as the other
//! page resource readers. [`ExtGStateAlphaEntries`] is the parallel authoring
//! payload used by
//! [`set_page_ext_gstate_alpha`](crate::MutableDocument::set_page_ext_gstate_alpha)
//! and
//! [`clear_page_ext_gstate_alpha`](crate::MutableDocument::clear_page_ext_gstate_alpha).

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};
use crate::page_extgstate::{MAX_EXTGSTATE_ENTRIES, extgstate_resolve};

/// Stroking and non-stroking constant alpha entries of one named page
/// `/ExtGState` resource (§8.4.5 Table 57).
#[derive(Debug, Clone, PartialEq)]
pub struct ExtGStateAlphaState {
    /// Resource name of the state in `/Resources /ExtGState`.
    pub name: String,
    /// `/CA` stroking constant alpha, absent when the entry is missing or
    /// null.
    pub stroking_alpha: Option<f64>,
    /// `/ca` non-stroking constant alpha, absent when the entry is missing or
    /// null.
    pub non_stroking_alpha: Option<f64>,
}

/// Alias for [`ExtGStateAlphaState`].
pub type PageExtGStateAlphaState = ExtGStateAlphaState;

/// Stroking and non-stroking constant alpha entries to write into one named
/// `/ExtGState` resource (§8.4.5 Table 57).
///
/// Each `Some` value writes the matching entry; `None` removes it while
/// preserving existing unrelated state keys.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExtGStateAlphaEntries {
    /// `/CA` stroking constant alpha in `0.0..=1.0`.
    pub stroking_alpha: Option<f64>,
    /// `/ca` non-stroking constant alpha in `0.0..=1.0`.
    pub non_stroking_alpha: Option<f64>,
}

/// Validate a constant alpha value.
pub(crate) fn validate_constant_alpha(value: f64, what: &'static str) -> Result<()> {
    if value.is_finite() && (0.0..=1.0).contains(&value) {
        Ok(())
    } else {
        Err(Error::malformed(what))
    }
}

/// Validate every field of a constant alpha payload.
pub(crate) fn validate_extgstate_alpha_entries(entries: &ExtGStateAlphaEntries) -> Result<()> {
    if let Some(value) = entries.stroking_alpha {
        validate_constant_alpha(
            value,
            "an /ExtGState /CA stroking constant alpha must be a finite number between 0 and 1",
        )?;
    }
    if let Some(value) = entries.non_stroking_alpha {
        validate_constant_alpha(
            value,
            "an /ExtGState /ca non-stroking constant alpha must be a finite number between 0 and 1",
        )?;
    }
    Ok(())
}

fn extgstate_alpha<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<f64>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match extgstate_resolve(source, value)? {
        None => Ok(None),
        Some(Object::Real(value)) => {
            validate_constant_alpha(value, what)?;
            Ok(Some(value))
        }
        Some(Object::Integer(value)) => {
            let value = value as f64;
            validate_constant_alpha(value, what)?;
            Ok(Some(value))
        }
        Some(_) => Err(Error::malformed(what)),
    }
}

/// Read and validate the `/CA` stroking constant alpha.
pub(crate) fn extgstate_stroking_alpha<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<Option<f64>> {
    extgstate_alpha(
        source,
        dict,
        b"CA",
        "an /ExtGState /CA stroking constant alpha must be a finite number between 0 and 1",
    )
}

/// Read and validate the `/ca` non-stroking constant alpha.
pub(crate) fn extgstate_non_stroking_alpha<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<Option<f64>> {
    extgstate_alpha(
        source,
        dict,
        b"ca",
        "an /ExtGState /ca non-stroking constant alpha must be a finite number between 0 and 1",
    )
}

impl Document {
    /// Read the `/CA` stroking constant alpha and `/ca` non-stroking constant
    /// alpha of page `index`'s effective `/Resources /ExtGState` dictionary
    /// (§8.4.5 Table 57).
    ///
    /// Returns one entry per named `/ExtGState` resource in dictionary order,
    /// resolving indirect resource dictionaries, state dictionaries and
    /// values. An absent page `/Resources`, absent or null `/ExtGState`, or a
    /// named entry whose value resolves to null yields no state; a `null`
    /// `/CA` or `/ca` value is reported as absent. A present `/CA` or `/ca`
    /// must be a finite number between 0 and 1. The same entry, state, name
    /// and indirect-chain bounds as
    /// [`page_ext_gstate_print_states`](Self::page_ext_gstate_print_states)
    /// are enforced.
    pub fn page_ext_gstate_alpha_states(&self, index: usize) -> Result<Vec<ExtGStateAlphaState>> {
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
            result.push(ExtGStateAlphaState {
                name,
                stroking_alpha: extgstate_stroking_alpha(self, &dict)?,
                non_stroking_alpha: extgstate_non_stroking_alpha(self, &dict)?,
            });
        }
        Ok(result)
    }
}

//! Page `/Resources /ExtGState` halftone origin entry (§8.4.5 Table 57).
//!
//! [`Document::page_ext_gstate_halftone_origin_states`] reads the `/HTO`
//! halftone origin array of each named `/ExtGState` resource, resolving
//! indirect resource maps, state dictionaries and values with the same entry,
//! name and reference-chain bounds as the other `/ExtGState` readers.
//! [`ExtGStateHalftoneOriginEntries`] is the parallel authoring payload used
//! by
//! [`set_page_ext_gstate_halftone_origin`](crate::MutableDocument::set_page_ext_gstate_halftone_origin)
//! and
//! [`clear_page_ext_gstate_halftone_origin`](crate::MutableDocument::clear_page_ext_gstate_halftone_origin).

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};
use crate::page_extgstate::MAX_EXTGSTATE_ENTRIES;

/// Longest chain of indirect references followed for one value.
pub(crate) const MAX_REFERENCE_DEPTH: usize = 32;

const HTO_MALFORMED: &str =
    "an /ExtGState /HTO halftone origin must be an array of two finite numbers";

/// Halftone origin entry of one named page `/ExtGState` resource (§8.4.5
/// Table 57).
#[derive(Debug, Clone, PartialEq)]
pub struct ExtGStateHalftoneOriginState {
    /// Resource name of the state in `/Resources /ExtGState`.
    pub name: String,
    /// `/HTO` halftone origin `[x, y]` in the default user coordinate system,
    /// absent when the entry is missing or null.
    pub halftone_origin: Option<[f64; 2]>,
}

/// Alias for [`ExtGStateHalftoneOriginState`].
pub type PageExtGStateHalftoneOriginState = ExtGStateHalftoneOriginState;

/// Halftone origin entry to write into one named `/ExtGState` resource
/// (§8.4.5 Table 57).
///
/// A `Some` value writes `/HTO` as an array of two numbers, both of which must
/// be finite; `None` removes it while preserving all other keys of the state
/// dictionary.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExtGStateHalftoneOriginEntries {
    /// `/HTO` halftone origin `[x, y]`; both coordinates must be finite.
    pub halftone_origin: Option<[f64; 2]>,
}

/// Validate a halftone origin array against the two-finite-number rule.
pub(crate) fn validate_halftone_origin(origin: [f64; 2]) -> Result<()> {
    if origin.iter().all(|coordinate| coordinate.is_finite()) {
        Ok(())
    } else {
        Err(Error::malformed(HTO_MALFORMED))
    }
}

/// Validate every field of a halftone origin payload before the page changes.
pub(crate) fn validate_extgstate_halftone_origin_entries(
    entries: &ExtGStateHalftoneOriginEntries,
) -> Result<()> {
    if let Some(origin) = entries.halftone_origin {
        validate_halftone_origin(origin)?;
    }
    Ok(())
}

/// Resolve an indirect reference chain, treating null as absent.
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

fn hto_number<S: ObjectSource + ?Sized>(source: &S, value: &Object) -> Result<f64> {
    let number = match extgstate_resolve(source, value)? {
        Some(Object::Integer(number)) => number as f64,
        Some(Object::Real(number)) => number,
        _ => return Err(Error::malformed(HTO_MALFORMED)),
    };
    if !number.is_finite() {
        return Err(Error::malformed(HTO_MALFORMED));
    }
    Ok(number)
}

/// Read and validate one state dictionary's `/HTO` halftone origin.
pub(crate) fn extgstate_halftone_origin<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<Option<[f64; 2]>> {
    let Some(value) = dict.get(b"HTO") else {
        return Ok(None);
    };
    let Some(resolved) = extgstate_resolve(source, value)? else {
        return Ok(None);
    };
    let Object::Array(items) = resolved else {
        return Err(Error::malformed(HTO_MALFORMED));
    };
    if items.len() != 2 {
        return Err(Error::malformed(HTO_MALFORMED));
    }
    let x = hto_number(source, &items[0])?;
    let y = hto_number(source, &items[1])?;
    Ok(Some([x, y]))
}

impl Document {
    /// Read the `/HTO` halftone origin entry of page `index`'s effective
    /// `/Resources /ExtGState` dictionary (§8.4.5 Table 57).
    ///
    /// Returns one entry per named `/ExtGState` resource in dictionary order,
    /// resolving indirect resource dictionaries, state dictionaries and
    /// values. An absent page `/Resources`, absent or null `/ExtGState`, or a
    /// named entry whose value resolves to null yields no state; a `null`
    /// `/HTO` value is reported as absent. A present value must be an array of
    /// exactly two finite numbers (`[x, y]`). The same entry, state, name and
    /// indirect-chain bounds as
    /// [`page_ext_gstate_print_states`](Self::page_ext_gstate_print_states)
    /// are enforced.
    pub fn page_ext_gstate_halftone_origin_states(
        &self,
        index: usize,
    ) -> Result<Vec<ExtGStateHalftoneOriginState>> {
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
            result.push(ExtGStateHalftoneOriginState {
                name,
                halftone_origin: extgstate_halftone_origin(self, &dict)?,
            });
        }
        Ok(result)
    }
}

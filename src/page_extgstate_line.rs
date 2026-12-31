//! Page `/Resources /ExtGState` line state entries (§8.4.5 Table 57).
//!
//! [`Document::page_ext_gstate_line_states`] reads each named `/ExtGState`
//! resource's `/LW` line width, `/LC` line cap, `/LJ` line join, `/ML` miter
//! limit and `/D` dash pattern entries, resolving indirect resource maps,
//! state dictionaries and values with the same entry and name bounds as the
//! other page resource readers. [`ExtGStateLineEntries`] is the parallel
//! authoring payload used by
//! [`set_page_ext_gstate_line_state`](crate::MutableDocument::set_page_ext_gstate_line_state)
//! and
//! [`clear_page_ext_gstate_line_state`](crate::MutableDocument::clear_page_ext_gstate_line_state).

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};
use crate::page_extgstate::{MAX_EXTGSTATE_ENTRIES, extgstate_resolve};

/// Most entries in one `/D` dash array.
const MAX_DASH_ENTRIES: usize = 4096;

const D_MALFORMED: &str =
    "an /ExtGState /D entry must be an array of a dash array and a dash phase";

/// Line state entries of one named page `/ExtGState` resource (§8.4.5
/// Table 57).
#[derive(Debug, Clone, PartialEq)]
pub struct ExtGStateLineState {
    /// Resource name of the state in `/Resources /ExtGState`.
    pub name: String,
    /// `/LW` line width, absent when the entry is missing or null.
    pub line_width: Option<f64>,
    /// `/LC` line cap (`0` butt, `1` round, `2` projecting square), absent
    /// when the entry is missing or null.
    pub line_cap: Option<i64>,
    /// `/LJ` line join (`0` miter, `1` round, `2` bevel), absent when the
    /// entry is missing or null.
    pub line_join: Option<i64>,
    /// `/ML` miter limit, absent when the entry is missing or null.
    pub miter_limit: Option<f64>,
    /// `/D` dash array, absent when `/D` is missing or null.
    pub dash_array: Option<Vec<f64>>,
    /// `/D` dash phase, absent when `/D` is missing or null.
    pub dash_phase: Option<f64>,
}

/// Alias for [`ExtGStateLineState`].
pub type PageExtGStateLineState = ExtGStateLineState;

/// Line state entries to write into one named `/ExtGState` resource (§8.4.5
/// Table 57).
///
/// Each `Some` value writes the matching entry; `None` removes it while
/// preserving existing unrelated state keys. `/D` is written whenever either
/// [`dash_array`](Self::dash_array) or [`dash_phase`](Self::dash_phase) is
/// `Some`, using an empty dash array or a zero phase for the omitted half.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExtGStateLineEntries {
    /// `/LW` line width in user space units; must be finite and non-negative.
    pub line_width: Option<f64>,
    /// `/LC` line cap: `0` butt, `1` round or `2` projecting square.
    pub line_cap: Option<i64>,
    /// `/LJ` line join: `0` miter, `1` round or `2` bevel.
    pub line_join: Option<i64>,
    /// `/ML` miter limit; must be finite and at least 1.
    pub miter_limit: Option<f64>,
    /// `/D` dash array: finite non-negative lengths.
    pub dash_array: Option<Vec<f64>>,
    /// `/D` dash phase; must be finite and non-negative.
    pub dash_phase: Option<f64>,
}

/// Validate a line width value.
pub(crate) fn validate_line_width(value: f64) -> Result<()> {
    if value.is_finite() && value >= 0.0 {
        Ok(())
    } else {
        Err(Error::malformed(
            "an /ExtGState /LW line width must be a finite non-negative number",
        ))
    }
}

/// Validate a line cap code.
pub(crate) fn validate_line_cap(value: i64) -> Result<()> {
    if (0..=2).contains(&value) {
        Ok(())
    } else {
        Err(Error::malformed(
            "an /ExtGState /LC line cap must be an integer between 0 and 2",
        ))
    }
}

/// Validate a line join code.
pub(crate) fn validate_line_join(value: i64) -> Result<()> {
    if (0..=2).contains(&value) {
        Ok(())
    } else {
        Err(Error::malformed(
            "an /ExtGState /LJ line join must be an integer between 0 and 2",
        ))
    }
}

/// Validate a miter limit value.
pub(crate) fn validate_miter_limit(value: f64) -> Result<()> {
    if value.is_finite() && value >= 1.0 {
        Ok(())
    } else {
        Err(Error::malformed(
            "an /ExtGState /ML miter limit must be a finite number greater than or equal to 1",
        ))
    }
}

/// Validate a dash array against the length cap and non-negative finite rule.
pub(crate) fn validate_dash_array(values: &[f64]) -> Result<()> {
    if values.len() > MAX_DASH_ENTRIES {
        return Err(Error::TooMany {
            what: "an /ExtGState /D dash array",
            limit: MAX_DASH_ENTRIES,
        });
    }
    if values
        .iter()
        .any(|value| !value.is_finite() || *value < 0.0)
    {
        return Err(Error::malformed(
            "an /ExtGState /D dash array entries must be finite non-negative numbers",
        ));
    }
    Ok(())
}

/// Validate a dash phase value.
pub(crate) fn validate_dash_phase(value: f64) -> Result<()> {
    if value.is_finite() && value >= 0.0 {
        Ok(())
    } else {
        Err(Error::malformed(
            "an /ExtGState /D dash phase must be a finite non-negative number",
        ))
    }
}

/// Validate every field of a line state payload before the page changes.
pub(crate) fn validate_extgstate_line_entries(entries: &ExtGStateLineEntries) -> Result<()> {
    if let Some(value) = entries.line_width {
        validate_line_width(value)?;
    }
    if let Some(value) = entries.line_cap {
        validate_line_cap(value)?;
    }
    if let Some(value) = entries.line_join {
        validate_line_join(value)?;
    }
    if let Some(value) = entries.miter_limit {
        validate_miter_limit(value)?;
    }
    if let Some(values) = &entries.dash_array {
        validate_dash_array(values)?;
    }
    if let Some(value) = entries.dash_phase {
        validate_dash_phase(value)?;
    }
    Ok(())
}

fn extgstate_number<S: ObjectSource + ?Sized>(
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
        Some(Object::Integer(value)) => Ok(Some(value as f64)),
        Some(Object::Real(value)) => Ok(Some(value)),
        Some(_) => Err(Error::malformed(what)),
    }
}

fn extgstate_code<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<i64>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match extgstate_resolve(source, value)? {
        None => Ok(None),
        Some(Object::Integer(code)) if (0..=2).contains(&code) => Ok(Some(code)),
        Some(_) => Err(Error::malformed(what)),
    }
}

fn extgstate_line_width<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<Option<f64>> {
    let Some(value) = extgstate_number(
        source,
        dict,
        b"LW",
        "an /ExtGState /LW entry must be a finite non-negative number",
    )?
    else {
        return Ok(None);
    };
    validate_line_width(value)?;
    Ok(Some(value))
}

fn extgstate_line_cap<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<Option<i64>> {
    extgstate_code(
        source,
        dict,
        b"LC",
        "an /ExtGState /LC entry must be an integer between 0 and 2",
    )
}

fn extgstate_line_join<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<Option<i64>> {
    extgstate_code(
        source,
        dict,
        b"LJ",
        "an /ExtGState /LJ entry must be an integer between 0 and 2",
    )
}

fn extgstate_miter_limit<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<Option<f64>> {
    let Some(value) = extgstate_number(
        source,
        dict,
        b"ML",
        "an /ExtGState /ML entry must be a finite number greater than or equal to 1",
    )?
    else {
        return Ok(None);
    };
    validate_miter_limit(value)?;
    Ok(Some(value))
}

fn extgstate_number_item<S: ObjectSource + ?Sized>(
    source: &S,
    item: &Object,
    what: &'static str,
) -> Result<f64> {
    match extgstate_resolve(source, item)? {
        Some(Object::Integer(value)) => Ok(value as f64),
        Some(Object::Real(value)) => Ok(value),
        _ => Err(Error::malformed(what)),
    }
}

fn extgstate_line_dash<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<Option<(Vec<f64>, f64)>> {
    let Some(value) = dict.get(b"D") else {
        return Ok(None);
    };
    if let Object::Array(items) = value
        && items.len() != 2
    {
        return Err(Error::malformed(D_MALFORMED));
    }
    let Some(resolved) = extgstate_resolve(source, value)? else {
        return Ok(None);
    };
    let Object::Array(items) = resolved else {
        return Err(Error::malformed(D_MALFORMED));
    };
    if items.len() != 2 {
        return Err(Error::malformed(D_MALFORMED));
    }
    if let Object::Array(pattern) = &items[0]
        && pattern.len() > MAX_DASH_ENTRIES
    {
        return Err(Error::TooMany {
            what: "an /ExtGState /D dash array",
            limit: MAX_DASH_ENTRIES,
        });
    }
    let Some(pattern_value) = extgstate_resolve(source, &items[0])? else {
        return Err(Error::malformed(D_MALFORMED));
    };
    let Object::Array(pattern) = pattern_value else {
        return Err(Error::malformed(D_MALFORMED));
    };
    if pattern.len() > MAX_DASH_ENTRIES {
        return Err(Error::TooMany {
            what: "an /ExtGState /D dash array",
            limit: MAX_DASH_ENTRIES,
        });
    }
    let mut values = Vec::with_capacity(pattern.len());
    for item in &pattern {
        values.push(extgstate_number_item(
            source,
            item,
            "an /ExtGState /D dash array entries must be finite non-negative numbers",
        )?);
    }
    validate_dash_array(&values)?;
    let phase = extgstate_number_item(
        source,
        &items[1],
        "an /ExtGState /D dash phase must be a finite non-negative number",
    )?;
    validate_dash_phase(phase)?;
    Ok(Some((values, phase)))
}

/// Validate the line state entries of one existing `/ExtGState` state
/// dictionary with the same rules the reader uses.
pub(crate) fn validate_extgstate_line_state<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<()> {
    extgstate_line_width(source, dict)?;
    extgstate_line_cap(source, dict)?;
    extgstate_line_join(source, dict)?;
    extgstate_miter_limit(source, dict)?;
    extgstate_line_dash(source, dict)?;
    Ok(())
}

impl Document {
    /// Read the `/LW` line width, `/LC` line cap, `/LJ` line join, `/ML`
    /// miter limit and `/D` dash pattern of page `index`'s effective
    /// `/Resources /ExtGState` dictionary (§8.4.5 Table 57).
    ///
    /// Returns one entry per named `/ExtGState` resource in dictionary order,
    /// resolving indirect resource dictionaries, state dictionaries and
    /// values. An absent page `/Resources`, absent or null `/ExtGState`, or a
    /// named entry whose value resolves to null yields no state; a `null`
    /// field value is reported as absent. A present `/LW` must be a finite
    /// non-negative number, `/LC` and `/LJ` integers in `0..=2`, `/ML` a
    /// finite number at least 1, and `/D` an array of a non-negative finite
    /// dash array (at most 4096 entries) and a non-negative finite dash phase.
    /// The same entry, state, name and indirect-chain bounds as
    /// [`page_ext_gstate_print_states`](Self::page_ext_gstate_print_states)
    /// are enforced.
    pub fn page_ext_gstate_line_states(&self, index: usize) -> Result<Vec<ExtGStateLineState>> {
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
            let (dash_array, dash_phase) = match extgstate_line_dash(self, &dict)? {
                Some((array, phase)) => (Some(array), Some(phase)),
                None => (None, None),
            };
            result.push(ExtGStateLineState {
                name,
                line_width: extgstate_line_width(self, &dict)?,
                line_cap: extgstate_line_cap(self, &dict)?,
                line_join: extgstate_line_join(self, &dict)?,
                miter_limit: extgstate_miter_limit(self, &dict)?,
                dash_array,
                dash_phase,
            });
        }
        Ok(result)
    }
}

//! Page `/Resources /ExtGState` print and colour-state entries (§8.4.2
//! Table 58).
//!
//! [`Document::page_ext_gstate_print_states`] reads each named `/ExtGState`
//! resource's `/OP`, `/op`, `/OPM`, `/RI`, `/TR`, `/TR2` and `/HT` entries,
//! resolving indirect resource maps, state dictionaries and values with the
//! same entry and name bounds as the other page resource readers.
//! [`ExtGStatePrintEntries`] is the parallel authoring payload used by
//! [`set_page_ext_gstate_print_state`](crate::MutableDocument::set_page_ext_gstate_print_state)
//! and
//! [`clear_page_ext_gstate_print_state`](crate::MutableDocument::clear_page_ext_gstate_print_state).

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};
use crate::page_extgstate_stroke_adjust::{extgstate_smoothness, extgstate_stroke_adjust};

/// Most entries in an `/ExtGState` resource dictionary or one state dictionary.
pub(crate) const MAX_EXTGSTATE_ENTRIES: usize = 4096;
/// Longest chain of indirect references followed for one value.
const MAX_REFERENCE_DEPTH: usize = 32;

/// The four standard rendering-intent names a `/RI` entry may carry
/// (§8.6.5.8, Table 58).
pub(crate) const RENDERING_INTENTS: [&str; 4] = [
    "AbsoluteColorimetric",
    "RelativeColorimetric",
    "Saturation",
    "Perceptual",
];

/// Print and colour-state entries of one named page `/ExtGState` resource
/// (§8.4.2 Table 58).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtGStatePrintState {
    /// Resource name of the state in `/Resources /ExtGState`.
    pub name: String,
    /// `/OP` overprint-stroke flag, absent when the entry is missing or null.
    pub overprint_stroke: Option<bool>,
    /// `/op` overprint-fill flag, absent when the entry is missing or null.
    pub overprint_fill: Option<bool>,
    /// `/OPM` overprint mode (`0..=3`), absent when missing or null.
    pub overprint_mode: Option<i64>,
    /// `/RI` rendering-intent name, absent when missing or null.
    pub rendering_intent: Option<String>,
    /// Whether a validated `/TR` transfer entry is present.
    pub has_transfer: bool,
    /// Whether a validated `/TR2` transfer entry is present.
    pub has_transfer2: bool,
    /// Whether a validated `/HT` halftone entry is present.
    pub has_halftone: bool,
}

/// Alias for [`ExtGStatePrintState`].
pub type PageExtGStatePrintState = ExtGStatePrintState;

/// Print and colour-state entries to write into one named `/ExtGState`
/// resource (§8.4.2 Table 58).
///
/// Each `Some` value writes the matching entry; `None` removes it while
/// preserving existing `/TR`, `/TR2`, `/HT` and unrelated state keys.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExtGStatePrintEntries {
    /// `/OP` overprint-stroke flag.
    pub overprint_stroke: Option<bool>,
    /// `/op` overprint-fill flag.
    pub overprint_fill: Option<bool>,
    /// `/OPM` overprint mode in `0..=3`.
    pub overprint_mode: Option<i64>,
    /// `/RI` rendering-intent name: `AbsoluteColorimetric`,
    /// `RelativeColorimetric`, `Saturation` or `Perceptual`.
    pub rendering_intent: Option<String>,
}

/// The three `/UseBlackPtComp` names an `/ExtGState` state dictionary may
/// carry (§8.4.5 Table 58).
pub(crate) const BLACK_POINT_COMPENSATIONS: [&str; 3] = ["ON", "OFF", "Default"];

/// Black point compensation entry of one named page `/ExtGState` resource
/// (§8.4.5 Table 58).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtGStateBlackPointState {
    /// Resource name of the state in `/Resources /ExtGState`.
    pub name: String,
    /// `/UseBlackPtComp` name (`ON`, `OFF` or `Default`), absent when the
    /// entry is missing or null.
    pub use_black_point_compensation: Option<String>,
}

/// Alias for [`ExtGStateBlackPointState`].
pub type PageExtGStateBlackPointState = ExtGStateBlackPointState;

/// Black point compensation entry to write into one named `/ExtGState`
/// resource (§8.4.5 Table 58).
///
/// A `Some` value writes `/UseBlackPtComp`; `None` removes it while preserving
/// all other keys of the state dictionary.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExtGStateBlackPointEntries {
    /// `/UseBlackPtComp` name: `ON`, `OFF` or `Default`.
    pub use_black_point_compensation: Option<String>,
}

/// Validate a black point compensation name against the three values.
pub(crate) fn validate_black_point_compensation(name: &str) -> Result<()> {
    if BLACK_POINT_COMPENSATIONS.contains(&name) {
        Ok(())
    } else {
        Err(Error::malformed(
            "an /ExtGState /UseBlackPtComp entry must be ON, OFF or Default",
        ))
    }
}

/// Validate every field of a black point compensation payload.
pub(crate) fn validate_extgstate_black_point_entries(
    entries: &ExtGStateBlackPointEntries,
) -> Result<()> {
    if let Some(value) = &entries.use_black_point_compensation {
        validate_black_point_compensation(value)?;
    }
    Ok(())
}

/// Validate a rendering-intent name against the four standard names.
pub(crate) fn validate_rendering_intent(name: &str) -> Result<()> {
    if RENDERING_INTENTS.contains(&name) {
        Ok(())
    } else {
        Err(Error::malformed(
            "an /ExtGState /RI rendering intent must be AbsoluteColorimetric, RelativeColorimetric, Saturation or Perceptual",
        ))
    }
}

/// Validate every field of an authoring payload before the page changes.
pub(crate) fn validate_extgstate_print_entries(entries: &ExtGStatePrintEntries) -> Result<()> {
    if let Some(mode) = entries.overprint_mode
        && !(0..=3).contains(&mode)
    {
        return Err(Error::malformed(
            "an /ExtGState /OPM overprint mode must be an integer between 0 and 3",
        ));
    }
    if let Some(intent) = &entries.rendering_intent {
        validate_rendering_intent(intent)?;
    }
    Ok(())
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

pub(crate) fn extgstate_bool<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<bool>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match extgstate_resolve(source, value)? {
        None => Ok(None),
        Some(Object::Boolean(flag)) => Ok(Some(flag)),
        Some(_) => Err(Error::malformed(what)),
    }
}

fn extgstate_overprint_mode<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<Option<i64>> {
    let Some(value) = dict.get(b"OPM") else {
        return Ok(None);
    };
    match extgstate_resolve(source, value)? {
        None => Ok(None),
        Some(Object::Integer(mode)) if (0..=3).contains(&mode) => Ok(Some(mode)),
        Some(_) => Err(Error::malformed(
            "an /ExtGState /OPM overprint mode must be an integer between 0 and 3",
        )),
    }
}

fn extgstate_rendering_intent<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<Option<String>> {
    let Some(value) = dict.get(b"RI") else {
        return Ok(None);
    };
    match extgstate_resolve(source, value)? {
        None => Ok(None),
        Some(Object::Name(name)) => {
            let intent = caps::bytes(&name)?;
            validate_rendering_intent(&intent)?;
            Ok(Some(intent))
        }
        Some(_) => Err(Error::malformed(
            "an /ExtGState /RI rendering intent must be a name",
        )),
    }
}

fn extgstate_presence<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<bool> {
    let Some(value) = dict.get(key) else {
        return Ok(false);
    };
    let Some(resolved) = extgstate_resolve(source, value)? else {
        return Ok(false);
    };
    match resolved {
        Object::Name(name) => {
            if name.is_empty() {
                return Err(Error::malformed(what));
            }
            caps::bytes(&name)?;
            Ok(true)
        }
        Object::Dictionary(inner) => {
            if inner.entries().len() > MAX_EXTGSTATE_ENTRIES {
                return Err(Error::TooMany {
                    what: "an /ExtGState transfer or halftone dictionary's entries",
                    limit: MAX_EXTGSTATE_ENTRIES,
                });
            }
            Ok(true)
        }
        Object::Stream(stream) => {
            if stream.dict().entries().len() > MAX_EXTGSTATE_ENTRIES {
                return Err(Error::TooMany {
                    what: "an /ExtGState transfer or halftone stream dictionary's entries",
                    limit: MAX_EXTGSTATE_ENTRIES,
                });
            }
            Ok(true)
        }
        _ => Err(Error::malformed(what)),
    }
}

fn extgstate_black_point<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<Option<String>> {
    let Some(value) = dict.get(b"UseBlackPtComp") else {
        return Ok(None);
    };
    match extgstate_resolve(source, value)? {
        None => Ok(None),
        Some(Object::Name(name)) => {
            let value = caps::bytes(&name)?;
            validate_black_point_compensation(&value)?;
            Ok(Some(value))
        }
        Some(_) => Err(Error::malformed(
            "an /ExtGState /UseBlackPtComp entry must be a name",
        )),
    }
}

/// Validate every print, colour-state and black point compensation entry of one
/// existing `/ExtGState` state dictionary with the same rules the readers use.
pub(crate) fn validate_extgstate_state_entries<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<()> {
    extgstate_bool(
        source,
        dict,
        b"OP",
        "an /ExtGState /OP entry must be a boolean",
    )?;
    extgstate_bool(
        source,
        dict,
        b"op",
        "an /ExtGState /op entry must be a boolean",
    )?;
    extgstate_overprint_mode(source, dict)?;
    extgstate_rendering_intent(source, dict)?;
    extgstate_presence(
        source,
        dict,
        b"TR",
        "an /ExtGState /TR entry must be a name, dictionary or stream",
    )?;
    extgstate_presence(
        source,
        dict,
        b"TR2",
        "an /ExtGState /TR2 entry must be a name, dictionary or stream",
    )?;
    extgstate_presence(
        source,
        dict,
        b"HT",
        "an /ExtGState /HT entry must be a name, dictionary or stream",
    )?;
    extgstate_black_point(source, dict)?;
    extgstate_stroke_adjust(source, dict)?;
    extgstate_smoothness(source, dict)?;
    Ok(())
}

impl Document {
    /// Read the `/UseBlackPtComp` black point compensation entry of page
    /// `index`'s effective `/Resources /ExtGState` dictionary (§8.4.5
    /// Table 58).
    ///
    /// Returns one entry per named `/ExtGState` resource in dictionary order,
    /// resolving indirect resource dictionaries, state dictionaries and
    /// values. An absent page `/Resources`, absent or null `/ExtGState`, or a
    /// named entry whose value resolves to null yields no state; a `null`
    /// `/UseBlackPtComp` value is reported as absent. A present value must be
    /// the name `ON`, `OFF` or `Default`. The same entry, state, name and
    /// indirect-chain bounds as
    /// [`page_ext_gstate_print_states`](Self::page_ext_gstate_print_states)
    /// are enforced.
    pub fn page_ext_gstate_black_point_states(
        &self,
        index: usize,
    ) -> Result<Vec<ExtGStateBlackPointState>> {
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
            result.push(ExtGStateBlackPointState {
                name,
                use_black_point_compensation: extgstate_black_point(self, &dict)?,
            });
        }
        Ok(result)
    }

    /// Read the print and colour-state entries of page `index`'s effective
    /// `/Resources /ExtGState` dictionary (§8.4.2 Table 58).
    ///
    /// Returns one entry per named `/ExtGState` resource in dictionary order,
    /// resolving indirect resource dictionaries, state dictionaries and
    /// individual values. An absent page `/Resources`, absent or null
    /// `/ExtGState`, or a named entry whose value resolves to null yields no
    /// state for that entry; each `null` field value is reported as absent.
    /// A named state may carry `/OP` and `/op` booleans, `/OPM` an integer in
    /// `0..=3`, `/RI` one of `AbsoluteColorimetric`, `RelativeColorimetric`,
    /// `Saturation` or `Perceptual`, `/TR` and `/TR2` a non-empty name,
    /// dictionary or stream, and `/HT` a non-empty name, dictionary or stream.
    /// More than 4096 `/ExtGState` entries or state-dictionary entries, names
    /// over 4096 bytes, non-dictionary maps or states and any other value type
    /// or range are refused.
    pub fn page_ext_gstate_print_states(&self, index: usize) -> Result<Vec<ExtGStatePrintState>> {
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
            result.push(ExtGStatePrintState {
                name,
                overprint_stroke: extgstate_bool(
                    self,
                    &dict,
                    b"OP",
                    "an /ExtGState /OP entry must be a boolean",
                )?,
                overprint_fill: extgstate_bool(
                    self,
                    &dict,
                    b"op",
                    "an /ExtGState /op entry must be a boolean",
                )?,
                overprint_mode: extgstate_overprint_mode(self, &dict)?,
                rendering_intent: extgstate_rendering_intent(self, &dict)?,
                has_transfer: extgstate_presence(
                    self,
                    &dict,
                    b"TR",
                    "an /ExtGState /TR entry must be a name, dictionary or stream",
                )?,
                has_transfer2: extgstate_presence(
                    self,
                    &dict,
                    b"TR2",
                    "an /ExtGState /TR2 entry must be a name, dictionary or stream",
                )?,
                has_halftone: extgstate_presence(
                    self,
                    &dict,
                    b"HT",
                    "an /ExtGState /HT entry must be a name, dictionary or stream",
                )?,
            });
        }
        Ok(result)
    }
}

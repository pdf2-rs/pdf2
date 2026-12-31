//! Page `/Resources /ExtGState` blend mode entry (§8.4.5 Table 57).
//!
//! [`Document::page_ext_gstate_blend_states`] reads each named `/ExtGState`
//! resource's `/BM` entry, resolving indirect resource maps, state
//! dictionaries and values with the same entry and name bounds as the other
//! page resource readers. A `/BM` array reads as its first recognized
//! standard blend mode name. [`ExtGStateBlendEntries`] is the parallel
//! authoring payload used by
//! [`set_page_ext_gstate_blend`](crate::MutableDocument::set_page_ext_gstate_blend)
//! and
//! [`clear_page_ext_gstate_blend`](crate::MutableDocument::clear_page_ext_gstate_blend).

use alloc::string::String;
use alloc::vec::Vec;

use crate::annotation_style::BLEND_MODES;
use crate::caps;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};
use crate::page_extgstate::{MAX_EXTGSTATE_ENTRIES, extgstate_resolve};

/// Most entries inspected in one `/BM` blend mode array.
const MAX_BLEND_MODES: usize = 4096;

/// Blend mode entry of one named page `/ExtGState` resource (§8.4.5
/// Table 57).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtGStateBlendState {
    /// Resource name of the state in `/Resources /ExtGState`.
    pub name: String,
    /// `/BM` blend mode name, absent when the entry is missing, null or
    /// names no standard blend mode.
    ///
    /// An array reads as its first recognized standard blend mode name,
    /// resolving indirect array entries.
    pub blend_mode: Option<String>,
}

/// Alias for [`ExtGStateBlendState`].
pub type PageExtGStateBlendState = ExtGStateBlendState;

/// Blend mode entry to write into one named `/ExtGState` resource (§8.4.5
/// Table 57).
///
/// A `Some` value writes `/BM` as a name from the sixteen standard blend
/// modes; `None` removes it while preserving all other keys of the state
/// dictionary.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExtGStateBlendEntries {
    /// `/BM` blend mode name: `Normal`, `Multiply`, `Screen`, ... or
    /// `Luminosity`.
    pub blend_mode: Option<String>,
}

/// Validate a blend mode name against the sixteen standard names.
pub(crate) fn validate_blend_mode(name: &str) -> Result<()> {
    if BLEND_MODES.contains(&name) {
        Ok(())
    } else {
        Err(Error::malformed(
            "an /ExtGState /BM blend mode must be a standard blend mode name",
        ))
    }
}

/// Validate every field of a blend mode payload before the page changes.
pub(crate) fn validate_extgstate_blend_entries(entries: &ExtGStateBlendEntries) -> Result<()> {
    if let Some(mode) = &entries.blend_mode {
        validate_blend_mode(mode)?;
    }
    Ok(())
}

fn recognized_blend_name(name: &[u8]) -> Option<String> {
    let name = core::str::from_utf8(name).ok()?;
    BLEND_MODES.contains(&name).then(|| String::from(name))
}

fn blend_array_entry<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
) -> Result<Option<String>> {
    Ok(match extgstate_resolve(source, value)? {
        Some(Object::Name(name)) => recognized_blend_name(&name),
        _ => None,
    })
}

/// Read and validate one state dictionary's `/BM` blend mode entry.
///
/// An absent or null entry yields `None`. A name yields the recognized
/// standard mode name, or `None` for an unrecognized name. An array yields
/// its first recognized standard mode name, checking at most 4096 entries
/// and resolving indirect entries. Any other value type is refused.
pub(crate) fn extgstate_blend<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<Option<String>> {
    let Some(value) = dict.get(b"BM") else {
        return Ok(None);
    };
    match extgstate_resolve(source, value)? {
        None => Ok(None),
        Some(Object::Name(name)) => Ok(recognized_blend_name(&name)),
        Some(Object::Array(items)) => {
            for item in items.iter().take(MAX_BLEND_MODES) {
                if let Some(name) = blend_array_entry(source, item)? {
                    return Ok(Some(name));
                }
            }
            Ok(None)
        }
        Some(_) => Err(Error::malformed(
            "an /ExtGState /BM entry must be a name or array",
        )),
    }
}

impl Document {
    /// Read the `/BM` blend mode entry of page `index`'s effective
    /// `/Resources /ExtGState` dictionary (§8.4.5 Table 57).
    ///
    /// Returns one entry per named `/ExtGState` resource in dictionary order,
    /// resolving indirect resource dictionaries, state dictionaries and
    /// values. An absent page `/Resources`, absent or null `/ExtGState`, or a
    /// named entry whose value resolves to null yields no state; a `null`
    /// `/BM` value is reported as absent. A `/BM` name is reported when it is
    /// one of the sixteen standard blend modes; an array is reported as its
    /// first recognized standard blend mode name. A present `/BM` must
    /// otherwise be a name or array. The same entry, state, name and
    /// indirect-chain bounds as
    /// [`page_ext_gstate_print_states`](Self::page_ext_gstate_print_states)
    /// are enforced.
    pub fn page_ext_gstate_blend_states(&self, index: usize) -> Result<Vec<ExtGStateBlendState>> {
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
            result.push(ExtGStateBlendState {
                name,
                blend_mode: extgstate_blend(self, &dict)?,
            });
        }
        Ok(result)
    }
}

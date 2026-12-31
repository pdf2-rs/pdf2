//! Page `/Resources /ExtGState` font selection entry (§8.4.5 Table 57).
//!
//! [`Document::page_ext_gstate_font_states`] reads each named `/ExtGState`
//! resource's `/Font [font size]` entry, resolving indirect resource maps,
//! state dictionaries, font dictionaries and values with the same entry, name
//! and reference-chain bounds as the other page resource readers.
//! [`ExtGStateFontEntries`] is the parallel authoring payload used by
//! [`set_page_ext_gstate_font`](crate::MutableDocument::set_page_ext_gstate_font)
//! and
//! [`clear_page_ext_gstate_font`](crate::MutableDocument::clear_page_ext_gstate_font).

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page_extgstate::{MAX_EXTGSTATE_ENTRIES, extgstate_resolve};

const FONT_MALFORMED: &str = "an /ExtGState /Font entry must be an array of a font dictionary and a finite non-negative size";

/// Font selection entry of one named page `/ExtGState` resource (§8.4.5
/// Table 57).
#[derive(Debug, Clone, PartialEq)]
pub struct ExtGStateFontState {
    /// Resource name of the state in `/Resources /ExtGState`.
    pub name: String,
    /// The `/Font` font dictionary object id when the entry holds an indirect
    /// reference; `None` when the entry is absent, null, or carries a direct
    /// font dictionary.
    pub font: Option<ObjectId>,
    /// `/Font` font size in unscaled text space units, absent when the entry
    /// is missing or null.
    pub font_size: Option<f64>,
}

/// Alias for [`ExtGStateFontState`].
pub type PageExtGStateFontState = ExtGStateFontState;

/// Font selection entry to write into one named `/ExtGState` resource
/// (§8.4.5 Table 57).
///
/// Both fields must be `Some` to write `/Font [font size]`; both `None`
/// removes the `/Font` entry. Supplying only one field is refused before the
/// document changes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExtGStateFontEntries {
    /// `/Font` font dictionary reference.
    pub font: Option<ObjectId>,
    /// `/Font` font size in unscaled text space units; must be finite and
    /// non-negative.
    pub font_size: Option<f64>,
}

/// Validate a font size value.
pub(crate) fn validate_font_size(size: f64) -> Result<()> {
    if size.is_finite() && size >= 0.0 {
        Ok(())
    } else {
        Err(Error::malformed(
            "an /ExtGState /Font size must be a finite non-negative number",
        ))
    }
}

/// Validate every field of a font selection payload before the page changes.
pub(crate) fn validate_extgstate_font_entries(entries: &ExtGStateFontEntries) -> Result<()> {
    match (entries.font, entries.font_size) {
        (None, None) => Ok(()),
        (Some(_), Some(size)) => validate_font_size(size),
        _ => Err(Error::malformed(
            "an /ExtGState /Font payload must supply both a font reference and a size, or neither",
        )),
    }
}

/// Validate that `value` resolves to a font dictionary.
pub(crate) fn validate_extgstate_font_dictionary<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
) -> Result<()> {
    let font = match extgstate_resolve(source, value)? {
        Some(Object::Dictionary(font)) => font,
        _ => {
            return Err(Error::malformed(
                "an /ExtGState /Font font must be a dictionary",
            ));
        }
    };
    if font.entries().len() > MAX_EXTGSTATE_ENTRIES {
        return Err(Error::TooMany {
            what: "an /ExtGState /Font font dictionary's entries",
            limit: MAX_EXTGSTATE_ENTRIES,
        });
    }
    let typed = match font.get(b"Type") {
        None => false,
        Some(value) => match extgstate_resolve(source, value)? {
            None => false,
            Some(Object::Name(name)) if name.as_slice() == b"Font" => true,
            Some(_) => {
                return Err(Error::malformed(
                    "an /ExtGState /Font font dictionary must have /Type /Font",
                ));
            }
        },
    };
    let subtype = match font.get(b"Subtype") {
        None => false,
        Some(value) => match extgstate_resolve(source, value)? {
            None => false,
            Some(Object::Name(name)) if !name.is_empty() => true,
            Some(_) => {
                return Err(Error::malformed(
                    "an /ExtGState /Font font dictionary /Subtype must be a name",
                ));
            }
        },
    };
    if !typed && !subtype {
        return Err(Error::malformed(
            "an /ExtGState /Font entry must reference a font dictionary",
        ));
    }
    Ok(())
}

fn font_size<S: ObjectSource + ?Sized>(source: &S, value: &Object) -> Result<f64> {
    let size = match extgstate_resolve(source, value)? {
        Some(Object::Real(size)) => size,
        Some(Object::Integer(size)) => size as f64,
        _ => {
            return Err(Error::malformed(
                "an /ExtGState /Font size must be a finite non-negative number",
            ));
        }
    };
    validate_font_size(size)?;
    Ok(size)
}

/// Read and validate one state dictionary's `/Font` entry.
///
/// Returns the indirect font dictionary id (when the font is a reference) and
/// the validated size; both are `None` when the entry is missing or null.
pub(crate) fn extgstate_font<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<(Option<ObjectId>, Option<f64>)> {
    let Some(value) = dict.get(b"Font") else {
        return Ok((None, None));
    };
    let Some(resolved) = extgstate_resolve(source, value)? else {
        return Ok((None, None));
    };
    let Object::Array(items) = resolved else {
        return Err(Error::malformed(FONT_MALFORMED));
    };
    if items.len() != 2 {
        return Err(Error::malformed(FONT_MALFORMED));
    }
    validate_extgstate_font_dictionary(source, &items[0])?;
    let size = font_size(source, &items[1])?;
    Ok((items[0].as_reference(), Some(size)))
}

impl Document {
    /// Read the `/Font [font size]` font selection entry of page `index`'s
    /// effective `/Resources /ExtGState` dictionary (§8.4.5 Table 57).
    ///
    /// Returns one entry per named `/ExtGState` resource in dictionary order,
    /// resolving indirect resource dictionaries, state dictionaries, font
    /// dictionaries and values. An absent page `/Resources`, absent or null
    /// `/ExtGState`, or a named entry whose value resolves to null yields no
    /// state; a `null` `/Font` value is reported as absent. A present `/Font`
    /// must be an array of exactly two elements: a font dictionary (direct or
    /// an indirect reference to one) and a finite non-negative size number.
    /// The same entry, state, name and indirect-chain bounds as
    /// [`page_ext_gstate_print_states`](Self::page_ext_gstate_print_states)
    /// are enforced.
    pub fn page_ext_gstate_font_states(&self, index: usize) -> Result<Vec<ExtGStateFontState>> {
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
            let (font, font_size) = extgstate_font(self, &dict)?;
            result.push(ExtGStateFontState {
                name,
                font,
                font_size,
            });
        }
        Ok(result)
    }
}

//! Page `/Resources /ExtGState` black-generation and undercolour-removal
//! functions (§8.4.5 Table 57).
//!
//! [`Document::page_ext_gstate_color_function_states`] reads each named
//! `/ExtGState` resource's `/BG`, `/BG2`, `/UCR` and `/UCR2` entries,
//! resolving indirect resource maps, state dictionaries, function arrays and
//! values with the same entry and name bounds as the other page resource
//! readers. [`ExtGStateColorFunctionEntries`] is the parallel authoring payload
//! used by
//! [`set_page_ext_gstate_color_functions`](crate::MutableDocument::set_page_ext_gstate_color_functions)
//! and
//! [`clear_page_ext_gstate_color_functions`](crate::MutableDocument::clear_page_ext_gstate_color_functions).

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::caps;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, Stream};
use crate::page_extgstate::{MAX_EXTGSTATE_ENTRIES, extgstate_resolve};

/// Longest chain of nested type 3 stitching functions followed.
const MAX_FUNCTION_DEPTH: usize = 8;

const FUNCTION_SHAPE: &str = "an /ExtGState colour function must be a name, dictionary or stream";
const FUNCTION_NAME: &str = "an /ExtGState colour function name must not be empty or contain NUL";

/// A function value carried by an `/ExtGState` colour-function entry
/// (§8.4.5 Table 57).
///
/// A PDF function is represented by a name (such as `/Default`), a function
/// dictionary or a function stream. Arrays are not a function value on their
/// own; `/BG` and `/BG2` accept an array of functions, which is held as a list
/// by [`ExtGStateColorFunctionState`] and
/// [`ExtGStateColorFunctionEntries`].
#[derive(Debug, Clone, PartialEq)]
pub enum ExtGStateColorFunction {
    /// A function name, decoded and bounded to 4096 bytes.
    Name(String),
    /// A function dictionary, bounded to 4096 entries.
    Dictionary(Dictionary),
    /// A function stream, bounded to 4096 dictionary entries.
    Stream(Stream),
}

/// Black-generation and undercolour-removal functions of one named page
/// `/ExtGState` resource (§8.4.5 Table 57).
#[derive(Debug, Clone, PartialEq)]
pub struct ExtGStateColorFunctionState {
    /// Resource name of the state in `/Resources /ExtGState`.
    pub name: String,
    /// `/BG` black-generation function or array of functions, absent when the
    /// entry is missing or null. A single function is reported as a
    /// one-element list.
    pub black_generation: Option<Vec<ExtGStateColorFunction>>,
    /// `/BG2` alternate black-generation function or array of functions,
    /// absent when the entry is missing or null. A single function is reported
    /// as a one-element list.
    pub black_generation_2: Option<Vec<ExtGStateColorFunction>>,
    /// `/UCR` undercolour-removal function, absent when the entry is missing
    /// or null.
    pub undercolor_removal: Option<ExtGStateColorFunction>,
    /// `/UCR2` alternate undercolour-removal function, absent when the entry
    /// is missing or null.
    pub undercolor_removal_2: Option<ExtGStateColorFunction>,
}

/// Alias for [`ExtGStateColorFunctionState`].
pub type PageExtGStateColorFunctionState = ExtGStateColorFunctionState;

/// Black-generation and undercolour-removal entries to write into one named
/// `/ExtGState` resource (§8.4.5 Table 57).
///
/// Each `Some` value writes the matching entry; `None` removes it while
/// preserving existing unrelated state keys. `/BG` and `/BG2` are lists of
/// functions: a one-element list writes the function directly and a longer
/// list writes a PDF array, both of which read back as a list. `/UCR` and
/// `/UCR2` write a single function. A function stream is embedded as a fresh
/// indirect stream object.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExtGStateColorFunctionEntries {
    /// `/BG` black-generation function or array of functions.
    pub black_generation: Option<Vec<ExtGStateColorFunction>>,
    /// `/BG2` alternate black-generation function or array of functions.
    pub black_generation_2: Option<Vec<ExtGStateColorFunction>>,
    /// `/UCR` undercolour-removal function.
    pub undercolor_removal: Option<ExtGStateColorFunction>,
    /// `/UCR2` alternate undercolour-removal function.
    pub undercolor_removal_2: Option<ExtGStateColorFunction>,
}

fn validate_name(name: &str, what: &'static str) -> Result<()> {
    if name.is_empty() || name.as_bytes().contains(&0) {
        return Err(Error::malformed(what));
    }
    if name.len() > caps::MAX_TEXT_BYTES {
        return Err(Error::TooMany {
            what: "an /ExtGState colour function name",
            limit: caps::MAX_TEXT_BYTES,
        });
    }
    Ok(())
}

fn function_number<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
    what: &'static str,
) -> Result<f64> {
    let number = match extgstate_resolve(source, value)? {
        Some(Object::Integer(number)) => number as f64,
        Some(Object::Real(number)) => number,
        _ => return Err(Error::malformed(what)),
    };
    if !number.is_finite() {
        return Err(Error::malformed(what));
    }
    Ok(number)
}

fn validate_number_array<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
    what: &'static str,
) -> Result<()> {
    let Some(resolved) = extgstate_resolve(source, value)? else {
        return Err(Error::malformed(what));
    };
    let Object::Array(items) = resolved else {
        return Err(Error::malformed(what));
    };
    if items.len() > MAX_EXTGSTATE_ENTRIES {
        return Err(Error::TooMany {
            what: "an /ExtGState colour function number array",
            limit: MAX_EXTGSTATE_ENTRIES,
        });
    }
    for item in &items {
        function_number(source, item, what)?;
    }
    Ok(())
}

fn validate_positive_number<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
    what: &'static str,
) -> Result<()> {
    if function_number(source, value, what)? > 0.0 {
        Ok(())
    } else {
        Err(Error::malformed(what))
    }
}

fn validate_function_dict<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
    depth: usize,
) -> Result<()> {
    if dict.entries().len() > MAX_EXTGSTATE_ENTRIES {
        return Err(Error::TooMany {
            what: "an /ExtGState colour function dictionary's entries",
            limit: MAX_EXTGSTATE_ENTRIES,
        });
    }
    if depth > MAX_FUNCTION_DEPTH {
        return Err(Error::malformed(
            "an /ExtGState colour function nesting is too deep",
        ));
    }
    const NUMBER_ARRAYS: [&[u8]; 9] = [
        b"Domain", b"Range", b"C0", b"C1", b"Bounds", b"Encode", b"Decode", b"Size", b"Matrix",
    ];
    for key in NUMBER_ARRAYS {
        if let Some(value) = dict.get(key) {
            validate_number_array(
                source,
                value,
                "an /ExtGState colour function number array must hold finite numbers",
            )?;
        }
    }
    if let Some(value) = dict.get(b"FunctionType") {
        match extgstate_resolve(source, value)? {
            Some(Object::Integer(kind)) if (0..=4).contains(&kind) => {}
            _ => {
                return Err(Error::malformed(
                    "an /ExtGState colour function /FunctionType must be an integer from 0 to 4",
                ));
            }
        }
    }
    if let Some(value) = dict.get(b"N") {
        validate_positive_number(
            source,
            value,
            "an /ExtGState colour function /N must be a finite positive number",
        )?;
    }
    if let Some(value) = dict.get(b"Functions") {
        let Some(resolved) = extgstate_resolve(source, value)? else {
            return Err(Error::malformed(
                "an /ExtGState colour function /Functions entry must be an array",
            ));
        };
        let Object::Array(items) = resolved else {
            return Err(Error::malformed(
                "an /ExtGState colour function /Functions entry must be an array",
            ));
        };
        if items.len() > MAX_EXTGSTATE_ENTRIES {
            return Err(Error::TooMany {
                what: "an /ExtGState colour function /Functions array",
                limit: MAX_EXTGSTATE_ENTRIES,
            });
        }
        for item in &items {
            color_function(source, item, depth + 1)?;
        }
    }
    Ok(())
}

fn color_function<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
    depth: usize,
) -> Result<ExtGStateColorFunction> {
    let resolved =
        extgstate_resolve(source, value)?.ok_or_else(|| Error::malformed(FUNCTION_SHAPE))?;
    match resolved {
        Object::Name(name) => {
            if name.is_empty() || name.contains(&0) {
                return Err(Error::malformed(FUNCTION_NAME));
            }
            Ok(ExtGStateColorFunction::Name(caps::bytes(&name)?))
        }
        Object::Dictionary(dict) => {
            validate_function_dict(source, &dict, depth)?;
            Ok(ExtGStateColorFunction::Dictionary(dict))
        }
        Object::Stream(stream) => {
            validate_function_dict(source, stream.dict(), depth)?;
            Ok(ExtGStateColorFunction::Stream(stream))
        }
        _ => Err(Error::malformed(FUNCTION_SHAPE)),
    }
}

fn read_function_list<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<Vec<ExtGStateColorFunction>>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    let Some(resolved) = extgstate_resolve(source, value)? else {
        return Ok(None);
    };
    let items = match resolved {
        Object::Array(items) => {
            if items.is_empty() {
                return Err(Error::malformed(what));
            }
            if items.len() > MAX_EXTGSTATE_ENTRIES {
                return Err(Error::TooMany {
                    what: "an /ExtGState colour-function array",
                    limit: MAX_EXTGSTATE_ENTRIES,
                });
            }
            items
        }
        other => vec![other],
    };
    let mut functions = Vec::with_capacity(items.len());
    for item in &items {
        functions.push(color_function(source, item, 0)?);
    }
    Ok(Some(functions))
}

fn read_function<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<ExtGStateColorFunction>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    let Some(resolved) = extgstate_resolve(source, value)? else {
        return Ok(None);
    };
    if matches!(resolved, Object::Array(_)) {
        return Err(Error::malformed(what));
    }
    Ok(Some(color_function(source, &resolved, 0)?))
}

type ColorFunctionFields = (
    Option<Vec<ExtGStateColorFunction>>,
    Option<Vec<ExtGStateColorFunction>>,
    Option<ExtGStateColorFunction>,
    Option<ExtGStateColorFunction>,
);

fn read_color_functions<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<ColorFunctionFields> {
    Ok((
        read_function_list(
            source,
            dict,
            b"BG",
            "an /ExtGState /BG entry must be a function or a non-empty array of functions",
        )?,
        read_function_list(
            source,
            dict,
            b"BG2",
            "an /ExtGState /BG2 entry must be a function or a non-empty array of functions",
        )?,
        read_function(
            source,
            dict,
            b"UCR",
            "an /ExtGState /UCR entry must be a function name, dictionary or stream",
        )?,
        read_function(
            source,
            dict,
            b"UCR2",
            "an /ExtGState /UCR2 entry must be a function name, dictionary or stream",
        )?,
    ))
}

/// Validate the `/BG`, `/BG2`, `/UCR` and `/UCR2` entries of one existing
/// `/ExtGState` state dictionary with the same rules the reader uses.
pub(crate) fn validate_extgstate_color_functions<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
) -> Result<()> {
    read_color_functions(source, dict).map(|_| ())
}

fn validate_function<S: ObjectSource + ?Sized>(
    source: &S,
    function: &ExtGStateColorFunction,
    depth: usize,
) -> Result<()> {
    match function {
        ExtGStateColorFunction::Name(name) => validate_name(name, FUNCTION_NAME),
        ExtGStateColorFunction::Dictionary(dict) => validate_function_dict(source, dict, depth),
        ExtGStateColorFunction::Stream(stream) => {
            validate_function_dict(source, stream.dict(), depth)
        }
    }
}

fn validate_function_list<S: ObjectSource + ?Sized>(
    source: &S,
    list: &[ExtGStateColorFunction],
    what: &'static str,
) -> Result<()> {
    if list.is_empty() {
        return Err(Error::malformed(what));
    }
    if list.len() > MAX_EXTGSTATE_ENTRIES {
        return Err(Error::TooMany {
            what: "an /ExtGState colour-function array",
            limit: MAX_EXTGSTATE_ENTRIES,
        });
    }
    for function in list {
        validate_function(source, function, 0)?;
    }
    Ok(())
}

/// Validate every field of a colour-function authoring payload before the
/// page changes.
pub(crate) fn validate_extgstate_color_function_entries<S: ObjectSource + ?Sized>(
    source: &S,
    entries: &ExtGStateColorFunctionEntries,
) -> Result<()> {
    if let Some(list) = &entries.black_generation {
        validate_function_list(
            source,
            list,
            "an /ExtGState /BG entry must be a function or a non-empty array of functions",
        )?;
    }
    if let Some(list) = &entries.black_generation_2 {
        validate_function_list(
            source,
            list,
            "an /ExtGState /BG2 entry must be a function or a non-empty array of functions",
        )?;
    }
    if let Some(function) = &entries.undercolor_removal {
        validate_function(source, function, 0)?;
    }
    if let Some(function) = &entries.undercolor_removal_2 {
        validate_function(source, function, 0)?;
    }
    Ok(())
}

impl Document {
    /// Read the `/BG`, `/BG2`, `/UCR` and `/UCR2` black-generation and
    /// undercolour-removal functions of page `index`'s effective
    /// `/Resources /ExtGState` dictionary (§8.4.5 Table 57).
    ///
    /// Returns one entry per named `/ExtGState` resource in dictionary order,
    /// resolving indirect resource dictionaries, state dictionaries, function
    /// arrays and values. An absent page `/Resources`, absent or null
    /// `/ExtGState`, or a named entry whose value resolves to null yields no
    /// state; each `null` field value is reported as absent. A present `/BG`
    /// or `/BG2` value must be a function or a non-empty array of functions,
    /// reported as a list; `/UCR` and `/UCR2` must be a function name,
    /// dictionary or stream, and an array is refused. Function names are
    /// bounded to 4096 bytes, function dictionaries and streams to 4096
    /// entries, and a function's numeric arrays and `/N` must hold finite,
    /// bounded values. The same entry, state, name and indirect-chain bounds
    /// as [`page_ext_gstate_print_states`](Self::page_ext_gstate_print_states)
    /// are enforced.
    pub fn page_ext_gstate_color_function_states(
        &self,
        index: usize,
    ) -> Result<Vec<ExtGStateColorFunctionState>> {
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
            let (black_generation, black_generation_2, undercolor_removal, undercolor_removal_2) =
                read_color_functions(self, &dict)?;
            result.push(ExtGStateColorFunctionState {
                name,
                black_generation,
                black_generation_2,
                undercolor_removal,
                undercolor_removal_2,
            });
        }
        Ok(result)
    }
}

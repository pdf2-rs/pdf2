//! Shading value and `/Function` resolution helpers (§8.7.4 Table 77).

use alloc::vec::Vec;

use crate::document::ObjectSource;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};
use crate::page_shading_resources::{MAX_SHADING_ENTRIES, ShadingFunction};

/// Longest chain of indirect references followed for one value.
const MAX_REFERENCE_DEPTH: usize = 32;
/// Deepest nested type 3 stitching function followed.
const MAX_FUNCTION_DEPTH: usize = 8;

/// Resolve an indirect reference chain, treating null as absent.
pub(crate) fn shading_resolve<S: ObjectSource + ?Sized>(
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
            "a shading indirect reference chain is too deep",
        )),
        Object::Null => Ok(None),
        other => Ok(Some(other)),
    }
}

fn finite_number<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
    what: &'static str,
) -> Result<f64> {
    let number = match shading_resolve(source, value)? {
        Some(Object::Integer(number)) => number as f64,
        Some(Object::Real(number)) => number,
        _ => return Err(Error::malformed(what)),
    };
    if !number.is_finite() {
        return Err(Error::malformed(what));
    }
    Ok(number)
}

/// Read an array of finite numbers with a 4096-entry cap.
pub(crate) fn number_array<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
    what: &'static str,
) -> Result<Vec<f64>> {
    let resolved = shading_resolve(source, value)?.ok_or_else(|| Error::malformed(what))?;
    let Object::Array(items) = resolved else {
        return Err(Error::malformed(what));
    };
    if items.len() > MAX_SHADING_ENTRIES {
        return Err(Error::TooMany {
            what,
            limit: MAX_SHADING_ENTRIES,
        });
    }
    let mut numbers = Vec::with_capacity(items.len());
    for item in &items {
        numbers.push(finite_number(source, item, what)?);
    }
    Ok(numbers)
}

/// Read an array of exactly `N` finite numbers.
pub(crate) fn exact_numbers<S: ObjectSource + ?Sized, const N: usize>(
    source: &S,
    value: &Object,
    what: &'static str,
) -> Result<[f64; N]> {
    let numbers = number_array(source, value, what)?;
    <[f64; N]>::try_from(numbers).map_err(|_| Error::malformed(what))
}

/// Read a `/Function` value: a function dictionary or stream, validated to the
/// same entry, nesting and numeric caps as the other function readers.
pub(crate) fn read_shading_function<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
) -> Result<ShadingFunction> {
    let resolved = shading_resolve(source, value)?.ok_or_else(|| {
        Error::malformed("a shading /Function must be a function dictionary or stream")
    })?;
    match resolved {
        Object::Dictionary(dict) => {
            validate_function_dict(source, &dict, 0)?;
            Ok(ShadingFunction::Dictionary(dict))
        }
        Object::Stream(stream) => {
            validate_function_dict(source, stream.dict(), 0)?;
            Ok(ShadingFunction::Stream(stream))
        }
        _ => Err(Error::malformed(
            "a shading /Function must be a function dictionary or stream",
        )),
    }
}

/// Validate an author-supplied function payload.
pub(crate) fn validate_function_value<S: ObjectSource + ?Sized>(
    source: &S,
    function: &ShadingFunction,
) -> Result<()> {
    match function {
        ShadingFunction::Dictionary(dict) => validate_function_dict(source, dict, 0),
        ShadingFunction::Stream(stream) => validate_function_dict(source, stream.dict(), 0),
    }
}

/// Validate a function dictionary (or stream dictionary) shape.
pub(crate) fn validate_function_dict<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
    depth: usize,
) -> Result<()> {
    if dict.entries().len() > MAX_SHADING_ENTRIES {
        return Err(Error::TooMany {
            what: "a shading function dictionary's entries",
            limit: MAX_SHADING_ENTRIES,
        });
    }
    if depth > MAX_FUNCTION_DEPTH {
        return Err(Error::malformed("a shading function nest is too deep"));
    }
    const NUMBER_ARRAYS: [&[u8]; 9] = [
        b"Domain", b"Range", b"C0", b"C1", b"Bounds", b"Encode", b"Decode", b"Size", b"Matrix",
    ];
    for key in NUMBER_ARRAYS {
        if let Some(value) = dict.get(key) {
            number_array(
                source,
                value,
                "a shading function number array must hold finite numbers",
            )?;
        }
    }
    if let Some(value) = dict.get(b"FunctionType") {
        match shading_resolve(source, value)? {
            Some(Object::Integer(kind)) if (0..=4).contains(&kind) => {}
            _ => {
                return Err(Error::malformed(
                    "a shading function /FunctionType must be an integer from 0 to 4",
                ));
            }
        }
    }
    if let Some(value) = dict.get(b"N") {
        let n = finite_number(
            source,
            value,
            "a shading function /N must be a finite positive number",
        )?;
        if n <= 0.0 {
            return Err(Error::malformed(
                "a shading function /N must be a finite positive number",
            ));
        }
    }
    if let Some(value) = dict.get(b"Functions") {
        let resolved = shading_resolve(source, value)?.ok_or_else(|| {
            Error::malformed("a shading function /Functions entry must be an array")
        })?;
        let Object::Array(items) = resolved else {
            return Err(Error::malformed(
                "a shading function /Functions entry must be an array",
            ));
        };
        if items.len() > MAX_SHADING_ENTRIES {
            return Err(Error::TooMany {
                what: "a shading function /Functions array",
                limit: MAX_SHADING_ENTRIES,
            });
        }
        for item in &items {
            shading_function_nested(source, item, depth + 1)?;
        }
    }
    Ok(())
}

fn shading_function_nested<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
    depth: usize,
) -> Result<()> {
    let resolved = shading_resolve(source, value)?.ok_or_else(|| {
        Error::malformed("a shading function must be a function dictionary or stream")
    })?;
    match resolved {
        Object::Dictionary(dict) => validate_function_dict(source, &dict, depth),
        Object::Stream(stream) => validate_function_dict(source, stream.dict(), depth),
        _ => Err(Error::malformed(
            "a shading function must be a function dictionary or stream",
        )),
    }
}

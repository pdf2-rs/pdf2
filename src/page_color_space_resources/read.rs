//! Bounded colour-space resource reader and validation helpers.

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page_default_colorspaces::{
    MAX_COLOR_SPACE_ENTRIES, read_colour_space_map, resolve_chain, validate_default_color_space,
};

use super::families::{
    parse_cal_gray, parse_cal_rgb, parse_device_n, parse_icc_based, parse_indexed, parse_lab,
    parse_pattern, parse_separation,
};
use super::{PageColorSpaceDetails, PageColorSpaceResource};

pub(super) enum Inspected {
    Stream(Dictionary),
    Dictionary(Dictionary),
    Array(Vec<Object>),
    String,
    Name(Vec<u8>),
    Integer(i64),
    Real(f64),
    Null,
    Reference(ObjectId),
    Other,
}

pub(super) fn inspect_object(object: &Object) -> Inspected {
    match object {
        Object::Stream(stream) => Inspected::Stream(stream.dict().clone()),
        Object::Dictionary(dict) => Inspected::Dictionary(dict.clone()),
        Object::Array(items) => Inspected::Array(items.clone()),
        Object::String(_) => Inspected::String,
        Object::Name(name) => Inspected::Name(name.clone()),
        Object::Integer(value) => Inspected::Integer(*value),
        Object::Real(value) => Inspected::Real(*value),
        Object::Null => Inspected::Null,
        Object::Reference(id) => Inspected::Reference(*id),
        Object::Boolean(_) => Inspected::Other,
    }
}

pub(super) fn inspect_id<S: ObjectSource + ?Sized>(source: &S, id: ObjectId) -> Result<Inspected> {
    let mut step = Inspected::Other;
    source.with_object(id, |object| {
        step = inspect_object(object);
        Ok(())
    })?;
    Ok(step)
}

pub(super) fn resolve_inspected<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
) -> Result<Inspected> {
    let mut current = value.clone();
    for _ in 0..32 {
        match current {
            Object::Reference(id) => match inspect_id(source, id)? {
                Inspected::Reference(next) => current = Object::Reference(next),
                other => return Ok(other),
            },
            other => return Ok(inspect_object(&other)),
        }
    }
    Err(Error::malformed(
        "a colour space indirect reference chain is too deep",
    ))
}

pub(super) fn check_resolved<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
    accept: fn(&Inspected) -> bool,
    what: &'static str,
) -> Result<()> {
    let mut current = value.clone();
    for _ in 0..32 {
        match current {
            Object::Reference(id) => match inspect_id(source, id)? {
                Inspected::Reference(next) => current = Object::Reference(next),
                other if accept(&other) => return Ok(()),
                _ => return Err(Error::malformed(what)),
            },
            other if accept(&inspect_object(&other)) => return Ok(()),
            _ => return Err(Error::malformed(what)),
        }
    }
    Err(Error::malformed(what))
}

pub(super) fn is_function(inspected: &Inspected) -> bool {
    matches!(inspected, Inspected::Stream(_) | Inspected::Dictionary(_))
}

pub(super) fn is_lookup(inspected: &Inspected) -> bool {
    matches!(inspected, Inspected::Stream(_) | Inspected::String)
}

pub(super) fn number<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
    what: &'static str,
) -> Result<f64> {
    match resolve_inspected(source, value)? {
        Inspected::Integer(value) => Ok(value as f64),
        Inspected::Real(value) if value.is_finite() => Ok(value),
        _ => Err(Error::malformed(what)),
    }
}

pub(super) fn integer<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
    what: &'static str,
) -> Result<i64> {
    match resolve_inspected(source, value)? {
        Inspected::Integer(value) => Ok(value),
        _ => Err(Error::malformed(what)),
    }
}

pub(super) fn number_array<const N: usize, S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<[f64; N]>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match resolve_inspected(source, value)? {
        Inspected::Null => Ok(None),
        Inspected::Array(items) => {
            if items.len() != N {
                return Err(Error::malformed(what));
            }
            let mut out = [0.0; N];
            for (slot, item) in out.iter_mut().zip(items.iter()) {
                *slot = number(source, item, what)?;
            }
            Ok(Some(out))
        }
        _ => Err(Error::malformed(what)),
    }
}

pub(super) fn optional_gamma<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
    what: &'static str,
) -> Result<Option<f64>> {
    let Some(value) = dict.get(b"Gamma") else {
        return Ok(None);
    };
    match resolve_inspected(source, value)? {
        Inspected::Null => Ok(None),
        _ => {
            let gamma = number(source, value, what)?;
            if gamma > 0.0 {
                Ok(Some(gamma))
            } else {
                Err(Error::malformed(what))
            }
        }
    }
}

pub(super) fn optional_gamma_triple<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
    what: &'static str,
) -> Result<Option<[f64; 3]>> {
    let Some(gamma) = number_array::<3, S>(source, dict, b"Gamma", what)? else {
        return Ok(None);
    };
    if gamma.iter().all(|value| *value > 0.0) {
        Ok(Some(gamma))
    } else {
        Err(Error::malformed(what))
    }
}

pub(super) fn name_text<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
    what: &'static str,
) -> Result<String> {
    match resolve_inspected(source, value)? {
        Inspected::Name(bytes) if !bytes.is_empty() => caps::bytes(&bytes),
        _ => Err(Error::malformed(what)),
    }
}

pub(super) fn colour_space_object<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
    what: &'static str,
) -> Result<Object> {
    let object = resolve_chain(source, value, what)?.ok_or_else(|| Error::malformed(what))?;
    validate_default_color_space(&object)?;
    Ok(object)
}

pub(super) fn optional_name<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<String>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match resolve_inspected(source, value)? {
        Inspected::Null => Ok(None),
        _ => Ok(Some(name_text(source, value, what)?)),
    }
}

pub(super) fn optional_dict<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<Dictionary>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match resolve_inspected(source, value)? {
        Inspected::Null => Ok(None),
        Inspected::Dictionary(found) => {
            if found.entries().len() > MAX_COLOR_SPACE_ENTRIES {
                return Err(Error::TooMany {
                    what: "a colour space dictionary's entries",
                    limit: MAX_COLOR_SPACE_ENTRIES,
                });
            }
            Ok(Some(found))
        }
        _ => Err(Error::malformed(what)),
    }
}

pub(super) fn parse_colour_space<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
) -> Result<(String, PageColorSpaceDetails)> {
    validate_default_color_space(value)?;
    match value {
        Object::Name(name) => Ok((caps::bytes(name)?, PageColorSpaceDetails::Named)),
        Object::Array(items) => {
            let Object::Name(family) = &items[0] else {
                return Err(Error::malformed(
                    "a colour space array must begin with a colour space family name",
                ));
            };
            let family_name = caps::bytes(family)?;
            let details = match family.as_slice() {
                b"CalGray" => parse_cal_gray(source, items)?,
                b"CalRGB" => parse_cal_rgb(source, items)?,
                b"Lab" => parse_lab(source, items)?,
                b"ICCBased" => parse_icc_based(source, items)?,
                b"Indexed" => parse_indexed(source, items)?,
                b"Separation" => parse_separation(source, items)?,
                b"DeviceN" => parse_device_n(source, items)?,
                b"Pattern" => parse_pattern(source, items)?,
                _ => PageColorSpaceDetails::Other,
            };
            Ok((family_name, details))
        }
        _ => Err(Error::malformed(
            "a colour space entry must be a name or an array",
        )),
    }
}

/// Validate one authored colour-space value, including references nested in
/// its arrays, before the document changes.
pub(crate) fn validate_colour_space_value<S: ObjectSource + ?Sized>(
    source: &S,
    value: &Object,
) -> Result<()> {
    parse_colour_space(source, value).map(|_| ())
}

/// Validate every value of an already-read `/ColorSpace` map. A `null` value
/// is treated as absent; indirect values are resolved only for validation.
pub(crate) fn validate_colour_space_values<S: ObjectSource + ?Sized>(
    source: &S,
    map: &Dictionary,
) -> Result<()> {
    for (_, value) in map.iter() {
        if matches!(value, Object::Null) {
            continue;
        }
        let Some(object) = resolve_chain(
            source,
            value,
            "a /ColorSpace value indirect reference chain is too deep",
        )?
        else {
            continue;
        };
        validate_colour_space_value(source, &object)?;
    }
    Ok(())
}

impl Document {
    /// Read page `index`'s effective `/Resources /ColorSpace` entries
    /// (§8.6.5).
    ///
    /// Returns one [`PageColorSpaceResource`] per named entry in dictionary
    /// order, resolving indirect resource maps, `/ColorSpace` values and
    /// profile streams. An absent or `null` `/Resources` or `/ColorSpace`
    /// returns an empty list, and a `null` entry value is skipped. Bare names
    /// yield [`PageColorSpaceDetails::Named`]; arrays are parsed for
    /// `/CalGray`, `/CalRGB`, `/Lab`, `/ICCBased`, `/Indexed`, `/Separation`,
    /// `/DeviceN` (including `/Attributes`) and `/Pattern`, while other array
    /// families are preserved as [`PageColorSpaceDetails::Other`]. A
    /// non-dictionary map, more than 4096 entries or nested values, an
    /// over-long or empty name, an over-deep or cyclic indirect chain and
    /// malformed family arrays, numbers, references or attribute dictionaries
    /// are refused.
    pub fn page_color_space_resources(&self, index: usize) -> Result<Vec<PageColorSpaceResource>> {
        let resources = match self.with_page(index, |page| Ok(page.resources.clone()))? {
            Some(resources) => resources,
            None => return Ok(Vec::new()),
        };
        let Some(map) = read_colour_space_map(self, &resources)? else {
            return Ok(Vec::new());
        };
        let mut out = Vec::with_capacity(map.entries().len());
        for (name, value) in map.iter() {
            if matches!(value, Object::Null) {
                continue;
            }
            let object_id = match value {
                Object::Reference(id) => Some(*id),
                _ => None,
            };
            let Some(color_space) = resolve_chain(
                self,
                value,
                "a /ColorSpace value indirect reference chain is too deep",
            )?
            else {
                continue;
            };
            let (family, details) = parse_colour_space(self, &color_space)?;
            out.push(PageColorSpaceResource {
                name: caps::bytes(name)?,
                object_id,
                family,
                color_space,
                details,
            });
        }
        Ok(out)
    }
}

//! Bounded `/MK` background/border reads for generated form appearances.

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

/// Ceiling on a widget style array or dictionary, matching the other readers.
const MAX_ENTRIES: usize = 4096;

fn too_many(what: &'static str) -> Error {
    Error::TooMany {
        what,
        limit: MAX_ENTRIES,
    }
}

/// Resolve a style array with a ceiling both before and after `resolve`:
/// resolving a direct array follows and clones every referenced element, so an
/// oversized crafted array must be refused before it can expand.
fn style_array(
    source: &MutableDocument,
    value: &Object,
    what: &'static str,
) -> Result<Option<Vec<Object>>> {
    if let Object::Array(items) = value
        && items.len() > MAX_ENTRIES
    {
        return Err(too_many(what));
    }
    let Some(Object::Array(items)) = source.resolve(Some(value))? else {
        return Ok(None);
    };
    if items.len() > MAX_ENTRIES {
        return Err(too_many(what));
    }
    Ok(Some(items))
}

pub(super) fn rgb(color: [f64; 3]) -> String {
    alloc::format!("{:.4} {:.4} {:.4}", color[0], color[1], color[2])
}

fn component(source: &MutableDocument, value: &Object) -> Result<Option<f64>> {
    Ok(match source.resolve(Some(value))? {
        Some(Object::Real(value)) if value.is_finite() => Some(value.clamp(0.0, 1.0)),
        Some(Object::Integer(value)) => Some((value as f64).clamp(0.0, 1.0)),
        _ => None,
    })
}

pub(super) fn mk_color(
    source: &MutableDocument,
    dict: &Dictionary,
    key: &[u8],
) -> Result<Option<[f64; 3]>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    let Some(items) = style_array(source, value, "a form widget /MK colour array's entries")?
    else {
        return Ok(None);
    };
    let mut components = Vec::with_capacity(items.len());
    for item in items {
        match component(source, &item)? {
            Some(value) => components.push(value),
            None => return Ok(None),
        }
    }
    Ok(match components.as_slice() {
        [gray] => Some([*gray, *gray, *gray]),
        [red, green, blue] => Some([*red, *green, *blue]),
        [cyan, magenta, yellow, black] => Some([
            (1.0 - cyan) * (1.0 - black),
            (1.0 - magenta) * (1.0 - black),
            (1.0 - yellow) * (1.0 - black),
        ]),
        _ => None,
    })
}

/// The explicit `/BS /W` or `/Border` width, or `None` when neither states
/// one. A `Some(0.0)` means the annotation asks for no border, distinct from
/// the specification's default width of 1.
pub(super) fn border_width(source: &MutableDocument, dict: &Dictionary) -> Result<Option<f64>> {
    if let Some(bs) = dict.get(b"BS") {
        if let Object::Dictionary(bs) = bs
            && bs.entries().len() > MAX_ENTRIES
        {
            return Err(too_many("a form widget /BS dictionary's entries"));
        }
        if let Some(Object::Dictionary(bs)) = source.resolve(Some(bs))? {
            if bs.entries().len() > MAX_ENTRIES {
                return Err(too_many("a form widget /BS dictionary's entries"));
            }
            if let Some(value) = bs.get(b"W")
                && let Some(width) = component_width(source, value)?
            {
                return Ok(Some(width));
            }
        }
    }
    if let Some(border) = dict.get(b"Border")
        && let Some(items) = style_array(source, border, "a form widget /Border array's entries")?
        && items.len() >= 3
        && let Some(width) = component_width(source, &items[2])?
    {
        return Ok(Some(width));
    }
    Ok(None)
}

fn component_width(source: &MutableDocument, value: &Object) -> Result<Option<f64>> {
    Ok(match source.resolve(Some(value))? {
        Some(Object::Real(value)) if value.is_finite() && value >= 0.0 => Some(value),
        Some(Object::Integer(value)) if value >= 0 => Some(value as f64),
        _ => None,
    })
}

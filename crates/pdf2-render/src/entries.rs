//! Bounded, on-demand resolution for indirect dictionary entries.

use std::borrow::Cow;

use pdf2::{Document, Object};

use crate::{Error, Result};

/// Most reference and containing-array levels one entry may cross.
pub(crate) const MAX_ENTRY_DEPTH: usize = 32;
/// Most items one parameter array may contain before any item is resolved.
pub(crate) const MAX_ARRAY_ENTRIES: usize = 4096;

/// Resolve one entry without cloning a direct value. Reference chains and
/// containing-array depth share the same ceiling, so cycles cannot recurse.
pub(crate) fn resolve<'a>(
    document: &Document,
    object: &'a Object,
    depth: usize,
) -> Result<Cow<'a, Object>> {
    if depth > MAX_ENTRY_DEPTH {
        return Err(Error::malformed(
            "an indirect dictionary entry nested too deeply",
        ));
    }
    let mut resolved = Cow::Borrowed(object);
    for _ in 0..MAX_ENTRY_DEPTH {
        let id = match resolved.as_ref() {
            Object::Reference(id) => *id,
            _ => return Ok(resolved),
        };
        resolved = Cow::Owned(document.get_object(id)?);
    }
    Err(Error::malformed(
        "an indirect dictionary entry nested too deeply",
    ))
}

/// Resolve an array object and cap its entries before touching any item.
/// Direct arrays stay borrowed; an indirect array's owned storage is moved out.
pub(crate) fn array<'a>(
    document: &Document,
    object: &'a Object,
    depth: usize,
    what: &'static str,
) -> Result<Option<Cow<'a, [Object]>>> {
    let resolved = resolve(document, object, depth)?;
    let items = match resolved {
        Cow::Borrowed(Object::Array(items)) => Cow::Borrowed(items.as_slice()),
        Cow::Owned(Object::Array(items)) => Cow::Owned(items),
        _ => return Ok(None),
    };
    if items.len() > MAX_ARRAY_ENTRIES {
        return Err(Error::TooMany {
            what,
            limit: MAX_ARRAY_ENTRIES,
        });
    }
    Ok(Some(items))
}

/// An optional integer scalar, resolved on demand.
pub(crate) fn integer(
    document: &Document,
    object: Option<&Object>,
    depth: usize,
) -> Result<Option<i64>> {
    let Some(object) = object else {
        return Ok(None);
    };
    Ok(resolve(document, object, depth)?.as_integer())
}

/// An optional real scalar, resolved on demand.
pub(crate) fn real(
    document: &Document,
    object: Option<&Object>,
    depth: usize,
) -> Result<Option<f64>> {
    let Some(object) = object else {
        return Ok(None);
    };
    Ok(resolve(document, object, depth)?.as_real())
}

/// An optional boolean scalar, resolved on demand.
pub(crate) fn boolean(
    document: &Document,
    object: Option<&Object>,
    depth: usize,
) -> Result<Option<bool>> {
    let Some(object) = object else {
        return Ok(None);
    };
    Ok(match resolve(document, object, depth)?.as_ref() {
        Object::Boolean(value) => Some(*value),
        _ => None,
    })
}

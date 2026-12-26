//! Resolution of the page selected by the catalog's `/OpenAction`.

use alloc::collections::BTreeMap;

use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

use super::unsupported;

pub(super) fn open_action_page(
    objects: &BTreeMap<u32, Object>,
    catalog: &Dictionary,
    pages: &[u32],
) -> Result<usize> {
    let Some(open) = catalog.get(b"OpenAction") else {
        return Ok(0);
    };
    let open = match open {
        Object::Reference(id) => objects
            .get(&id.number)
            .ok_or_else(|| Error::malformed("an OpenAction object is missing"))?,
        other => other,
    };
    let destination = match open {
        Object::Array(_) => open,
        Object::Dictionary(action)
            if action.get(b"S").and_then(Object::as_name) == Some(b"GoTo") =>
        {
            action
                .get(b"D")
                .ok_or_else(|| unsupported("an OpenAction without a destination"))?
        }
        _ => {
            return Err(unsupported(
                "an OpenAction target that is not a page destination",
            ));
        }
    };
    let destination = match destination {
        Object::Reference(id) => objects
            .get(&id.number)
            .ok_or_else(|| Error::malformed("an OpenAction destination is missing"))?,
        other => other,
    };
    let destination = match destination {
        Object::Dictionary(dict) => dict.get(b"D").unwrap_or(destination),
        other => other,
    };
    let Object::Array(items) = destination else {
        return Err(unsupported(
            "an OpenAction target that is not a page destination",
        ));
    };
    match items.first() {
        Some(Object::Reference(id)) => pages
            .iter()
            .position(|page| *page == id.number)
            .ok_or_else(|| unsupported("an OpenAction page outside the builder's page tree")),
        Some(Object::Integer(index)) => usize::try_from(*index)
            .ok()
            .filter(|index| *index < pages.len())
            .ok_or_else(|| unsupported("an OpenAction page outside the builder's page tree")),
        _ => Err(unsupported(
            "an OpenAction target that is not a page destination",
        )),
    }
}

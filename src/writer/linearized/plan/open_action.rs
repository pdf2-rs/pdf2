//! Bounded, cycle-safe resolution of local `/OpenAction` destinations.

use alloc::collections::{BTreeMap, BTreeSet};

use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

use super::unsupported;

const MAX_DEPTH: usize = 64;

pub(super) fn open_action_page(
    objects: &BTreeMap<u32, Object>,
    catalog: &Dictionary,
    pages: &[u32],
) -> Result<usize> {
    let Some(open) = catalog.get(b"OpenAction") else {
        return Ok(0);
    };
    let mut visited = BTreeSet::new();
    let mut depth = 0;
    let items = destination(objects, open, &mut visited, &mut depth)?;
    let Some(Object::Reference(id)) = items.first() else {
        return Err(unsupported(
            "a local OpenAction destination without an indirect page reference",
        ));
    };
    pages
        .iter()
        .position(|page| *page == id.number)
        .ok_or_else(|| unsupported("an OpenAction page outside the builder's page tree"))
}

fn destination<'a>(
    objects: &'a BTreeMap<u32, Object>,
    value: &'a Object,
    visited: &mut BTreeSet<u32>,
    depth: &mut usize,
) -> Result<&'a [Object]> {
    *depth += 1;
    if *depth > MAX_DEPTH {
        return Err(unsupported("an OpenAction chain exceeding 64 levels"));
    }
    match resolve_references(objects, value, visited, depth)? {
        Object::Array(items) => Ok(items),
        Object::Dictionary(dict) => {
            if let Some(action) = dict.get(b"S") {
                // A shared indirect /S name is not a cycle in the /D chain.
                let mut name_visited = BTreeSet::new();
                let action = resolve_references(objects, action, &mut name_visited, depth)?;
                if action.as_name() != Some(b"GoTo") {
                    return Err(unsupported(
                        "an OpenAction target that is not a page destination",
                    ));
                }
            }
            let next = dict
                .get(b"D")
                .ok_or_else(|| unsupported("an OpenAction without a destination"))?;
            destination(objects, next, visited, depth)
        }
        _ => Err(unsupported(
            "an OpenAction target that is not a page destination",
        )),
    }
}

fn resolve_references<'a>(
    objects: &'a BTreeMap<u32, Object>,
    mut value: &'a Object,
    visited: &mut BTreeSet<u32>,
    depth: &mut usize,
) -> Result<&'a Object> {
    loop {
        let Object::Reference(id) = value else {
            return Ok(value);
        };
        *depth += 1;
        if *depth > MAX_DEPTH {
            return Err(unsupported("an OpenAction chain exceeding 64 levels"));
        }
        if !visited.insert(id.number) {
            return Err(unsupported("a cyclic OpenAction reference chain"));
        }
        value = objects
            .get(&id.number)
            .ok_or_else(|| Error::malformed("an OpenAction reference has no object"))?;
    }
}

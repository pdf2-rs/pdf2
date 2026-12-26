//! Graph-shaped cases that cannot be represented by the emitted hint tables.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;

use crate::error::Result;
use crate::object::Object;

use super::{reach, references, unsupported};

pub(super) fn initial_group(objects: &BTreeMap<u32, Object>, initial: &[u32]) -> Result<()> {
    let Some(first) = initial.first() else {
        return Ok(());
    };
    let initial: BTreeSet<u32> = initial.iter().copied().collect();
    for (owner, object) in objects {
        if initial.contains(owner) {
            continue;
        }
        for target in references(object, false) {
            if target != *first && initial.contains(&target) {
                return Err(unsupported(
                    "linearized output with externally referenced initial nonshared components",
                ));
            }
        }
    }
    Ok(())
}

pub(super) fn contents(
    objects: &BTreeMap<u32, Object>,
    pages: &[u32],
    first: usize,
    first_page: &[u32],
    remaining: &[Vec<u32>],
) -> Result<()> {
    for (index, page) in pages.iter().enumerate() {
        let order = if index == first {
            first_page
        } else {
            &remaining[index]
        };
        for id in content_ids(objects, *page)? {
            if !order.contains(&id) {
                return Err(unsupported(
                    "linearized output with a shared /Contents stream",
                ));
            }
        }
    }
    Ok(())
}

fn content_ids(objects: &BTreeMap<u32, Object>, page: u32) -> Result<Vec<u32>> {
    let Some(Object::Dictionary(dict)) = objects.get(&page) else {
        return Ok(Vec::new());
    };
    let Some(contents) = dict.get(b"Contents") else {
        return Ok(Vec::new());
    };
    if contents.is_null() {
        return Ok(Vec::new());
    }
    match contents {
        Object::Reference(id) => match objects.get(&id.number) {
            Some(Object::Stream(_)) => Ok(vec![id.number]),
            Some(Object::Array(_)) => Err(unsupported(
                "linearized output with an indirect /Contents array",
            )),
            Some(Object::Null) => Ok(Vec::new()),
            _ => Err(unsupported(
                "linearized output with an invalid /Contents entry",
            )),
        },
        Object::Array(items) => items
            .iter()
            .map(|item| {
                let Object::Reference(id) = item else {
                    return Err(unsupported(
                        "linearized output with an invalid /Contents entry",
                    ));
                };
                match objects.get(&id.number) {
                    Some(Object::Stream(_)) => Ok(id.number),
                    Some(Object::Array(_)) => Err(unsupported(
                        "linearized output with an indirect /Contents array",
                    )),
                    _ => Err(unsupported(
                        "linearized output with an invalid /Contents entry",
                    )),
                }
            })
            .collect(),
        _ => Err(unsupported(
            "linearized output with an invalid /Contents entry",
        )),
    }
}

pub(super) fn annotations(
    objects: &BTreeMap<u32, Object>,
    pages: &[u32],
    page_set: &BTreeSet<u32>,
    tree_set: &BTreeSet<u32>,
    catalog: u32,
    first_shared: &BTreeSet<u32>,
    shared: &[u32],
) -> Result<()> {
    let shared: BTreeSet<u32> = first_shared.iter().chain(shared).copied().collect();
    for page in pages {
        let Some(Object::Dictionary(dict)) = objects.get(page) else {
            continue;
        };
        let Some(annots) = dict.get(b"Annots").filter(|value| !value.is_null()) else {
            continue;
        };
        for id in reach(
            objects,
            &references(annots, false),
            page_set,
            tree_set,
            catalog,
        )? {
            if shared.contains(&id) {
                return Err(unsupported(
                    "linearized output with shared annotation or appearance objects requires numerator positions",
                ));
            }
        }
    }
    Ok(())
}

pub(super) fn shared_components(
    objects: &BTreeMap<u32, Object>,
    first_shared: &BTreeSet<u32>,
    shared: &[u32],
) -> Result<()> {
    let shared: BTreeSet<u32> = first_shared.iter().chain(shared).copied().collect();
    for id in &shared {
        let Some(object) = objects.get(id) else {
            continue;
        };
        for target in references(object, false) {
            if target != *id && shared.contains(&target) {
                return Err(unsupported(
                    "linearized output with multi-level shared resources requires grouped hint entries",
                ));
            }
        }
    }
    Ok(())
}

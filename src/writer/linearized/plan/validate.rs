//! Graph-shaped cases that cannot be represented by the emitted hint tables.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use crate::error::Result;
use crate::object::Object;

use super::{content_use, references, unsupported};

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
        for id in content_use::content_ids(objects, *page)? {
            if !order.contains(&id) {
                return Err(unsupported(
                    "linearized output with a shared /Contents stream",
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

//! Bounds and validation rules shared by optional content layout reads and
//! writes (§8.11.4.3, Table 100).

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::vec::Vec;

use crate::error::{Error, Result};
use crate::object::ObjectId;
use crate::oc_config_layout::{OcOrderEntry, OptionalContentLayout};
use crate::optional_content::MAX_OC_ENTRIES;

/// Most entries any layout array may carry across `/Order`, `/RBGroups` and
/// `/Locked`.
pub(crate) const MAX_OC_LAYOUT_ENTRIES: usize = MAX_OC_ENTRIES;
/// Most nested arrays one `/Order` tree may contain.
pub(crate) const MAX_OC_ORDER_DEPTH: usize = 64;

pub(crate) fn take_layout_entry(budget: &mut usize) -> Result<()> {
    if *budget == 0 {
        return Err(Error::TooMany {
            what: "optional content configuration layout entries",
            limit: MAX_OC_LAYOUT_ENTRIES,
        });
    }
    *budget -= 1;
    Ok(())
}

/// Validate layout bounds, nesting and duplicate or overlapping group ids.
pub(crate) fn validate_layout(layout: &OptionalContentLayout) -> Result<()> {
    let mut budget = MAX_OC_LAYOUT_ENTRIES;
    let mut ordered = BTreeSet::new();
    validate_order(&layout.order, 1, &mut budget, &mut ordered)?;
    if layout.rbgroups.len() > MAX_OC_ENTRIES {
        return Err(Error::TooMany {
            what: "optional content configuration /RBGroups entries",
            limit: MAX_OC_ENTRIES,
        });
    }
    let mut radio = BTreeSet::new();
    for group in &layout.rbgroups {
        for id in group {
            take_layout_entry(&mut budget)?;
            if !radio.insert(id.number) {
                return Err(Error::form(format!(
                    "optional content group {} appears more than once in /RBGroups",
                    id.number
                )));
            }
        }
    }
    let mut locked = BTreeSet::new();
    for id in &layout.locked {
        take_layout_entry(&mut budget)?;
        if !locked.insert(id.number) {
            return Err(Error::form(format!(
                "optional content group {} is listed twice in /Locked",
                id.number
            )));
        }
    }
    Ok(())
}

fn validate_order(
    entries: &[OcOrderEntry],
    depth: usize,
    budget: &mut usize,
    seen: &mut BTreeSet<u32>,
) -> Result<()> {
    if depth > MAX_OC_ORDER_DEPTH {
        return Err(Error::malformed(
            "the optional content configuration /Order is nested too deeply",
        ));
    }
    for entry in entries {
        take_layout_entry(budget)?;
        match entry {
            OcOrderEntry::Group(id) => {
                if !seen.insert(id.number) {
                    return Err(Error::form(format!(
                        "optional content group {} appears more than once in /Order",
                        id.number
                    )));
                }
            }
            OcOrderEntry::Array(nested) => {
                validate_order(nested, depth + 1, budget, seen)?;
            }
        }
    }
    Ok(())
}

/// Check every layout group id names a declared `/OCGs` entry.
pub(crate) fn check_declared_layout(
    layout: &OptionalContentLayout,
    declared: &[ObjectId],
) -> Result<()> {
    fn check(declared: &[ObjectId], id: ObjectId, list: &str) -> Result<()> {
        if declared.iter().any(|group| group.number == id.number) {
            Ok(())
        } else {
            Err(Error::form(format!(
                "optional content group {} in /{list} is not declared",
                id.number
            )))
        }
    }
    fn walk(declared: &[ObjectId], entries: &[OcOrderEntry], list: &str) -> Result<()> {
        for entry in entries {
            match entry {
                OcOrderEntry::Group(id) => check(declared, *id, list)?,
                OcOrderEntry::Array(nested) => walk(declared, nested, list)?,
            }
        }
        Ok(())
    }
    walk(declared, &layout.order, "Order")?;
    for group in &layout.rbgroups {
        for id in group {
            check(declared, *id, "RBGroups")?;
        }
    }
    for id in &layout.locked {
        check(declared, *id, "Locked")?;
    }
    Ok(())
}

/// Canonicalize every layout id to the declared `/OCGs` generation.
pub(crate) fn canonicalize_layout(
    declared: &[ObjectId],
    layout: &OptionalContentLayout,
) -> Result<OptionalContentLayout> {
    fn find(declared: &[ObjectId], id: ObjectId, list: &str) -> Result<ObjectId> {
        declared
            .iter()
            .copied()
            .find(|group| group.number == id.number)
            .ok_or_else(|| {
                Error::form(format!(
                    "optional content group {} in /{list} is not declared",
                    id.number
                ))
            })
    }
    fn walk(
        declared: &[ObjectId],
        entries: &[OcOrderEntry],
        list: &str,
    ) -> Result<Vec<OcOrderEntry>> {
        let mut out = Vec::with_capacity(entries.len());
        for entry in entries {
            out.push(match entry {
                OcOrderEntry::Group(id) => OcOrderEntry::Group(find(declared, *id, list)?),
                OcOrderEntry::Array(nested) => OcOrderEntry::Array(walk(declared, nested, list)?),
            });
        }
        Ok(out)
    }
    let mut rbgroups = Vec::with_capacity(layout.rbgroups.len());
    for group in &layout.rbgroups {
        let mut ids = Vec::with_capacity(group.len());
        for id in group {
            ids.push(find(declared, *id, "RBGroups")?);
        }
        rbgroups.push(ids);
    }
    let mut locked = Vec::with_capacity(layout.locked.len());
    for id in &layout.locked {
        locked.push(find(declared, *id, "Locked")?);
    }
    Ok(OptionalContentLayout {
        order: walk(declared, &layout.order, "Order")?,
        rbgroups,
        locked,
        list_mode: layout.list_mode,
    })
}

//! Object-graph ownership and renumbering for linearized output.

mod features;
mod open_action;
mod validate;

pub(super) use validate::content_ids;

#[cfg(test)]
mod graph_tests;
#[cfg(test)]
mod shared_tests;
#[cfg(test)]
mod tests;

use alloc::collections::{BTreeMap, BTreeSet, VecDeque};
use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, Stream};
use crate::writer_support::write_stream_object;

use super::super::{DocumentBuilder, XMP_PACKET};
use open_action::open_action_page;

pub(super) struct Plan {
    pub objects: BTreeMap<u32, Object>,
    pub pages: Vec<u32>,
    pub first: usize,
    pub open: Vec<u32>,
    pub first_page: Vec<u32>,
    pub initial_objects: usize,
    pub remaining: Vec<Vec<u32>>,
    pub shared: Vec<u32>,
    pub other: Vec<u32>,
    pub uses: Vec<Vec<u32>>,
    pub numbers: BTreeMap<u32, u32>,
    pub reverse: BTreeMap<u32, u32>,
    pub serialized: BTreeMap<u32, Vec<u8>>,
    pub catalog: u32,
    pub info: Option<u32>,
    pub linearization: u32,
    pub hint: u32,
    pub size: u32,
}

pub(super) fn prepare(builder: &DocumentBuilder) -> Result<Plan> {
    if builder.encryption.is_some() {
        return Err(unsupported("linearized output for an encrypted builder"));
    }
    if builder.page_count() == 0 {
        return Err(unsupported(
            "linearized output for a document with zero pages",
        ));
    }
    if let Some(metadata) = &builder.metadata
        && metadata.len() > crate::metadata::MAX_XMP_BYTES
    {
        return Err(Error::TooMany {
            what: "XMP metadata bytes",
            limit: crate::metadata::MAX_XMP_BYTES,
        });
    }
    let mut objects = builder.objects.clone();
    let metadata_number = builder.next_number;
    let mut metadata_dict = Dictionary::new();
    metadata_dict.insert("Type", Object::name("Metadata"));
    metadata_dict.insert("Subtype", Object::name("XML"));
    objects.insert(
        metadata_number,
        Object::Stream(Stream::new(
            metadata_dict,
            builder
                .metadata
                .clone()
                .unwrap_or_else(|| XMP_PACKET.as_bytes().to_vec()),
        )),
    );
    let catalog = match objects.get(&builder.catalog) {
        Some(Object::Dictionary(dict)) => dict.clone(),
        _ => return Err(Error::malformed("the catalog object was removed")),
    };
    match objects.get_mut(&builder.catalog) {
        Some(Object::Dictionary(dict)) => {
            dict.insert(
                "Metadata",
                Object::reference(ObjectId::new(metadata_number, 0)),
            );
        }
        _ => return Err(Error::malformed("the catalog object was removed")),
    }
    let pages = page_ids(&objects, builder.pages)?;
    features::refuse(&objects, &catalog, &pages, builder.info)?;
    let first = open_action_page(&objects, &catalog, &pages)?;
    let page_set: BTreeSet<u32> = pages.iter().copied().collect();
    let tree_set = BTreeSet::from([builder.pages]);

    let mut open = vec![builder.catalog];
    let mut open_set = BTreeSet::from([builder.catalog]);
    for key in [b"ViewerPreferences".as_slice(), b"PageMode", b"OpenAction"] {
        if let Some(value) = catalog.get(key) {
            for id in references(value, false) {
                if page_set.contains(&id) || tree_set.contains(&id) || id == builder.catalog {
                    continue;
                }
                for object in reach(&objects, &[id], &page_set, &tree_set, builder.catalog)? {
                    if open_set.insert(object) {
                        open.push(object);
                    }
                }
            }
        }
    }
    let mut uses = Vec::with_capacity(pages.len());
    for &page in &pages {
        uses.push(reach(
            &objects,
            &[page],
            &page_set,
            &tree_set,
            builder.catalog,
        )?);
    }
    if pages.len() > 1 {
        let mut page_objects = BTreeSet::new();
        for use_ in &uses {
            for id in use_ {
                if !page_objects.insert(*id) {
                    return Err(unsupported(
                        "linearized output with cross-page shared objects requires fractional shared numerators",
                    ));
                }
            }
        }
    }
    let first_set: BTreeSet<u32> = uses[first].iter().copied().collect();
    let mut claimed = open_set.clone();
    claimed.extend(first_set.iter().copied());
    let first_candidates: Vec<u32> = uses[first]
        .iter()
        .copied()
        .filter(|id| !open_set.contains(id))
        .collect();
    let first_shared: BTreeSet<u32> = first_candidates
        .iter()
        .copied()
        .filter(|id| {
            uses.iter()
                .enumerate()
                .any(|(index, use_)| index != first && use_.contains(id))
        })
        .collect();
    let mut first_page: Vec<u32> = first_candidates
        .iter()
        .copied()
        .filter(|id| !first_shared.contains(id))
        .collect();
    let initial_objects = first_page.len();
    first_page.extend(
        first_candidates
            .iter()
            .filter(|id| first_shared.contains(id)),
    );

    let mut counts = BTreeMap::new();
    for (index, use_) in uses.iter().enumerate() {
        if index != first {
            for id in use_.iter().filter(|id| !claimed.contains(*id)) {
                *counts.entry(*id).or_insert(0usize) += 1;
            }
        }
    }
    let mut remaining = vec![Vec::new(); pages.len()];
    let mut shared = Vec::new();
    let mut shared_set = BTreeSet::new();
    for (index, use_) in uses.iter().enumerate() {
        if index == first {
            continue;
        }
        for &id in use_ {
            if claimed.contains(&id) {
                continue;
            }
            if counts.get(&id) == Some(&1) {
                remaining[index].push(id);
            } else if shared_set.insert(id) {
                shared.push(id);
            }
        }
    }
    validate::initial_group(&objects, &first_page[..initial_objects])?;
    validate::contents(&objects, &pages, first, &first_page, &remaining)?;
    let placed: BTreeSet<u32> = open
        .iter()
        .chain(&first_page)
        .chain(remaining.iter().flatten())
        .chain(&shared)
        .copied()
        .collect();
    let other: Vec<u32> = objects
        .keys()
        .filter(|id| !placed.contains(*id))
        .copied()
        .collect();
    finish_plan(
        objects,
        pages,
        first,
        open,
        first_page,
        initial_objects,
        remaining,
        shared,
        other,
        uses,
        builder.catalog,
        builder.info,
    )
}

fn unsupported(what: &'static str) -> Error {
    Error::Unsupported { what }
}

#[allow(clippy::too_many_arguments)]
fn finish_plan(
    objects: BTreeMap<u32, Object>,
    pages: Vec<u32>,
    first: usize,
    open: Vec<u32>,
    first_page: Vec<u32>,
    initial_objects: usize,
    remaining: Vec<Vec<u32>>,
    shared: Vec<u32>,
    other: Vec<u32>,
    uses: Vec<Vec<u32>>,
    catalog: u32,
    info: Option<u32>,
) -> Result<Plan> {
    let mut numbers = BTreeMap::new();
    let mut next = 1u32;
    for order in &remaining {
        assign(order, &objects, &mut numbers, &mut next)?;
    }
    assign(&shared, &objects, &mut numbers, &mut next)?;
    assign(&other, &objects, &mut numbers, &mut next)?;
    let linearization = next;
    advance(&mut next)?;
    assign(&open, &objects, &mut numbers, &mut next)?;
    assign(&first_page, &objects, &mut numbers, &mut next)?;
    let hint = next;
    advance(&mut next)?;
    if numbers.len() != objects.len() {
        return Err(Error::malformed("an object was omitted from linearization"));
    }
    let info = info
        .map(|id| {
            numbers
                .get(&id)
                .copied()
                .ok_or_else(|| Error::malformed("the info object is missing"))
        })
        .transpose()?;
    let reverse = numbers.iter().map(|(old, new)| (*new, *old)).collect();
    let mut serialized = BTreeMap::new();
    for (old, object) in &objects {
        let object = renumber(object, &numbers)?;
        serialized.insert(*old, indirect(numbers[old], &object));
    }
    Ok(Plan {
        objects,
        pages,
        first,
        open,
        first_page,
        initial_objects,
        remaining,
        shared,
        other,
        uses,
        numbers,
        reverse,
        serialized,
        catalog,
        info,
        linearization,
        hint,
        size: next,
    })
}

fn assign(
    order: &[u32],
    objects: &BTreeMap<u32, Object>,
    numbers: &mut BTreeMap<u32, u32>,
    next: &mut u32,
) -> Result<()> {
    for id in order {
        if !objects.contains_key(id) {
            return Err(Error::malformed("an indirect reference has no object"));
        }
        numbers.insert(*id, *next);
        advance(next)?;
    }
    Ok(())
}

fn advance(next: &mut u32) -> Result<()> {
    *next = next.checked_add(1).ok_or(Error::TooMany {
        what: "object numbers",
        limit: u32::MAX as usize,
    })?;
    Ok(())
}

fn page_ids(objects: &BTreeMap<u32, Object>, root: u32) -> Result<Vec<u32>> {
    let Some(Object::Dictionary(tree)) = objects.get(&root) else {
        return Err(Error::malformed("the page tree root is not a dictionary"));
    };
    let Some(Object::Array(kids)) = tree.get(b"Kids") else {
        return Ok(Vec::new());
    };
    kids.iter()
        .map(|kid| {
            let id = kid.as_reference().ok_or_else(|| {
                unsupported("linearized output with a non-indirect page tree kid")
            })?;
            match objects.get(&id.number) {
                Some(Object::Dictionary(page))
                    if page.get(b"Type").and_then(Object::as_name) == Some(b"Page") =>
                {
                    Ok(id.number)
                }
                _ => Err(unsupported(
                    "linearized output with a nested or invalid page tree",
                )),
            }
        })
        .collect()
}

fn reach(
    objects: &BTreeMap<u32, Object>,
    starts: &[u32],
    pages: &BTreeSet<u32>,
    tree: &BTreeSet<u32>,
    catalog: u32,
) -> Result<Vec<u32>> {
    let mut seen = BTreeSet::new();
    let mut queue: VecDeque<u32> = starts.iter().copied().collect();
    let mut order = Vec::new();
    while let Some(id) = queue.pop_front() {
        if !seen.insert(id) {
            continue;
        }
        if id == catalog || tree.contains(&id) || pages.contains(&id) && starts.first() != Some(&id)
        {
            continue;
        }
        let object = objects
            .get(&id)
            .ok_or_else(|| Error::malformed("an indirect reference has no object"))?;
        let is_page = pages.contains(&id);
        order.push(id);
        queue.extend(references(object, is_page));
    }
    Ok(order)
}

fn references(object: &Object, page: bool) -> Vec<u32> {
    fn walk_dict(dict: &Dictionary, page: bool, out: &mut Vec<u32>) {
        for (key, value) in dict.iter() {
            if page && key == b"Parent" {
                continue;
            }
            walk(value, out);
        }
    }
    fn walk(object: &Object, out: &mut Vec<u32>) {
        match object {
            Object::Reference(id) => out.push(id.number),
            Object::Array(items) => {
                for item in items {
                    walk(item, out);
                }
            }
            Object::Dictionary(dict) => walk_dict(dict, false, out),
            Object::Stream(stream) => walk_dict(stream.dict(), false, out),
            _ => {}
        }
    }
    let mut out = Vec::new();
    if page && let Object::Dictionary(dict) = object {
        walk_dict(dict, true, &mut out);
        return out;
    }
    walk(object, &mut out);
    out
}

fn renumber(object: &Object, numbers: &BTreeMap<u32, u32>) -> Result<Object> {
    Ok(match object {
        Object::Reference(id) => {
            if id.generation != 0 {
                return Err(unsupported("linearized output with a nonzero generation"));
            }
            Object::reference(ObjectId::new(
                *numbers
                    .get(&id.number)
                    .ok_or_else(|| Error::malformed("an indirect reference has no object"))?,
                0,
            ))
        }
        Object::Array(items) => Object::Array(
            items
                .iter()
                .map(|item| renumber(item, numbers))
                .collect::<Result<Vec<_>>>()?,
        ),
        Object::Dictionary(dict) => Object::Dictionary(renumber_dict(dict, numbers)?),
        Object::Stream(stream) => Object::Stream(Stream::new(
            renumber_dict(stream.dict(), numbers)?,
            stream.data().to_vec(),
        )),
        other => other.clone(),
    })
}

fn renumber_dict(dict: &Dictionary, numbers: &BTreeMap<u32, u32>) -> Result<Dictionary> {
    let mut result = Dictionary::new();
    for (key, value) in dict.iter() {
        result.insert(key, renumber(value, numbers)?);
    }
    Ok(result)
}

pub(super) fn indirect(number: u32, object: &Object) -> Vec<u8> {
    let mut out = Vec::new();
    if let Object::Stream(stream) = object {
        write_stream_object(number, stream, &mut out);
    } else {
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        object.write_to(&mut out);
        out.extend_from_slice(b"\nendobj\n");
    }
    out
}

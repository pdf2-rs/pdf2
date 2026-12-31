//! Selector renditions (§13.2.3.3, Table 283).
//!
//! A selector rendition dictionary has `/S` set to `/SR` and a required `/R`
//! array of indirect references to rendition dictionaries. Each target is
//! either a media rendition (`/S /MR`) or another selector rendition,
//! recursively; an empty `/R` array is valid. The reader validates the whole
//! nested graph under bounded entry, depth, indirect-chain and cycle rules;
//! authoring writes one selector's `/R` while preserving unrelated keys.

use alloc::collections::BTreeSet;
use alloc::vec::Vec;

use crate::caps;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

/// Maximum `/R` entries in one selector rendition dictionary.
pub(crate) const MAX_SELECTOR_RENDITION_ENTRIES: usize = 4096;
/// Maximum `/R` entries visited across nested selector renditions.
const MAX_SELECTOR_RENDITION_TOTAL: usize = 65_536;
/// Maximum nesting depth of selector renditions.
const MAX_SELECTOR_RENDITION_DEPTH: usize = 64;
/// Maximum indirect reference chain followed while resolving a value.
const MAX_INDIRECT_CHAIN: usize = 16;
/// Maximum entries in one rendition dictionary, matching the action cap.
pub(crate) const MAX_RENDITION_ENTRIES: usize = 4096;

/// A selector rendition dictionary (§13.2.3.3, Table 283).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectorRendition {
    /// `/R`: canonical indirect object ids of the referenced rendition
    /// dictionaries, in array order. An empty array is valid. Each target is
    /// a media rendition (`/S /MR`) or another selector rendition (`/S /SR`),
    /// validated recursively.
    pub renditions: Vec<ObjectId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Media,
    Selector,
}

#[derive(Default)]
struct Walk {
    active: BTreeSet<ObjectId>,
    entries: usize,
}

fn rendition_dictionary(object: &Object) -> Option<&Dictionary> {
    match object {
        Object::Dictionary(dict) => Some(dict),
        Object::Stream(stream) => Some(stream.dict()),
        _ => None,
    }
}

fn resolve_value<S: ObjectSource>(
    source: &S,
    value: &Object,
) -> Result<(Option<ObjectId>, Object)> {
    let mut current = value.clone();
    let mut last = None;
    let mut seen: Vec<ObjectId> = Vec::new();
    loop {
        match current {
            Object::Reference(raw_id) => {
                let id = source.canonical_id(raw_id);
                if seen.contains(&id) {
                    return Err(Error::malformed(
                        "a selector rendition has a cyclic indirect reference",
                    ));
                }
                if seen.len() >= MAX_INDIRECT_CHAIN {
                    return Err(Error::malformed(
                        "a selector rendition's indirect reference chain is too deep",
                    ));
                }
                seen.push(id);
                last = Some(id);
                current = source.get_object(id)?;
            }
            other => return Ok((last, other)),
        }
    }
}

fn rendition_kind<S: ObjectSource>(source: &S, dict: &Dictionary) -> Result<Kind> {
    if dict.entries().len() > MAX_RENDITION_ENTRIES {
        return Err(Error::TooMany {
            what: "a rendition dictionary's entries",
            limit: MAX_RENDITION_ENTRIES,
        });
    }
    let kind = match dict.get(b"S") {
        Some(value) => match source.resolve_shallow(Some(value))? {
            Some(Object::Name(name)) => caps::bytes(&name)?,
            _ => {
                return Err(Error::malformed(
                    "a rendition dictionary's /S must be a name",
                ));
            }
        },
        None => return Err(Error::malformed("a rendition dictionary needs /S")),
    };
    match kind.as_str() {
        "MR" => Ok(Kind::Media),
        "SR" => Ok(Kind::Selector),
        _ => Err(Error::malformed(
            "a rendition dictionary's /S must be /MR or /SR",
        )),
    }
}

fn selector_entries<S: ObjectSource>(source: &S, dict: &Dictionary) -> Result<Vec<Object>> {
    let Some(value) = dict.get(b"R") else {
        return Err(Error::malformed("a selector rendition needs a /R array"));
    };
    let items = match resolve_value(source, value)?.1 {
        Object::Array(items) => items,
        _ => {
            return Err(Error::malformed(
                "a selector rendition's /R must be an array",
            ));
        }
    };
    if items.len() > MAX_SELECTOR_RENDITION_ENTRIES {
        return Err(Error::TooMany {
            what: "a selector rendition's /R entries",
            limit: MAX_SELECTOR_RENDITION_ENTRIES,
        });
    }
    Ok(items)
}

fn read_selector_entries<S: ObjectSource>(
    source: &S,
    dict: &Dictionary,
    walk: &mut Walk,
    depth: usize,
) -> Result<Vec<ObjectId>> {
    if depth > MAX_SELECTOR_RENDITION_DEPTH {
        return Err(Error::malformed(
            "a selector rendition is nested too deeply",
        ));
    }
    if rendition_kind(source, dict)? != Kind::Selector {
        return Err(Error::malformed("a selector rendition's /S must be /SR"));
    }
    let items = selector_entries(source, dict)?;
    let total = walk
        .entries
        .checked_add(items.len())
        .filter(|&total| total <= MAX_SELECTOR_RENDITION_TOTAL)
        .ok_or(Error::TooMany {
            what: "selector rendition entries",
            limit: MAX_SELECTOR_RENDITION_TOTAL,
        })?;
    walk.entries = total;
    let mut out = Vec::with_capacity(items.len());
    for item in &items {
        let (Some(id), target) = resolve_value(source, item)? else {
            return Err(Error::malformed(
                "a selector rendition's /R entry is not an indirect reference",
            ));
        };
        let Some(target_dict) = rendition_dictionary(&target) else {
            return Err(Error::malformed(
                "a selector rendition's /R target is not a rendition dictionary",
            ));
        };
        match rendition_kind(source, target_dict)? {
            Kind::Media => {}
            Kind::Selector => {
                if !walk.active.insert(id) {
                    return Err(Error::malformed("a selector rendition contains a cycle"));
                }
                read_selector_entries(source, target_dict, walk, depth + 1)?;
                walk.active.remove(&id);
            }
        }
        out.push(id);
    }
    Ok(out)
}

/// Read the `/R` array of the selector rendition dictionary `id`.
pub(crate) fn read_selector_rendition<S: ObjectSource>(
    source: &S,
    id: ObjectId,
) -> Result<SelectorRendition> {
    let id = source.canonical_id(id);
    let object = source.get_object(id)?;
    let Some(dict) = rendition_dictionary(&object) else {
        return Err(Error::malformed("a selector rendition is not a dictionary"));
    };
    let mut walk = Walk::default();
    walk.active.insert(id);
    let renditions = read_selector_entries(source, dict, &mut walk, 0)?;
    Ok(SelectorRendition { renditions })
}

/// Validate the target references an authored selector would write before the
/// overlay changes, treating `selector` itself as the traversal root so a
/// target that leads back to it is refused as a cycle.
pub(crate) fn validate_selector_targets<S: ObjectSource>(
    source: &S,
    selector: ObjectId,
    targets: &[ObjectId],
) -> Result<()> {
    if targets.len() > MAX_SELECTOR_RENDITION_ENTRIES {
        return Err(Error::TooMany {
            what: "a selector rendition's /R entries",
            limit: MAX_SELECTOR_RENDITION_ENTRIES,
        });
    }
    let selector = source.canonical_id(selector);
    let mut walk = Walk {
        entries: targets.len(),
        ..Walk::default()
    };
    walk.active.insert(selector);
    for &target in targets {
        let id = source.canonical_id(target);
        if id == selector {
            return Err(Error::malformed("a selector rendition contains a cycle"));
        }
        let object = source.get_object(id)?;
        let Some(dict) = rendition_dictionary(&object) else {
            return Err(Error::malformed(
                "a selector rendition's /R target is not a rendition dictionary",
            ));
        };
        match rendition_kind(source, dict)? {
            Kind::Media => {}
            Kind::Selector => {
                if !walk.active.insert(id) {
                    return Err(Error::malformed("a selector rendition contains a cycle"));
                }
                read_selector_entries(source, dict, &mut walk, 1)?;
                walk.active.remove(&id);
            }
        }
    }
    Ok(())
}

impl Document {
    /// Read the `/R` array of the selector rendition dictionary `rendition`
    /// (§13.2.3.3, Table 283).
    ///
    /// The object must be a dictionary (or stream dictionary) whose `/S` is
    /// `/SR` and whose `/R` is an array of indirect references to rendition
    /// dictionaries, returned as canonical ids in array order. An empty `/R`
    /// array is valid. Every target must be a media rendition (`/S /MR`) or
    /// another selector rendition (`/S /SR`), validated recursively; cycles,
    /// missing or wrong-typed `/S`, `/R` or targets, a nesting depth past 64,
    /// more than 4096 entries in one `/R` array, more than 65 536 entries
    /// across nested selectors, and a rendition dictionary past 4096 entries
    /// are refused.
    pub fn selector_rendition(&self, rendition: ObjectId) -> Result<SelectorRendition> {
        read_selector_rendition(self, rendition)
    }
}

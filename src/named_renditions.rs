//! Named renditions in the catalog's `/Names /Renditions` name tree (§7.7.4
//! Table 35, §13.7).
//!
//! The name dictionary's `/Renditions` entry maps name strings to rendition
//! objects (media or selector rendition dictionaries) for playback. The reader
//! walks `/Names` and `/Kids`, bounded in depth, nodes, entries, indirect
//! chains and key length; [`Document::named_renditions`] reads every entry and
//! [`Document::named_rendition`] looks one up by name.

use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

/// Maximum `/Names /Renditions` entries returned for one document.
pub(crate) const MAX_NAMED_RENDITIONS: usize = 4096;
/// Maximum nodes visited in a `/Renditions` name tree.
const MAX_NAME_TREE_NODES: usize = 65_536;
/// Maximum nesting depth of a `/Renditions` name tree.
const MAX_NAME_TREE_DEPTH: usize = 64;
/// Maximum indirect reference chain followed while resolving tree objects.
const MAX_INDIRECT_CHAIN: usize = 16;
/// Maximum entries in one rendition dictionary, matching the action cap.
const MAX_RENDITION_ENTRIES: usize = 4096;

/// One named rendition from the catalog's `/Names /Renditions` name tree
/// (§7.7.4 Table 35, §13.7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedRendition {
    /// The name tree key, decoded as a text string.
    pub name: String,
    /// The canonical indirect object id of the rendition object.
    pub id: ObjectId,
}

/// Follow indirect references to `value`, refusing cycles and deep chains.
pub(crate) fn resolve_value<S: ObjectSource>(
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
                        "a cyclic indirect reference in a name tree",
                    ));
                }
                if seen.len() >= MAX_INDIRECT_CHAIN {
                    return Err(Error::malformed(
                        "an indirect reference chain in a name tree is too deep",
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

fn rendition_dictionary(object: &Object) -> Option<&Dictionary> {
    match object {
        Object::Dictionary(dict) => Some(dict),
        Object::Stream(stream) => Some(stream.dict()),
        _ => None,
    }
}

/// Check that `object` is a rendition dictionary (Table 277): a dictionary or
/// stream dictionary whose `/S` names `/MR` (media rendition) or `/SR`
/// (selector rendition).
pub(crate) fn validate_rendition_value<S: ObjectSource>(source: &S, object: &Object) -> Result<()> {
    let Some(dict) = rendition_dictionary(object) else {
        return Err(Error::malformed(
            "a named rendition is not a rendition dictionary",
        ));
    };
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
    if kind != "MR" && kind != "SR" {
        return Err(Error::malformed(
            "a rendition dictionary's /S must be /MR or /SR",
        ));
    }
    Ok(())
}

/// Check that `id` names a rendition dictionary or stream.
pub(crate) fn validate_rendition_object<S: ObjectSource>(source: &S, id: ObjectId) -> Result<()> {
    let object = source.get_object(id)?;
    validate_rendition_value(source, &object)
}

#[derive(Default)]
struct Walk {
    nodes: usize,
    visited: BTreeSet<ObjectId>,
    last_key: Option<Vec<u8>>,
}

fn collect_node<S: ObjectSource>(
    source: &S,
    value: &Object,
    out: &mut Vec<NamedRendition>,
    state: &mut Walk,
    depth: usize,
) -> Result<()> {
    if depth > MAX_NAME_TREE_DEPTH {
        return Err(Error::malformed(
            "a /Renditions name tree is nested too deeply",
        ));
    }
    let (id, object) = resolve_value(source, value)?;
    if let Some(id) = id
        && !state.visited.insert(id)
    {
        return Err(Error::malformed("a /Renditions name tree contains a cycle"));
    }
    let dict = match object {
        Object::Null => return Ok(()),
        Object::Dictionary(dict) => dict,
        _ => {
            return Err(Error::malformed(
                "a /Renditions name tree node is not a dictionary",
            ));
        }
    };
    state.nodes += 1;
    if state.nodes > MAX_NAME_TREE_NODES {
        return Err(Error::TooMany {
            what: "name tree nodes",
            limit: MAX_NAME_TREE_NODES,
        });
    }
    if dict.len() > MAX_NAME_TREE_NODES {
        return Err(Error::TooMany {
            what: "name tree entries",
            limit: MAX_NAME_TREE_NODES,
        });
    }
    if let Some(names) = dict.get(b"Names") {
        let names = match resolve_value(source, names)?.1 {
            Object::Null => None,
            Object::Array(items) => Some(items),
            _ => {
                return Err(Error::malformed(
                    "a /Renditions name tree /Names must be an array",
                ));
            }
        };
        if let Some(items) = names {
            if items.len() > MAX_NAMED_RENDITIONS * 2 {
                return Err(Error::TooMany {
                    what: "named renditions",
                    limit: MAX_NAMED_RENDITIONS,
                });
            }
            if items.len() % 2 != 0 {
                return Err(Error::malformed(
                    "a /Renditions name tree /Names array has an unmatched key",
                ));
            }
            let pairs = items.len() / 2;
            if pairs > MAX_NAME_TREE_NODES.saturating_sub(state.nodes) {
                return Err(Error::TooMany {
                    what: "name tree nodes",
                    limit: MAX_NAME_TREE_NODES,
                });
            }
            state.nodes += pairs;
            for pair in items.chunks(2) {
                let [raw_key, raw_value] = pair else {
                    continue;
                };
                let key = match resolve_value(source, raw_key)?.1 {
                    Object::String(string) => caps::text(&string)?,
                    _ => {
                        return Err(Error::malformed(
                            "a /Renditions name tree key is not a string",
                        ));
                    }
                };
                if let Some(previous) = state.last_key.as_deref()
                    && key.as_bytes() <= previous
                {
                    return Err(Error::malformed(
                        "a /Renditions name tree is not sorted or has duplicate names",
                    ));
                }
                state.last_key = Some(key.as_bytes().to_vec());
                let (value_id, resolved) = resolve_value(source, raw_value)?;
                validate_rendition_value(source, &resolved)?;
                let Some(id) = value_id else {
                    return Err(Error::malformed(
                        "a /Renditions name-tree entry is not an indirect reference",
                    ));
                };
                if out.len() >= MAX_NAMED_RENDITIONS {
                    return Err(Error::TooMany {
                        what: "named renditions",
                        limit: MAX_NAMED_RENDITIONS,
                    });
                }
                out.push(NamedRendition { name: key, id });
            }
        }
    }
    if let Some(kids) = dict.get(b"Kids") {
        let kids = match resolve_value(source, kids)?.1 {
            Object::Null => Vec::new(),
            Object::Array(items) => items,
            _ => {
                return Err(Error::malformed(
                    "a /Renditions name tree /Kids must be an array",
                ));
            }
        };
        if kids.len() > MAX_NAME_TREE_NODES.saturating_sub(state.nodes) {
            return Err(Error::TooMany {
                what: "name tree nodes",
                limit: MAX_NAME_TREE_NODES,
            });
        }
        for kid in &kids {
            collect_node(source, kid, out, state, depth + 1)?;
        }
    }
    Ok(())
}

/// Read the entries of an already-resolved `/Names` dictionary's `/Renditions`
/// tree.
///
/// Used by both the reader and the editing overlay's writers so both apply
/// the same validation and caps.
pub(crate) fn collect_named_renditions_in<S: ObjectSource>(
    source: &S,
    names: &Dictionary,
) -> Result<Vec<NamedRendition>> {
    let Some(renditions) = names.get(b"Renditions") else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    let mut state = Walk::default();
    collect_node(source, renditions, &mut out, &mut state, 0)?;
    Ok(out)
}

impl Document {
    /// Every named rendition in the catalog's `/Names /Renditions` name tree
    /// (§7.7.4 Table 35, §13.7), sorted by name.
    ///
    /// Entries may be split across `/Kids` and may hold indirect `/Names`
    /// arrays, keys and rendition references. An absent `/Names`, `/Names
    /// /Renditions` entry or `null` tree yields an empty list. A malformed
    /// tree, a node cycle, unsorted or duplicate keys, a key past the text
    /// cap, a value that does not resolve to an indirect rendition dictionary
    /// or stream whose `/S` is `/MR` or `/SR`, or more than 4096 entries are
    /// refused.
    pub fn named_renditions(&self) -> Result<Vec<NamedRendition>> {
        let catalog = self.catalog_dict()?;
        let Some(names) = catalog.get(b"Names") else {
            return Ok(Vec::new());
        };
        let names = match resolve_value(self, names)?.1 {
            Object::Null => return Ok(Vec::new()),
            Object::Dictionary(dict) => dict,
            _ => return Err(Error::malformed("the catalog /Names is not a dictionary")),
        };
        collect_named_renditions_in(self, &names)
    }

    /// Look up one named rendition by its exact decoded name.
    pub fn named_rendition(&self, name: &str) -> Result<Option<NamedRendition>> {
        Ok(self
            .named_renditions()?
            .into_iter()
            .find(|entry| entry.name == name))
    }
}

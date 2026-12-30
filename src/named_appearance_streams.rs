//! Named appearance streams in the catalog's `/Names /AP` name tree (§7.7.4
//! Table 32, §12.5.5).
//!
//! The name dictionary's `/AP` entry maps name strings to annotation appearance
//! streams (form XObjects) for reuse within a document. [`Document::named_appearance_streams`]
//! reads every entry through `/Names` and `/Kids`, bounded in depth, nodes,
//! entries and key length; [`Document::named_appearance_stream`] looks one up
//! by name and [`Document::named_appearance_stream_data`] decodes its stream.

use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

/// Maximum `/Names /AP` entries returned for one document.
pub(crate) const MAX_NAMED_APPEARANCE_STREAMS: usize = 4096;
/// Maximum nodes visited in an `/AP` name tree.
const MAX_NAME_TREE_NODES: usize = 65_536;
/// Maximum nesting depth of an `/AP` name tree.
const MAX_NAME_TREE_DEPTH: usize = 64;
/// Maximum indirect reference chain followed while resolving tree objects.
const MAX_INDIRECT_CHAIN: usize = 16;

/// One named appearance stream from the catalog's `/Names /AP` name tree
/// (§7.7.4 Table 32, §12.5.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedAppearanceStream {
    /// The name tree key, decoded as a text string.
    pub name: String,
    /// The indirect object id of the appearance stream (a form XObject).
    pub id: ObjectId,
}

/// Follow indirect references to `value`, refusing cycles and deep chains.
///
/// Returns the last reference followed and the resolved object, so a caller can
/// keep the stream's object id while also checking the object's type.
pub(crate) fn resolve_value<S: ObjectSource>(
    source: &S,
    value: &Object,
) -> Result<(Option<ObjectId>, Object)> {
    let mut current = value.clone();
    let mut last = None;
    let mut seen: Vec<ObjectId> = Vec::new();
    loop {
        match current {
            Object::Reference(id) => {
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

#[derive(Default)]
struct Walk {
    nodes: usize,
    visited: BTreeSet<ObjectId>,
    last_key: Option<Vec<u8>>,
}

fn collect_node<S: ObjectSource>(
    source: &S,
    value: &Object,
    out: &mut Vec<NamedAppearanceStream>,
    state: &mut Walk,
    depth: usize,
) -> Result<()> {
    if depth > MAX_NAME_TREE_DEPTH {
        return Err(Error::malformed("an /AP name tree is nested too deeply"));
    }
    let (id, object) = resolve_value(source, value)?;
    if let Some(id) = id
        && !state.visited.insert(id)
    {
        return Err(Error::malformed("an /AP name tree contains a cycle"));
    }
    let dict = match object {
        Object::Null => return Ok(()),
        Object::Dictionary(dict) => dict,
        _ => {
            return Err(Error::malformed(
                "an /AP name tree node is not a dictionary",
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
                return Err(Error::malformed("an /AP name tree /Names must be an array"));
            }
        };
        if let Some(items) = names {
            if items.len() > MAX_NAMED_APPEARANCE_STREAMS * 2 {
                return Err(Error::TooMany {
                    what: "named appearance streams",
                    limit: MAX_NAMED_APPEARANCE_STREAMS,
                });
            }
            if items.len() % 2 != 0 {
                return Err(Error::malformed(
                    "an /AP name tree /Names array has an unmatched key",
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
                        return Err(Error::malformed("an /AP name tree key is not a string"));
                    }
                };
                if let Some(previous) = state.last_key.as_deref()
                    && key.as_bytes() <= previous
                {
                    return Err(Error::malformed(
                        "an /AP name tree is not sorted or has duplicate names",
                    ));
                }
                state.last_key = Some(key.as_bytes().to_vec());
                let (value_id, resolved) = resolve_value(source, raw_value)?;
                let Object::Stream(_) = resolved else {
                    return Err(Error::malformed(
                        "an /AP name-tree entry is not an appearance stream",
                    ));
                };
                let Some(id) = value_id else {
                    return Err(Error::malformed(
                        "an /AP name-tree entry is not an indirect reference",
                    ));
                };
                if out.len() >= MAX_NAMED_APPEARANCE_STREAMS {
                    return Err(Error::TooMany {
                        what: "named appearance streams",
                        limit: MAX_NAMED_APPEARANCE_STREAMS,
                    });
                }
                out.push(NamedAppearanceStream { name: key, id });
            }
        }
    }
    if let Some(kids) = dict.get(b"Kids") {
        let kids = match resolve_value(source, kids)?.1 {
            Object::Null => Vec::new(),
            Object::Array(items) => items,
            _ => {
                return Err(Error::malformed("an /AP name tree /Kids must be an array"));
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

/// Read the entries of an already-resolved `/Names` dictionary's `/AP` tree.
///
/// Used by both the reader and the editing overlay's writers so both apply the
/// same validation and caps.
pub(crate) fn collect_named_appearance_streams_in<S: ObjectSource>(
    source: &S,
    names: &Dictionary,
) -> Result<Vec<NamedAppearanceStream>> {
    let Some(ap) = names.get(b"AP") else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    let mut state = Walk::default();
    collect_node(source, ap, &mut out, &mut state, 0)?;
    Ok(out)
}

impl Document {
    /// Every named appearance stream in the catalog's `/Names /AP` name tree
    /// (§7.7.4 Table 32, §12.5.5), sorted by name.
    ///
    /// Entries may be split across `/Kids` and may hold indirect `/Names`
    /// arrays, keys and stream references. An absent `/Names`, `/Names /AP`
    /// entry or `null` tree yields an empty list. A malformed tree, a node
    /// cycle, unsorted or duplicate keys, a key past the text cap, a value that
    /// does not resolve to an indirect stream, or more than 4096 entries are
    /// refused.
    pub fn named_appearance_streams(&self) -> Result<Vec<NamedAppearanceStream>> {
        let catalog = self.catalog_dict()?;
        let Some(names) = catalog.get(b"Names") else {
            return Ok(Vec::new());
        };
        let names = match resolve_value(self, names)?.1 {
            Object::Null => return Ok(Vec::new()),
            Object::Dictionary(dict) => dict,
            _ => return Err(Error::malformed("the catalog /Names is not a dictionary")),
        };
        collect_named_appearance_streams_in(self, &names)
    }

    /// Look up one named appearance stream by its exact decoded name.
    pub fn named_appearance_stream(&self, name: &str) -> Result<Option<NamedAppearanceStream>> {
        Ok(self
            .named_appearance_streams()?
            .into_iter()
            .find(|entry| entry.name == name))
    }

    /// Decode a named appearance stream's payload through the document's
    /// decryption and filter pipeline.
    ///
    /// The stream id must still resolve to a stream object; a missing or
    /// non-stream target is refused.
    pub fn named_appearance_stream_data(&self, stream: &NamedAppearanceStream) -> Result<Vec<u8>> {
        let Object::Stream(_) = self.get_object(stream.id)? else {
            return Err(Error::malformed(
                "a named appearance stream is not a stream object",
            ));
        };
        self.stream_data(stream.id)
    }
}

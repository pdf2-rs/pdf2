//! Named alternate presentations from the catalog's `/Names`
//! `/AlternatePresentations` name tree (§7.7.4 Table 35, §13.5).
//!
//! The name tree maps each name to an indirect slideshow dictionary
//! (`/Type /SlideShow`, `/Subtype /Embedded`) whose `/Resources` name tree
//! contains its `/StartResource` key. The reader walks the tree bounded in
//! depth and nodes, rejects cycles, duplicate names and malformed nodes, and
//! validates every target and its resource tree.

use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

/// Most named alternate presentations one document may declare, matching the
/// name-tree caps.
pub(crate) const MAX_NAMED_ALTERNATE_PRESENTATIONS: usize = 4096;
pub(crate) const MAX_TARGET_ENTRIES: usize = 4096;
pub(crate) const MAX_RESOURCE_ENTRIES: usize = 65_536;
const MAX_NAME_TREE_DEPTH: usize = 64;
const MAX_NAME_TREE_NODES: usize = 65_536;

/// One named alternate presentation from the catalog's `/Names`
/// `/AlternatePresentations` name tree (§7.7.4 Table 35, §13.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedAlternatePresentation {
    /// The presentation's name from the name tree key.
    pub name: String,
    /// The indirect object id of the alternate-presentation (slideshow)
    /// dictionary.
    pub presentation_ref: ObjectId,
}

/// One named alternate presentation written by
/// [`crate::MutableDocument::set_named_alternate_presentation`] (§13.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedAlternatePresentationEntry {
    /// The presentation's name; must be non-empty and within the text cap.
    pub name: String,
    /// An indirect object id of an existing slideshow dictionary
    /// (`/Type /SlideShow`, `/Subtype /Embedded`).
    pub presentation: ObjectId,
}

#[derive(Default)]
struct TreeState {
    nodes: usize,
    visited: BTreeSet<ObjectId>,
    seen: BTreeSet<String>,
}

fn array_items<'a, S: ObjectSource>(
    source: &S,
    value: &'a Object,
    owned: &'a mut Vec<Object>,
) -> Result<&'a [Object]> {
    match value {
        Object::Array(items) => Ok(items.as_slice()),
        Object::Reference(raw_id) => {
            *owned = match source.get_object(source.canonical_id(*raw_id))? {
                Object::Array(items) => items,
                Object::Null => Vec::new(),
                _ => return Err(Error::malformed("a name tree array entry is not an array")),
            };
            Ok(owned.as_slice())
        }
        Object::Null => Ok(&[]),
        _ => Err(Error::malformed("a name tree entry is not an array")),
    }
}

fn collect_tree<S: ObjectSource>(
    source: &S,
    value: &Object,
    entries: &mut Vec<(String, Object)>,
    state: &mut TreeState,
    depth: usize,
    limit: usize,
    what: &'static str,
) -> Result<()> {
    if depth > MAX_NAME_TREE_DEPTH {
        return Err(Error::malformed("a name tree is nested too deeply"));
    }
    state.nodes += 1;
    if state.nodes > MAX_NAME_TREE_NODES {
        return Err(Error::TooMany {
            what: "name tree nodes",
            limit: MAX_NAME_TREE_NODES,
        });
    }
    let dict = match value {
        Object::Dictionary(dict) => dict.clone(),
        Object::Reference(raw_id) => {
            let id = source.canonical_id(*raw_id);
            if !state.visited.insert(id) {
                return Err(Error::malformed("a name tree has a cycle or repeated node"));
            }
            match source.get_object(id)? {
                Object::Dictionary(dict) => dict,
                Object::Null => return Ok(()),
                _ => return Err(Error::malformed("a name tree node is not a dictionary")),
            }
        }
        Object::Null => return Ok(()),
        _ => return Err(Error::malformed("a name tree root is not a dictionary")),
    };
    if dict.len() > MAX_NAME_TREE_NODES {
        return Err(Error::TooMany {
            what: "name tree entries",
            limit: MAX_NAME_TREE_NODES,
        });
    }
    if let Some(names) = dict.get(b"Names") {
        let mut owned = Vec::new();
        let items = array_items(source, names, &mut owned)?;
        if items.len() % 2 != 0 {
            return Err(Error::malformed("a name tree entry has no value"));
        }
        let pairs = items.len() / 2;
        if pairs > limit.saturating_sub(entries.len()) {
            return Err(Error::TooMany { what, limit });
        }
        for pair in items.chunks(2) {
            let key = match &pair[0] {
                Object::String(string) => caps::text(string)?,
                Object::Reference(raw_id) => {
                    match source.get_object(source.canonical_id(*raw_id))? {
                        Object::String(string) => caps::text(&string)?,
                        _ => return Err(Error::malformed("a name tree key is not a string")),
                    }
                }
                _ => return Err(Error::malformed("a name tree key is not a string")),
            };
            if !state.seen.insert(key.clone()) {
                return Err(Error::malformed("a name tree has duplicate names"));
            }
            entries.push((key, pair[1].clone()));
        }
    }
    if let Some(kids) = dict.get(b"Kids") {
        let mut owned = Vec::new();
        let kids = array_items(source, kids, &mut owned)?;
        if kids.len() > MAX_NAME_TREE_NODES.saturating_sub(state.nodes) {
            return Err(Error::TooMany {
                what: "name tree nodes",
                limit: MAX_NAME_TREE_NODES,
            });
        }
        for kid in kids {
            collect_tree(source, kid, entries, state, depth + 1, limit, what)?;
        }
    }
    Ok(())
}

fn required_name<S: ObjectSource>(source: &S, dict: &Dictionary, key: &[u8]) -> Result<Vec<u8>> {
    match source.resolve_shallow(dict.get(key))? {
        Some(Object::Name(name)) => Ok(name),
        _ => Err(Error::malformed("a slideshow entry is not a name")),
    }
}

/// The validated contents of a slideshow dictionary (§13.5 Table 308).
pub(crate) struct SlideshowSnapshot {
    /// The `/Resources` name tree key/value pairs in tree order.
    pub(crate) resources: Vec<(String, Object)>,
    /// The `/StartResource` byte string decoded as text.
    pub(crate) start_resource: String,
}

/// Validate that `raw_id` resolves to a slideshow dictionary whose
/// `/Resources` name tree contains its `/StartResource` key and return its
/// resource entries and start resource.
pub(crate) fn read_slideshow<S: ObjectSource>(
    source: &S,
    raw_id: ObjectId,
) -> Result<SlideshowSnapshot> {
    let id = source.canonical_id(raw_id);
    let dict = match source.get_object(id)? {
        Object::Dictionary(dict) => dict,
        _ => {
            return Err(Error::malformed(
                "an alternate presentation is not a dictionary",
            ));
        }
    };
    if dict.len() > MAX_TARGET_ENTRIES {
        return Err(Error::TooMany {
            what: "an alternate presentation dictionary's entries",
            limit: MAX_TARGET_ENTRIES,
        });
    }
    if required_name(source, &dict, b"Type")? != b"SlideShow" {
        return Err(Error::malformed(
            "an alternate presentation /Type is not SlideShow",
        ));
    }
    if required_name(source, &dict, b"Subtype")? != b"Embedded" {
        return Err(Error::malformed(
            "an alternate presentation /Subtype is not Embedded",
        ));
    }
    let resources = match source.resolve_shallow(dict.get(b"Resources"))? {
        Some(Object::Dictionary(dict)) => Object::Dictionary(dict),
        _ => {
            return Err(Error::malformed(
                "an alternate presentation /Resources is not a name tree",
            ));
        }
    };
    let mut resource_entries = Vec::new();
    let mut state = TreeState::default();
    collect_tree(
        source,
        &resources,
        &mut resource_entries,
        &mut state,
        0,
        MAX_RESOURCE_ENTRIES,
        "resource entries",
    )?;
    let start = match source.resolve_shallow(dict.get(b"StartResource"))? {
        Some(Object::String(string)) => string,
        _ => {
            return Err(Error::malformed(
                "an alternate presentation /StartResource is not a string",
            ));
        }
    };
    let start_text = crate::caps::text(&start)?;
    if !resource_entries
        .iter()
        .any(|(name, _)| name.as_bytes() == start.as_bytes() || *name == start_text)
    {
        return Err(Error::malformed(
            "an alternate presentation /StartResource is not in /Resources",
        ));
    }
    Ok(SlideshowSnapshot {
        resources: resource_entries,
        start_resource: start_text,
    })
}

/// Validate that `raw_id` resolves to a slideshow dictionary whose
/// `/Resources` name tree contains its `/StartResource` key.
pub(crate) fn validate_presentation<S: ObjectSource>(
    source: &S,
    raw_id: ObjectId,
) -> Result<ObjectId> {
    read_slideshow(source, raw_id)?;
    Ok(source.canonical_id(raw_id))
}

/// Find one named alternate presentation's slideshow dictionary id without
/// validating the target dictionary.
///
/// The `/Names` dictionary and `/AlternatePresentations` name tree are walked
/// with the same bounded traversal and malformed-node rules as
/// [`Document::named_alternate_presentations`].
pub(crate) fn alternate_presentation_ref<S: ObjectSource>(
    source: &S,
    name: &str,
) -> Result<Option<ObjectId>> {
    let catalog = match source.get_object(source.root_id()?)? {
        Object::Dictionary(dict) => dict,
        _ => return Err(Error::malformed("the catalog is not a dictionary")),
    };
    let Some(names) = catalog.get(b"Names") else {
        return Ok(None);
    };
    let names = match source.resolve_shallow(Some(names))? {
        None | Some(Object::Null) => return Ok(None),
        Some(Object::Dictionary(dict)) => dict,
        _ => return Err(Error::malformed("the catalog /Names is not a dictionary")),
    };
    let Some(tree) = names.get(b"AlternatePresentations") else {
        return Ok(None);
    };
    if matches!(tree, Object::Null) {
        return Ok(None);
    }
    let mut entries = Vec::new();
    let mut state = TreeState::default();
    collect_tree(
        source,
        tree,
        &mut entries,
        &mut state,
        0,
        MAX_NAMED_ALTERNATE_PRESENTATIONS,
        "named alternate presentations",
    )?;
    let Some((_, value)) = entries.into_iter().find(|(key, _)| key == name) else {
        return Ok(None);
    };
    match value {
        Object::Reference(raw_id) => Ok(Some(source.canonical_id(raw_id))),
        _ => Err(Error::malformed(
            "an /AlternatePresentations name-tree entry is not an indirect reference",
        )),
    }
}

pub(crate) fn alternate_presentation_entries<S: ObjectSource>(
    source: &S,
    names: &Dictionary,
) -> Result<Vec<(String, ObjectId)>> {
    let presentations = collect_alternate_presentations_in(source, names)?;
    Ok(presentations
        .into_iter()
        .map(|entry| (entry.name, entry.presentation_ref))
        .collect())
}

/// Read the entries of an already-resolved `/Names` dictionary's
/// `/AlternatePresentations` tree.
pub(crate) fn collect_alternate_presentations_in<S: ObjectSource>(
    source: &S,
    names: &Dictionary,
) -> Result<Vec<NamedAlternatePresentation>> {
    let Some(tree) = names.get(b"AlternatePresentations") else {
        return Ok(Vec::new());
    };
    if matches!(tree, Object::Null) {
        return Ok(Vec::new());
    }
    let mut entries = Vec::new();
    let mut state = TreeState::default();
    collect_tree(
        source,
        tree,
        &mut entries,
        &mut state,
        0,
        MAX_NAMED_ALTERNATE_PRESENTATIONS,
        "named alternate presentations",
    )?;
    let mut out = Vec::with_capacity(entries.len());
    for (name, value) in entries {
        let Object::Reference(raw_id) = value else {
            return Err(Error::malformed(
                "an /AlternatePresentations name-tree entry is not an indirect reference",
            ));
        };
        let presentation_ref = validate_presentation(source, raw_id)?;
        out.push(NamedAlternatePresentation {
            name,
            presentation_ref,
        });
    }
    out.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(out)
}

impl Document {
    /// The named alternate presentations in the catalog's `/Names`
    /// `/AlternatePresentations` name tree (§7.7.4 Table 35, §13.5), sorted by
    /// name.
    ///
    /// Empty when the catalog has no `/Names` dictionary or no
    /// `/AlternatePresentations` entry. A malformed `/Names` dictionary or
    /// name tree, cycles, repeated nodes, duplicate names, targets that do not
    /// resolve to a slideshow dictionary whose `/Resources` tree contains its
    /// `/StartResource` key, and more than 4096 entries are refused.
    pub fn named_alternate_presentations(&self) -> Result<Vec<NamedAlternatePresentation>> {
        let catalog = self.catalog_dict()?;
        let Some(names) = catalog.get(b"Names") else {
            return Ok(Vec::new());
        };
        let names = match self.resolve_shallow(Some(names))? {
            None | Some(Object::Null) => return Ok(Vec::new()),
            Some(Object::Dictionary(dict)) => dict,
            _ => return Err(Error::malformed("the catalog /Names is not a dictionary")),
        };
        collect_alternate_presentations_in(self, &names)
    }
}

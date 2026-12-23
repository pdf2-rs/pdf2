//! Single-entry named-destination authoring (§12.3.2).
//!
//! [`set_named_destination`](MutableDocument::set_named_destination) adds or
//! replaces one name while preserving every other entry and migrating a legacy
//! catalog `/Dests` dictionary into the `/Names /Dests` name tree;
//! [`remove_named_destination`](MutableDocument::remove_named_destination)
//! removes one name from wherever it lives.

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::named_destination_write::{MAX_NAMED_DESTINATIONS, text_string};
use crate::object::{Dictionary, Object, ObjectId};
use crate::outline_author::{destination_object, validate_view};

const MAX_TREE_DEPTH: usize = 64;
const MAX_TREE_NODES: usize = 65_536;

fn catalog_state(edit: &MutableDocument) -> Result<(ObjectId, Dictionary)> {
    let root_id = match edit.base().trailer().get(b"Root") {
        Some(Object::Reference(id)) => *id,
        _ => return Err(Error::malformed("/Root must be an indirect object")),
    };
    let catalog = edit
        .get_object(root_id)?
        .as_dict()
        .cloned()
        .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))?;
    Ok((root_id, catalog))
}

fn key_text(edit: &MutableDocument, key: &Object) -> Result<String> {
    match key {
        Object::String(text) => caps::text(text),
        other => match super::shallow(edit, Some(other))? {
            Some(Object::String(text)) => caps::text(&text),
            _ => Err(Error::malformed("a name tree key is not a string")),
        },
    }
}

fn collect_tree(
    edit: &MutableDocument,
    tree: &Object,
    entries: &mut Vec<(String, Object)>,
    nodes: &mut usize,
    depth: usize,
) -> Result<()> {
    if depth > MAX_TREE_DEPTH {
        return Err(Error::malformed("a name tree is nested too deeply"));
    }
    *nodes += 1;
    if *nodes > MAX_TREE_NODES {
        return Err(Error::TooMany {
            what: "name tree nodes",
            limit: MAX_TREE_NODES,
        });
    }
    let resolved = match tree {
        Object::Dictionary(dict) => dict.clone(),
        other => match super::shallow(edit, Some(other))? {
            Some(Object::Dictionary(dict)) => dict,
            Some(Object::Null) | None => return Ok(()),
            _ => return Err(Error::malformed("/Dests is not a name tree")),
        },
    };
    if let Some(names) = resolved.get(b"Names") {
        let items = match names {
            Object::Array(items) => items.clone(),
            other => match super::shallow(edit, Some(other))? {
                Some(Object::Array(items)) => items,
                Some(Object::Null) | None => Vec::new(),
                _ => return Err(Error::malformed("a name tree /Names is not an array")),
            },
        };
        if items.len() % 2 != 0 {
            return Err(Error::malformed("a name tree entry has no value"));
        }
        for pair in items.chunks(2) {
            let key = key_text(edit, &pair[0])?;
            if entries.len() >= MAX_NAMED_DESTINATIONS {
                return Err(Error::TooMany {
                    what: "named destinations",
                    limit: MAX_NAMED_DESTINATIONS,
                });
            }
            entries.push((key, pair[1].clone()));
        }
    }
    if let Some(kids) = resolved.get(b"Kids") {
        let kids = match kids {
            Object::Array(items) => items.clone(),
            other => match super::shallow(edit, Some(other))? {
                Some(Object::Array(items)) => items,
                Some(Object::Null) | None => Vec::new(),
                _ => return Err(Error::malformed("a name tree /Kids is not an array")),
            },
        };
        for kid in &kids {
            collect_tree(edit, kid, entries, nodes, depth + 1)?;
        }
    }
    Ok(())
}

fn written_tree(entries: &[(String, Object)]) -> Result<Dictionary> {
    let mut sorted = entries.to_vec();
    sorted.sort_by(|left, right| left.0.as_bytes().cmp(right.0.as_bytes()));
    let mut pairs = Vec::with_capacity(sorted.len() * 2);
    for (name, value) in &sorted {
        pairs.push(text_string(name)?);
        pairs.push(value.clone());
    }
    let mut tree = Dictionary::new();
    tree.insert("Names", Object::Array(pairs));
    if let (Some(first), Some(last)) = (sorted.first(), sorted.last()) {
        tree.insert(
            "Limits",
            Object::Array(alloc::vec![text_string(&first.0)?, text_string(&last.0)?]),
        );
    }
    Ok(tree)
}

fn names_dictionary(edit: &MutableDocument, catalog: &Dictionary) -> Result<Dictionary> {
    match catalog.get(b"Names") {
        None | Some(Object::Null) => Ok(Dictionary::new()),
        Some(value) => match super::shallow(edit, Some(value))? {
            Some(Object::Dictionary(dict)) => Ok(dict),
            Some(Object::Null) | None => Ok(Dictionary::new()),
            _ => Err(Error::malformed("the catalog /Names is not a dictionary")),
        },
    }
}

fn tree_entries(edit: &MutableDocument, names: &Dictionary) -> Result<Vec<(String, Object)>> {
    let mut entries = Vec::new();
    if let Some(tree) = names.get(b"Dests") {
        let mut nodes = 0;
        collect_tree(edit, tree, &mut entries, &mut nodes, 0)?;
    }
    Ok(entries)
}

impl MutableDocument {
    /// Add or replace one named destination, preserving every other entry
    /// (§12.3.2).
    ///
    /// A legacy catalog `/Dests` dictionary is migrated into a sorted
    /// `/Names /Dests` name tree so old and new entries cannot mix. The name
    /// must be non-empty and within the text cap, the page must be an indirect
    /// page in range, and the view's numbers finite; more than 4096 entries
    /// are refused before the catalog changes.
    pub fn set_named_destination(&mut self, entry: &crate::NamedDestinationEntry) -> Result<()> {
        if entry.name.is_empty() {
            return Err(Error::malformed("a named destination must not be empty"));
        }
        caps::check_text(&entry.name)?;
        let pages = self.pages()?;
        let page_id = pages
            .get(entry.destination.page)
            .ok_or_else(|| Error::malformed("a named destination is past the last page"))?
            .id
            .ok_or_else(|| Error::malformed("a direct page has no object to reference"))?;
        validate_view(&entry.destination.view)?;
        let value = destination_object(page_id, &entry.destination.view)?;
        let (root_id, mut catalog) = catalog_state(self)?;
        let mut entries = Vec::new();
        if let Some(dests) = catalog.get(b"Dests") {
            match super::shallow(self, Some(dests))? {
                Some(Object::Dictionary(dict)) => {
                    if dict.entries().len() > MAX_NAMED_DESTINATIONS {
                        return Err(Error::TooMany {
                            what: "/Dests entries",
                            limit: MAX_NAMED_DESTINATIONS,
                        });
                    }
                    for (key, value) in dict.entries() {
                        entries.push((caps::bytes(key)?, value.clone()));
                    }
                }
                Some(Object::Null) | None => {}
                _ => return Err(Error::malformed("the catalog /Dests is not a dictionary")),
            }
        }
        let names = names_dictionary(self, &catalog)?;
        entries.extend(tree_entries(self, &names)?);
        entries.retain(|(name, _)| name != &entry.name);
        if entries.len() >= MAX_NAMED_DESTINATIONS {
            return Err(Error::TooMany {
                what: "named destinations",
                limit: MAX_NAMED_DESTINATIONS,
            });
        }
        entries.push((entry.name.clone(), value));
        let tree = written_tree(&entries)?;
        let mut names = names;
        names.insert("Dests", Object::Dictionary(tree));
        catalog.remove(b"Dests");
        catalog.insert("Names", Object::Dictionary(names));
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }

    /// Remove the named destination `name` from the catalog, preserving every
    /// other entry (§12.3.2).
    ///
    /// Both a legacy `/Dests` dictionary and the `/Names /Dests` name tree are
    /// searched; an empty dictionary, tree or `/Names` entry is pruned.
    /// Refuses an unknown name, an empty name and a malformed tree, leaving
    /// the catalog unchanged.
    pub fn remove_named_destination(&mut self, name: &str) -> Result<()> {
        if name.is_empty() {
            return Err(Error::malformed("a named destination must not be empty"));
        }
        caps::check_text(name)?;
        let (root_id, mut catalog) = catalog_state(self)?;
        let mut changed = false;
        let mut found = false;
        if let Some(dests) = catalog.get(b"Dests").cloned() {
            match super::shallow(self, Some(&dests))? {
                Some(Object::Dictionary(mut dict)) => {
                    let keys: Vec<Vec<u8>> = dict
                        .entries()
                        .iter()
                        .filter(|(key, _)| key.as_slice() == name.as_bytes())
                        .map(|(key, _)| key.clone())
                        .collect();
                    for key in keys {
                        dict.remove(&key);
                        found = true;
                    }
                    if found {
                        changed = true;
                        if dict.entries().is_empty() {
                            catalog.remove(b"Dests");
                        } else {
                            catalog.insert("Dests", Object::Dictionary(dict));
                        }
                    }
                }
                Some(Object::Null) | None => {}
                _ => return Err(Error::malformed("the catalog /Dests is not a dictionary")),
            }
        }
        let names = names_dictionary(self, &catalog)?;
        if names.get(b"Dests").is_some() {
            let mut entries = tree_entries(self, &names)?;
            let before = entries.len();
            entries.retain(|(key, _)| key != name);
            if entries.len() != before {
                found = true;
                changed = true;
                let mut names = names;
                if entries.is_empty() {
                    names.remove(b"Dests");
                    if names.entries().is_empty() {
                        catalog.remove(b"Names");
                    } else {
                        catalog.insert("Names", Object::Dictionary(names));
                    }
                } else {
                    let tree = written_tree(&entries)?;
                    names.insert("Dests", Object::Dictionary(tree));
                    catalog.insert("Names", Object::Dictionary(names));
                }
            }
        }
        if !found {
            return Err(Error::malformed("no named destination with that name"));
        }
        if changed {
            self.set_object(root_id, Object::Dictionary(catalog));
        }
        Ok(())
    }
}

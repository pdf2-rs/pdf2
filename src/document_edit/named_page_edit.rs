//! Single-entry named-page authoring (§7.7.4 Table 32, §12.7.7).
//!
//! [`set_named_page`](MutableDocument::set_named_page) adds or replaces one
//! name in the catalog's `/Names` `/Pages` name tree while preserving every
//! other named page and `/Names` entry;
//! [`remove_named_page`](MutableDocument::remove_named_page) and
//! [`clear_named_pages`](MutableDocument::clear_named_pages) remove one or all.

use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::named_destination_write::text_string;
use crate::named_pages::{MAX_NAMED_PAGES, NamedPageEntry, NamedPageTarget};
use crate::object::{Dictionary, Object, ObjectId};

const MAX_TREE_DEPTH: usize = 64;
const MAX_TREE_NODES: usize = 65_536;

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
    value: &Object,
    entries: &mut Vec<(String, Object)>,
    seen: &mut BTreeSet<String>,
    nodes: &mut usize,
    visited: &mut BTreeSet<ObjectId>,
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
    let dict = match value {
        Object::Dictionary(dict) => dict.clone(),
        Object::Reference(raw_id) => {
            let id = edit.canonical_id(*raw_id);
            if !visited.insert(id) {
                return Err(Error::malformed(
                    "an /Pages name tree has a cycle or repeated node",
                ));
            }
            match edit.get_object(id)? {
                Object::Dictionary(dict) => dict,
                Object::Null => return Ok(()),
                _ => {
                    return Err(Error::malformed(
                        "an /Pages name tree node is not a dictionary",
                    ));
                }
            }
        }
        Object::Null => return Ok(()),
        _ => return Err(Error::malformed("/Pages is not a name tree")),
    };
    if let Some(names) = dict.get(b"Names") {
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
        if items.len() / 2 > MAX_NAMED_PAGES.saturating_sub(entries.len()) {
            return Err(Error::TooMany {
                what: "named pages",
                limit: MAX_NAMED_PAGES,
            });
        }
        for pair in items.chunks(2) {
            let key = key_text(edit, &pair[0])?;
            if !seen.insert(key.clone()) {
                return Err(Error::malformed("an /Pages name tree has duplicate names"));
            }
            if !matches!(pair[1], Object::Reference(_)) {
                return Err(Error::malformed(
                    "an /Pages name-tree entry is not an indirect reference",
                ));
            }
            entries.push((key, pair[1].clone()));
        }
    }
    if let Some(kids) = dict.get(b"Kids") {
        let kids = match kids {
            Object::Array(items) => items.clone(),
            other => match super::shallow(edit, Some(other))? {
                Some(Object::Array(items)) => items,
                Some(Object::Null) | None => Vec::new(),
                _ => return Err(Error::malformed("a name tree /Kids is not an array")),
            },
        };
        if kids.len() > MAX_TREE_NODES.saturating_sub(*nodes) {
            return Err(Error::TooMany {
                what: "name tree nodes",
                limit: MAX_TREE_NODES,
            });
        }
        for kid in &kids {
            collect_tree(edit, kid, entries, seen, nodes, visited, depth + 1)?;
        }
    }
    Ok(())
}

fn entries_of(edit: &MutableDocument, names: &Dictionary) -> Result<Vec<(String, Object)>> {
    let mut entries = Vec::new();
    let mut seen = BTreeSet::new();
    let mut nodes = 0;
    let mut visited = BTreeSet::new();
    if let Some(tree) = names.get(b"Pages") {
        collect_tree(
            edit,
            tree,
            &mut entries,
            &mut seen,
            &mut nodes,
            &mut visited,
            0,
        )?;
    }
    Ok(entries)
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

impl MutableDocument {
    /// Add or replace one named page in the catalog's `/Names` `/Pages` name
    /// tree (§7.7.4 Table 32, §12.7.7).
    ///
    /// The name must be non-empty and within the text cap. The target is
    /// either a zero-based page index or an indirect reference to an existing
    /// page in the page tree; an out-of-range index, a direct page or a
    /// reference that does not name a page is refused. Every other named page
    /// and every other `/Names` entry is preserved; more than 4096 named pages
    /// are refused before the catalog changes.
    pub fn set_named_page(&mut self, entry: &NamedPageEntry) -> Result<()> {
        if entry.name.is_empty() {
            return Err(Error::malformed("a named page must not be empty"));
        }
        caps::check_text(&entry.name)?;
        let pages = self.pages()?;
        let page_id = match &entry.target {
            NamedPageTarget::Index(index) => pages
                .get(*index)
                .ok_or_else(|| Error::malformed("a named page index is past the last page"))?
                .id
                .ok_or_else(|| Error::malformed("a direct page has no object to reference"))?,
            NamedPageTarget::Reference(id) => {
                let target = self.canonical_id(*id);
                if !pages.iter().any(|page| page.id == Some(target)) {
                    return Err(Error::malformed(
                        "a named page reference does not name an existing page",
                    ));
                }
                target
            }
        };
        let (root_id, mut catalog, mut names) = super::attachment_edit::catalog_state(self)?;
        let mut entries = entries_of(self, &names)?;
        entries.retain(|(name, _)| name != &entry.name);
        if entries.len() >= MAX_NAMED_PAGES {
            return Err(Error::TooMany {
                what: "named pages",
                limit: MAX_NAMED_PAGES,
            });
        }
        entries.push((entry.name.clone(), Object::Reference(page_id)));
        let tree = written_tree(&entries)?;
        names.insert("Pages", Object::Dictionary(tree));
        super::attachment_edit::write_names(self, root_id, &mut catalog, &names);
        Ok(())
    }

    /// Remove the named page `name` from the catalog's `/Names` `/Pages` name
    /// tree, preserving every other named page and `/Names` entry (§12.7.7).
    ///
    /// An empty `/Pages` tree is pruned, and an empty `/Names` dictionary is
    /// removed. Refuses an unknown or empty name and a malformed tree, leaving
    /// the catalog unchanged.
    pub fn remove_named_page(&mut self, name: &str) -> Result<()> {
        if name.is_empty() {
            return Err(Error::malformed("a named page must not be empty"));
        }
        caps::check_text(name)?;
        let (root_id, mut catalog, mut names) = super::attachment_edit::catalog_state(self)?;
        if names.get(b"Pages").is_none() {
            return Err(Error::malformed("no named page with that name"));
        }
        let mut entries = entries_of(self, &names)?;
        let before = entries.len();
        entries.retain(|(key, _)| key != name);
        if entries.len() == before {
            return Err(Error::malformed("no named page with that name"));
        }
        if entries.is_empty() {
            names.remove(b"Pages");
        } else {
            let tree = written_tree(&entries)?;
            names.insert("Pages", Object::Dictionary(tree));
        }
        super::attachment_edit::write_names(self, root_id, &mut catalog, &names);
        Ok(())
    }

    /// Remove every named page from the catalog's `/Names` `/Pages` entry,
    /// preserving other `/Names` entries and the page tree (§12.7.7).
    pub fn clear_named_pages(&mut self) -> Result<()> {
        let (root_id, mut catalog, mut names) = super::attachment_edit::catalog_state(self)?;
        if names.remove(b"Pages").is_some() {
            super::attachment_edit::write_names(self, root_id, &mut catalog, &names);
        }
        Ok(())
    }
}

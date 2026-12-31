//! Named invisible pages from the catalog's `/Names` `/Templates` name tree
//! (§7.7.4 Table 32, §12.7.7).
//!
//! The name tree maps each name to an indirect page or template object
//! reference. The reader walks it bounded in depth, nodes and entries, rejects
//! cycles, duplicate names and malformed nodes, and validates that every
//! target resolves to a page or template dictionary.

use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

/// Most named templates one document may declare, matching the name-tree caps.
pub(crate) const MAX_NAMED_TEMPLATES: usize = 4096;
const MAX_NAME_TREE_DEPTH: usize = 64;
const MAX_NAME_TREE_NODES: usize = 65_536;

/// One named template from the catalog's `/Names` `/Templates` name tree
/// (§7.7.4 Table 32, §12.7.7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedTemplate {
    /// The template's name from the name tree key.
    pub name: String,
    /// The canonical indirect page or template object the entry names.
    pub template_ref: ObjectId,
}

/// One named template written by [`crate::MutableDocument::set_named_template`]
/// (§7.7.4 Table 32, §12.7.7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedTemplateEntry {
    /// The template's name; must be non-empty and within the text cap.
    pub name: String,
    /// An indirect reference to an existing page or template object.
    pub template_ref: ObjectId,
}

/// Whether a dictionary is a page or invisible template page object.
///
/// A page dictionary has `/Type /Page`; a template has `/Type /Template`
/// (§7.7.3.3 Table 31). A dictionary without a `/Type` is accepted when it is
/// leaf-like and carries `/MediaBox` or `/Parent`, mirroring the page-like
/// check used for named pages outside the page tree.
pub(crate) fn is_page_or_template<S: ObjectSource>(source: &S, dict: &Dictionary) -> Result<bool> {
    match source.resolve_shallow(dict.get(b"Type"))? {
        Some(Object::Name(name)) => Ok(name == b"Page" || name == b"Template"),
        Some(Object::Null) | None => Ok(!dict.contains_key(b"Kids")
            && (dict.contains_key(b"MediaBox") || dict.contains_key(b"Parent"))),
        Some(_) => Ok(false),
    }
}

impl Document {
    /// The named invisible pages in the catalog's `/Names` `/Templates` name
    /// tree (§7.7.4 Table 32, §12.7.7), sorted by name.
    ///
    /// Empty when the catalog has no `/Names` dictionary or no `/Templates`
    /// entry. A malformed `/Names` dictionary, tree node, `/Names` or `/Kids`
    /// array, key or target is refused, as are cycles, repeated nodes,
    /// duplicate names, targets that do not resolve to a page or template
    /// dictionary, and more than 4096 entries or tree nodes.
    pub fn named_templates(&self) -> Result<Vec<NamedTemplate>> {
        let catalog = self.catalog_dict()?;
        let Some(names) = catalog.get(b"Names") else {
            return Ok(Vec::new());
        };
        let names = match self.resolve_shallow(Some(names))? {
            None | Some(Object::Null) => return Ok(Vec::new()),
            Some(Object::Dictionary(dict)) => dict,
            _ => return Err(Error::malformed("the catalog /Names is not a dictionary")),
        };
        let Some(templates) = names.get(b"Templates") else {
            return Ok(Vec::new());
        };
        let mut visited = BTreeSet::new();
        let tree = match templates {
            Object::Null => return Ok(Vec::new()),
            Object::Dictionary(dict) => dict.clone(),
            Object::Reference(raw_id) => {
                let id = self.canonical_id(*raw_id);
                visited.insert(id);
                match self.get_object(id)? {
                    Object::Dictionary(dict) => dict,
                    Object::Null => return Ok(Vec::new()),
                    _ => return Err(Error::malformed("/Templates is not a name tree")),
                }
            }
            _ => return Err(Error::malformed("/Templates is not a name tree")),
        };
        let mut entries = Vec::new();
        let mut names_seen = BTreeSet::new();
        let mut nodes = 0;
        self.collect_named_templates(
            &tree,
            &mut entries,
            &mut names_seen,
            &mut nodes,
            &mut visited,
            0,
        )?;
        let mut out = Vec::with_capacity(entries.len());
        for (name, value) in entries {
            let Object::Reference(raw_id) = value else {
                return Err(Error::malformed(
                    "a /Templates name-tree entry is not an indirect reference",
                ));
            };
            let template_ref = self.canonical_id(raw_id);
            match self.get_object(template_ref)? {
                Object::Dictionary(dict) if is_page_or_template(self, &dict)? => {}
                _ => {
                    return Err(Error::malformed(
                        "a /Templates name-tree entry does not reference a template page object",
                    ));
                }
            }
            out.push(NamedTemplate { name, template_ref });
        }
        out.sort_by(|left, right| left.name.cmp(&right.name));
        Ok(out)
    }

    fn collect_named_templates(
        &self,
        tree: &Dictionary,
        entries: &mut Vec<(String, Object)>,
        names_seen: &mut BTreeSet<String>,
        nodes: &mut usize,
        visited: &mut BTreeSet<ObjectId>,
        depth: usize,
    ) -> Result<()> {
        if depth > MAX_NAME_TREE_DEPTH {
            return Err(Error::malformed("a name tree is nested too deeply"));
        }
        *nodes += 1;
        if *nodes > MAX_NAME_TREE_NODES {
            return Err(Error::TooMany {
                what: "name tree nodes",
                limit: MAX_NAME_TREE_NODES,
            });
        }
        if tree.len() > MAX_NAME_TREE_NODES {
            return Err(Error::TooMany {
                what: "name tree entries",
                limit: MAX_NAME_TREE_NODES,
            });
        }
        if let Some(value) = tree.get(b"Names") {
            let owned;
            let items: &[Object] = match value {
                Object::Array(items) => items.as_slice(),
                Object::Reference(id) => {
                    owned = match self.get_object(*id)? {
                        Object::Array(items) => items,
                        Object::Null => Vec::new(),
                        _ => {
                            return Err(Error::malformed(
                                "a /Templates name tree /Names is not an array",
                            ));
                        }
                    };
                    owned.as_slice()
                }
                Object::Null => &[],
                _ => {
                    return Err(Error::malformed(
                        "a /Templates name tree /Names is not an array",
                    ));
                }
            };
            if items.len() % 2 != 0 {
                return Err(Error::malformed(
                    "a /Templates name tree entry has no value",
                ));
            }
            let pairs = items.len() / 2;
            if pairs > MAX_NAMED_TEMPLATES.saturating_sub(entries.len()) {
                return Err(Error::TooMany {
                    what: "named templates",
                    limit: MAX_NAMED_TEMPLATES,
                });
            }
            for pair in items.chunks(2) {
                let name = match &pair[0] {
                    Object::String(string) => caps::text(string)?,
                    Object::Reference(id) => match self.get_object(*id)? {
                        Object::String(string) => caps::text(&string)?,
                        _ => return Err(Error::malformed("a name tree key is not a string")),
                    },
                    _ => return Err(Error::malformed("a name tree key is not a string")),
                };
                if !names_seen.insert(name.clone()) {
                    return Err(Error::malformed(
                        "a /Templates name tree has duplicate names",
                    ));
                }
                if !matches!(pair[1], Object::Reference(_)) {
                    return Err(Error::malformed(
                        "a /Templates name-tree entry is not an indirect reference",
                    ));
                }
                entries.push((name, pair[1].clone()));
            }
        }
        if let Some(value) = tree.get(b"Kids") {
            let owned;
            let kids: &[Object] = match value {
                Object::Array(items) => items.as_slice(),
                Object::Reference(id) => {
                    owned = match self.get_object(*id)? {
                        Object::Array(items) => items,
                        Object::Null => Vec::new(),
                        _ => {
                            return Err(Error::malformed(
                                "a /Templates name tree /Kids is not an array",
                            ));
                        }
                    };
                    owned.as_slice()
                }
                Object::Null => &[],
                _ => {
                    return Err(Error::malformed(
                        "a /Templates name tree /Kids is not an array",
                    ));
                }
            };
            if kids.len() > MAX_NAME_TREE_NODES.saturating_sub(*nodes) {
                return Err(Error::TooMany {
                    what: "name tree nodes",
                    limit: MAX_NAME_TREE_NODES,
                });
            }
            for kid in kids {
                let child = match kid {
                    Object::Reference(raw_id) => {
                        let id = self.canonical_id(*raw_id);
                        if !visited.insert(id) {
                            return Err(Error::malformed(
                                "a /Templates name tree has a cycle or repeated node",
                            ));
                        }
                        match self.get_object(id)? {
                            Object::Dictionary(dict) => dict,
                            Object::Null => continue,
                            _ => {
                                return Err(Error::malformed(
                                    "a /Templates name tree node is not a dictionary",
                                ));
                            }
                        }
                    }
                    Object::Dictionary(dict) => dict.clone(),
                    _ => {
                        return Err(Error::malformed(
                            "a /Templates name tree node is not a dictionary",
                        ));
                    }
                };
                self.collect_named_templates(
                    &child,
                    entries,
                    names_seen,
                    nodes,
                    visited,
                    depth + 1,
                )?;
            }
        }
        Ok(())
    }
}

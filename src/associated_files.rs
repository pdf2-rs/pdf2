//! Shared `/AF` associated-file reading for the catalog, pages and annotations
//! (§14.13, Table 166).

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::navigate::AssociatedFile;
use crate::object::{Dictionary, Object};

/// Maximum `/AF` entries one context (catalog, page or annotation) may declare.
pub(crate) const MAX_AF_ENTRIES: usize = 4096;
/// Maximum nodes walked in an `/AF` name tree.
const MAX_AF_NAME_TREE_NODES: usize = 65_536;
/// Maximum nesting depth of an `/AF` name tree.
const MAX_AF_NAME_TREE_DEPTH: usize = 64;

fn text_entry<S: ObjectSource>(
    source: &S,
    dict: &Dictionary,
    key: &[u8],
) -> Result<Option<String>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    Ok(match source.resolve_shallow(Some(value))? {
        Some(Object::String(string)) => Some(caps::text(&string)?),
        Some(Object::Name(name)) => Some(caps::bytes(&name)?),
        _ => None,
    })
}

fn associated_file<S: ObjectSource>(source: &S, item: &Object) -> Result<AssociatedFile> {
    let id = item.as_reference();
    let Some(Object::Dictionary(spec)) = source.resolve_shallow(Some(item))? else {
        return Err(Error::malformed(
            "an /AF entry must be a file specification dictionary",
        ));
    };
    let filename = match text_entry(source, &spec, b"UF")? {
        Some(name) => Some(name),
        None => text_entry(source, &spec, b"F")?,
    };
    let stream = match spec.get(b"EF") {
        Some(ef) => match source.resolve_shallow(Some(ef))? {
            Some(Object::Dictionary(ef)) => ef
                .get(b"F")
                .or_else(|| ef.get(b"UF"))
                .and_then(Object::as_reference),
            _ => None,
        },
        None => None,
    };
    Ok(AssociatedFile {
        id,
        filename,
        description: text_entry(source, &spec, b"Desc")?,
        relationship: text_entry(source, &spec, b"AFRelationship")?,
        stream,
    })
}

fn collect_name_tree<S: ObjectSource>(
    source: &S,
    node: &Dictionary,
    items: &mut Vec<Object>,
    depth: usize,
    nodes: &mut usize,
) -> Result<()> {
    if depth > MAX_AF_NAME_TREE_DEPTH {
        return Err(Error::malformed("an /AF name tree is nested too deeply"));
    }
    *nodes += 1;
    if *nodes > MAX_AF_NAME_TREE_NODES {
        return Err(Error::TooMany {
            what: "name tree nodes",
            limit: MAX_AF_NAME_TREE_NODES,
        });
    }
    let mut any = false;
    if let Some(names) = node.get(b"Names") {
        any = true;
        let entries = match source.resolve_shallow(Some(names))? {
            Some(Object::Array(entries)) => entries,
            Some(Object::Null) | None => Vec::new(),
            Some(_) => return Err(Error::malformed("/AF name tree /Names must be an array")),
        };
        if entries.len() > MAX_AF_ENTRIES * 2 {
            return Err(Error::TooMany {
                what: "/AF entries",
                limit: MAX_AF_ENTRIES,
            });
        }
        if entries.len() % 2 != 0 {
            return Err(Error::malformed(
                "an /AF name tree /Names array has an unmatched key",
            ));
        }
        for pair in entries.chunks(2) {
            let Some(value) = pair.get(1) else {
                continue;
            };
            if items.len() >= MAX_AF_ENTRIES {
                return Err(Error::TooMany {
                    what: "/AF entries",
                    limit: MAX_AF_ENTRIES,
                });
            }
            items.push(value.clone());
        }
    }
    if let Some(kids) = node.get(b"Kids") {
        any = true;
        let kids = match source.resolve_shallow(Some(kids))? {
            Some(Object::Array(kids)) => kids,
            Some(Object::Null) | None => Vec::new(),
            Some(_) => return Err(Error::malformed("/AF name tree /Kids must be an array")),
        };
        if kids.len() > MAX_AF_NAME_TREE_NODES {
            return Err(Error::TooMany {
                what: "name tree nodes",
                limit: MAX_AF_NAME_TREE_NODES,
            });
        }
        for kid in &kids {
            let Some(child) = source.resolve_shallow(Some(kid))? else {
                continue;
            };
            match child {
                Object::Dictionary(child) => {
                    collect_name_tree(source, &child, items, depth + 1, nodes)?;
                }
                Object::Null => {}
                _ => {
                    return Err(Error::malformed(
                        "an /AF name tree node is not a dictionary",
                    ));
                }
            }
        }
    }
    if !any {
        return Err(Error::malformed(
            "an /AF name tree node has no /Names or /Kids",
        ));
    }
    Ok(())
}

/// Read the file-specification entries of an `/AF` value.
///
/// Catalog and page `/AF` entries are arrays; annotation entries may also be
/// name trees, whose leaf values are the file specifications. Entries are
/// capped at 4096, name-tree nodes at 65 536 and depth at 64.
pub(crate) fn af_items<S: ObjectSource>(
    source: &S,
    value: &Object,
    allow_name_tree: bool,
) -> Result<Vec<Object>> {
    if let Object::Array(items) = value
        && items.len() > MAX_AF_ENTRIES
    {
        return Err(Error::TooMany {
            what: "/AF entries",
            limit: MAX_AF_ENTRIES,
        });
    }
    let Some(resolved) = source.resolve_shallow(Some(value))? else {
        return Ok(Vec::new());
    };
    match resolved {
        Object::Array(items) => {
            if items.len() > MAX_AF_ENTRIES {
                return Err(Error::TooMany {
                    what: "/AF entries",
                    limit: MAX_AF_ENTRIES,
                });
            }
            Ok(items)
        }
        Object::Null => Ok(Vec::new()),
        Object::Dictionary(tree) if allow_name_tree => {
            let mut items = Vec::new();
            let mut nodes = 0;
            collect_name_tree(source, &tree, &mut items, 0, &mut nodes)?;
            Ok(items)
        }
        _ => Err(Error::malformed("/AF must be an array")),
    }
}

/// Read `/AF` entries from `dict` into [`AssociatedFile`] records.
pub(crate) fn read_af<S: ObjectSource>(
    source: &S,
    dict: &Dictionary,
    allow_name_tree: bool,
) -> Result<Vec<AssociatedFile>> {
    let Some(value) = dict.get(b"AF") else {
        return Ok(Vec::new());
    };
    let items = af_items(source, value, allow_name_tree)?;
    let mut files = Vec::with_capacity(items.len());
    for item in &items {
        files.push(associated_file(source, item)?);
    }
    Ok(files)
}

impl Document {
    /// The associated files `/AF` of one annotation (§14.13, Table 166).
    ///
    /// `annotation_index` is the zero-based position in the page's `/Annots`
    /// array, as used by the annotation authoring methods. `/AF` may be an
    /// array of file specification dictionaries or a name tree whose leaf
    /// values are file specifications; an absent or null `/AF` returns an
    /// empty list. Each entry resolves like [`Document::associated_files`],
    /// and its stream bytes decode through [`Document::associated_file_data`].
    /// Entries are capped at 4096 and malformed `/AF` values, non-dictionary
    /// annotations and out-of-range pages or annotation indexes are refused.
    pub fn page_annotation_associated_files(
        &self,
        page_index: usize,
        annotation_index: usize,
    ) -> Result<Vec<AssociatedFile>> {
        let page = self.page(page_index)?;
        let entries = self.annotation_entries(&page)?;
        let entry = entries
            .get(annotation_index)
            .ok_or_else(|| Error::malformed("annotation index is past the last annotation"))?;
        let Some(Object::Dictionary(dict)) = self.resolve_shallow(Some(entry))? else {
            return Err(Error::malformed("annotation is not a dictionary"));
        };
        let has_subtype = match dict.get(b"Subtype") {
            Some(value) => matches!(self.resolve_shallow(Some(value))?, Some(Object::Name(_))),
            None => false,
        };
        if !has_subtype {
            return Err(Error::malformed("annotation has no /Subtype name"));
        }
        read_af(self, &dict, true)
    }
}

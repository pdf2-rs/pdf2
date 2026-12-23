//! Authoring PDF 2.0 document parts (§14.12).

use alloc::vec;
use alloc::vec::Vec;

use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

/// One node of a document part tree to author (§14.12).
///
/// [`MutableDocument::set_document_parts`](crate::MutableDocument::set_document_parts)
/// writes one `/Type /DPart` dictionary per node, linked by `/DParts` and
/// `/Parent`, under a catalog `/DPartRoot`. The document itself is the root
/// node; `entries` become its direct children, in order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DocumentPartEntry {
    /// Child nodes, in declaration order; empty writes a leaf part.
    pub children: Vec<DocumentPartEntry>,
}

/// One flattened node: its parent and its children indexes in the flat list.
pub(crate) struct PartNode {
    pub(crate) parent: Option<usize>,
    pub(crate) children: Vec<usize>,
}

/// Flatten `entries` under a synthetic root node at index 0.
///
/// Refuses a total node count (root included) past the reader's 4096-node cap
/// or a nesting depth past its 64-level cap before any object is written.
pub(crate) fn flatten(entries: &[DocumentPartEntry]) -> Result<Vec<PartNode>> {
    fn walk(
        entry: &DocumentPartEntry,
        parent: usize,
        depth: usize,
        nodes: &mut Vec<PartNode>,
    ) -> Result<usize> {
        if depth > 64 {
            return Err(Error::malformed("the document parts are nested too deeply"));
        }
        if nodes.len() >= 4096 {
            return Err(Error::TooMany {
                what: "document parts",
                limit: 4096,
            });
        }
        let index = nodes.len();
        nodes.push(PartNode {
            parent: Some(parent),
            children: Vec::new(),
        });
        let mut children = Vec::with_capacity(entry.children.len());
        for child in &entry.children {
            children.push(walk(child, index, depth + 1, nodes)?);
        }
        nodes[index].children = children;
        Ok(index)
    }

    let mut nodes = vec![PartNode {
        parent: None,
        children: Vec::new(),
    }];
    let mut children = Vec::with_capacity(entries.len());
    for entry in entries {
        children.push(walk(entry, 0, 1, &mut nodes)?);
    }
    nodes[0].children = children;
    Ok(nodes)
}

/// The `/DPart` dictionary for one flattened node.
pub(crate) fn node_dictionary(nodes: &[PartNode], ids: &[ObjectId], index: usize) -> Dictionary {
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("DPart"));
    if let Some(parent) = nodes[index].parent {
        dict.insert("Parent", Object::Reference(ids[parent]));
    }
    if !nodes[index].children.is_empty() {
        let parts = nodes[index]
            .children
            .iter()
            .map(|&child| Object::Reference(ids[child]))
            .collect();
        dict.insert("DParts", Object::Array(parts));
    }
    dict
}

/// The `/DPartRoot` dictionary naming the root node.
pub(crate) fn root_dictionary(root: ObjectId) -> Dictionary {
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("DPartRoot"));
    dict.insert("DPartRootNode", Object::Reference(root));
    dict
}

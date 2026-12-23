//! Document parts authoring on [`MutableDocument`] (§14.12).

use alloc::vec::Vec;

use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};
use crate::part_author::*;

impl MutableDocument {
    /// Replace the catalog's `/DPartRoot` hierarchy (§14.12).
    ///
    /// `entries` become the root node's direct `/DParts` children, each
    /// written as one `/Type /DPart` dictionary with `/Parent` and `/DParts`
    /// links. An empty slice removes `/DPartRoot`. More than 4096 nodes
    /// (root included) and nesting deeper than 64 levels are refused before
    /// anything changes.
    pub fn set_document_parts(&mut self, entries: &[crate::DocumentPartEntry]) -> Result<()> {
        let nodes = flatten(entries)?;
        let root_id = match self.base().trailer().get(b"Root") {
            Some(Object::Reference(id)) => *id,
            _ => return Err(Error::malformed("/Root must be an indirect object")),
        };
        self.atomic(|edit| {
            let mut catalog = edit
                .get_object(root_id)?
                .as_dict()
                .cloned()
                .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))?;
            if entries.is_empty() {
                catalog.remove(b"DPartRoot");
                edit.set_object(root_id, Object::Dictionary(catalog));
                return Ok(());
            }
            let mut ids: Vec<ObjectId> = Vec::with_capacity(nodes.len());
            for _ in &nodes {
                let id = edit.try_add_object(Object::Null)?;
                ids.push(id);
            }
            for index in 0..nodes.len() {
                edit.set_object(
                    ids[index],
                    Object::Dictionary(node_dictionary(&nodes, &ids, index)),
                );
            }
            let root_dict = edit.try_add_object(Object::Dictionary(root_dictionary(ids[0])))?;
            catalog.insert("DPartRoot", Object::Reference(root_dict));
            edit.set_object(root_id, Object::Dictionary(catalog));
            Ok(())
        })
    }

    /// Remove the catalog's `/DPartRoot` hierarchy (§14.12), if present.
    pub fn clear_document_parts(&mut self) -> Result<()> {
        self.set_document_parts(&[])
    }
}

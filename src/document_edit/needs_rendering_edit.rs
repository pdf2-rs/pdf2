//! Catalog `/NeedsRendering` authoring helper.

use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

fn catalog_id(edit: &MutableDocument) -> Result<ObjectId> {
    match edit.base().trailer().get(b"Root") {
        Some(Object::Reference(id)) => Ok(*id),
        _ => Err(Error::malformed("/Root must be an indirect object")),
    }
}

fn catalog_dictionary(edit: &MutableDocument, id: ObjectId) -> Result<Dictionary> {
    edit.get_object(id)?
        .as_dict()
        .cloned()
        .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))
}

impl MutableDocument {
    /// Set or clear the catalog's `/NeedsRendering` flag (§7.7.2 Table 29).
    ///
    /// `true` writes the Boolean entry; `false` removes it, since the default
    /// is false.
    pub fn set_needs_rendering(&mut self, value: bool) -> Result<()> {
        let root_id = catalog_id(self)?;
        let mut catalog = catalog_dictionary(self, root_id)?;
        if value {
            catalog.insert("NeedsRendering", Object::Boolean(true));
        } else {
            catalog.remove(b"NeedsRendering");
        }
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }
}

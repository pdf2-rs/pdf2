//! Catalog `/Collection` authoring (§12.3.5).

use crate::collection::Collection;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};

fn catalog_id(edit: &MutableDocument) -> Result<ObjectId> {
    match edit.base().trailer().get(b"Root") {
        Some(Object::Reference(id)) => Ok(*id),
        _ => Err(Error::malformed("/Root must be an indirect object")),
    }
}

impl MutableDocument {
    /// Replace the catalog's `/Collection` dictionary (§12.3.5).
    ///
    /// Writes `/View` (`D`, `T` or `H`), `/Sort` (`S` and `A`) and the
    /// ordered `/Schema` field dictionaries. A collection with no view, sort
    /// or fields removes `/Collection`. Empty or over-long names, duplicate
    /// field names, an unknown view or subtype, and more than 4096 schema
    /// fields are refused before the catalog changes.
    pub fn set_collection(&mut self, collection: &Collection) -> Result<()> {
        let dict = crate::collection_write::collection_dictionary(collection)?;
        let root_id = catalog_id(self)?;
        let mut catalog = self
            .get_object(root_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))?;
        match dict {
            Some(dict) => {
                catalog.insert("Collection", Object::Dictionary(dict));
            }
            None => {
                catalog.remove(b"Collection");
            }
        }
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }

    /// Remove the catalog's `/Collection` dictionary.
    pub fn clear_collection(&mut self) -> Result<()> {
        self.set_collection(&Collection::default())
    }
}

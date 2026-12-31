//! Catalog `/Collection /Split` authoring (§12.3.5, Table 158).

use crate::collection_split::CollectionSplit;
use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

fn catalog_id(edit: &MutableDocument) -> Result<ObjectId> {
    match edit.base().trailer().get(b"Root") {
        Some(Object::Reference(id)) => Ok(*id),
        _ => Err(Error::malformed("/Root must be an indirect object")),
    }
}

impl MutableDocument {
    /// Replace the catalog's `/Collection /Split` dictionary (§12.3.5,
    /// Table 158).
    ///
    /// Writes `/Type /CollectionSplit` and the set `/Direction` (`H`, `V` or
    /// `N`) and `/Position` (`0..=100`). Other `/Collection` entries
    /// (`/View`, `/Sort`, `/Schema`, `/Colors` and unmodelled keys) and other
    /// catalog entries are preserved. A split value with neither entry set
    /// removes `/Split`, and an empty `/Collection` is removed too. Unknown
    /// directions, finite out-of-range positions and a non-dictionary
    /// `/Collection` are refused before the overlay changes.
    pub fn set_collection_split(&mut self, split: &CollectionSplit) -> Result<()> {
        let split_dict = crate::collection_write::collection_split_dictionary(split)?;
        let root_id = catalog_id(self)?;
        let mut catalog = self
            .get_object(root_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))?;
        let (collection_id, mut collection) = match catalog.get(b"Collection") {
            None | Some(Object::Null) => (None, Dictionary::new()),
            Some(Object::Reference(id)) => {
                let dict = self
                    .get_object(*id)?
                    .as_dict()
                    .cloned()
                    .ok_or_else(|| Error::malformed("/Collection must be a dictionary"))?;
                (Some(*id), dict)
            }
            Some(value) => match self.resolve(Some(value))? {
                Some(Object::Dictionary(dict)) => (None, dict),
                Some(Object::Null) | None => (None, Dictionary::new()),
                _ => return Err(Error::malformed("/Collection must be a dictionary")),
            },
        };
        match split_dict {
            Some(dict) => {
                collection.insert("Split", Object::Dictionary(dict));
            }
            None => {
                collection.remove(b"Split");
            }
        }
        if let Some(id) = collection_id {
            if collection.is_empty() {
                catalog.remove(b"Collection");
                self.set_object(root_id, Object::Dictionary(catalog));
            } else {
                self.set_object(id, Object::Dictionary(collection));
            }
            return Ok(());
        }
        if collection.is_empty() {
            catalog.remove(b"Collection");
        } else {
            catalog.insert("Collection", Object::Dictionary(collection));
        }
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }

    /// Remove the catalog's `/Collection /Split` dictionary.
    pub fn clear_collection_split(&mut self) -> Result<()> {
        self.set_collection_split(&CollectionSplit::default())
    }
}

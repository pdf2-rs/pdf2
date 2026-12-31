//! Catalog `/Collection /Colors` authoring (§12.3.5, Table 157).

use crate::collection_colors::CollectionColors;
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
    /// Replace the catalog's `/Collection /Colors` dictionary (§12.3.5,
    /// Table 157).
    ///
    /// Writes `/Type /CollectionColors` and the set colors. Other `/Collection`
    /// entries (`/View`, `/Sort`, `/Schema` and unmodelled keys) and other
    /// catalog entries are preserved. A colors value with no color set removes
    /// `/Colors`, and an empty `/Collection` is removed too. Non-finite or
    /// out-of-range components and a non-dictionary `/Collection` are refused
    /// before the overlay changes.
    pub fn set_collection_colors(&mut self, colors: &CollectionColors) -> Result<()> {
        let colors_dict = crate::collection_write::collection_colors_dictionary(colors)?;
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
        match colors_dict {
            Some(dict) => {
                collection.insert("Colors", Object::Dictionary(dict));
            }
            None => {
                collection.remove(b"Colors");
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

    /// Remove the catalog's `/Collection /Colors` dictionary.
    pub fn clear_collection_colors(&mut self) -> Result<()> {
        self.set_collection_colors(&CollectionColors::default())
    }
}

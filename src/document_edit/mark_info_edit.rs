//! Catalog `/MarkInfo` authoring (§14.7.1).

use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::mark_info::MarkInfo;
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
    /// Replace the catalog's `/MarkInfo` flags (§14.7.1), preserving unrelated
    /// entries; all-false removes the dictionary.
    pub fn set_mark_info(&mut self, info: &MarkInfo) -> Result<()> {
        let root_id = catalog_id(self)?;
        let mut catalog = catalog_dictionary(self, root_id)?;
        let mut dict = match catalog.get(b"MarkInfo") {
            Some(value) => match self.resolve(Some(value))? {
                Some(Object::Dictionary(dict)) => dict,
                Some(Object::Null) | None => Dictionary::new(),
                _ => return Err(Error::malformed("/MarkInfo must be a dictionary")),
            },
            None => Dictionary::new(),
        };
        if dict.entries().len() > 4096 {
            return Err(Error::TooMany {
                what: "/MarkInfo entries",
                limit: 4096,
            });
        }
        crate::mark_info::write_into(&mut dict, info);
        if dict.entries().is_empty() {
            catalog.remove(b"MarkInfo");
        } else {
            catalog.insert("MarkInfo", Object::Dictionary(dict));
        }
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }

    /// Remove the catalog's `/MarkInfo` entry.
    pub fn clear_mark_info(&mut self) -> Result<()> {
        let root_id = catalog_id(self)?;
        let mut catalog = catalog_dictionary(self, root_id)?;
        if catalog.remove(b"MarkInfo").is_some() {
            self.set_object(root_id, Object::Dictionary(catalog));
        }
        Ok(())
    }
}

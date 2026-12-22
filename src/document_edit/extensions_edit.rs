//! Catalog `/Extensions` authoring (§7.12).

use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::extensions::extensions_dictionary;
use crate::object::{Dictionary, Object, ObjectId};

fn catalog_state(edit: &MutableDocument) -> Result<(ObjectId, Dictionary)> {
    let root_id = match edit.base().trailer().get(b"Root") {
        Some(Object::Reference(id)) => *id,
        _ => return Err(Error::malformed("/Root must be an indirect object")),
    };
    let catalog = edit
        .get_object(root_id)?
        .as_dict()
        .cloned()
        .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))?;
    Ok((root_id, catalog))
}

impl MutableDocument {
    /// Replace the catalog's `/Extensions` dictionary (§7.12).
    ///
    /// Each [`DeveloperExtension`](crate::DeveloperExtension) becomes one
    /// entry keyed by its developer prefix with `/BaseVersion` written as a
    /// name and `/ExtensionLevel` as an integer. Empty or duplicate developer
    /// prefixes, empty version names, negative extension levels, entries with
    /// neither field, text past the 4096-byte cap and more than 4096 entries
    /// are refused before the overlay changes. An empty slice clears the
    /// dictionary; unrelated catalog entries are preserved.
    pub fn set_developer_extensions(
        &mut self,
        extensions: &[crate::DeveloperExtension],
    ) -> Result<()> {
        if extensions.is_empty() {
            return self.clear_developer_extensions();
        }
        let dict = extensions_dictionary(extensions)?;
        let (root_id, mut catalog) = catalog_state(self)?;
        catalog.insert("Extensions", Object::Dictionary(dict));
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }

    /// Remove the catalog's `/Extensions` dictionary, if present.
    pub fn clear_developer_extensions(&mut self) -> Result<()> {
        let (root_id, mut catalog) = catalog_state(self)?;
        if catalog.remove(b"Extensions").is_some() {
            self.set_object(root_id, Object::Dictionary(catalog));
        }
        Ok(())
    }
}

//! Catalog `/Collection` authoring on [`DocumentBuilder`] (§12.3.5).

use crate::collection::Collection;
use crate::error::Result;
use crate::object::Object;

use super::DocumentBuilder;

impl DocumentBuilder {
    /// Replace the catalog's `/Collection` dictionary (§12.3.5).
    ///
    /// Writes `/View` (`D`, `T` or `H`), `/Sort` and the ordered `/Schema`
    /// field dictionaries; a collection with no view, sort or fields removes
    /// `/Collection`. Invalid values are refused before the catalog changes.
    pub fn set_collection(&mut self, collection: &Collection) -> Result<()> {
        let dict = crate::collection_write::collection_dictionary(collection)?;
        let catalog = self.catalog_dictionary_mut()?;
        match dict {
            Some(dict) => {
                catalog.insert("Collection", Object::Dictionary(dict));
            }
            None => {
                catalog.remove(b"Collection");
            }
        }
        Ok(())
    }

    /// Remove the catalog's `/Collection` dictionary.
    pub fn clear_collection(&mut self) -> Result<()> {
        self.catalog_dictionary_mut()?.remove(b"Collection");
        Ok(())
    }
}

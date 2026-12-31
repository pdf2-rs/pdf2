//! Catalog `/Collection` authoring on [`DocumentBuilder`] (§12.3.5).

use crate::collection::Collection;
use crate::collection_colors::CollectionColors;
use crate::collection_split::CollectionSplit;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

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

    /// Replace the catalog's `/Collection /Colors` dictionary (§12.3.5,
    /// Table 157), preserving other `/Collection` entries.
    ///
    /// A colors value with no color set removes `/Colors`, and an empty
    /// `/Collection` is removed too. Invalid components and a non-dictionary
    /// `/Collection` are refused before the catalog changes.
    pub fn set_collection_colors(&mut self, colors: &CollectionColors) -> Result<()> {
        let colors_dict = crate::collection_write::collection_colors_dictionary(colors)?;
        let catalog = self.catalog_dictionary_mut()?;
        let mut collection = match catalog.get(b"Collection") {
            None | Some(Object::Null) => Dictionary::new(),
            Some(Object::Dictionary(dict)) => dict.clone(),
            _ => return Err(Error::malformed("/Collection must be a dictionary")),
        };
        match colors_dict {
            Some(dict) => {
                collection.insert("Colors", Object::Dictionary(dict));
            }
            None => {
                collection.remove(b"Colors");
            }
        }
        if collection.is_empty() {
            catalog.remove(b"Collection");
        } else {
            catalog.insert("Collection", Object::Dictionary(collection));
        }
        Ok(())
    }

    /// Remove the catalog's `/Collection /Colors` dictionary.
    pub fn clear_collection_colors(&mut self) -> Result<()> {
        self.set_collection_colors(&CollectionColors::default())
    }

    /// Replace the catalog's `/Collection /Split` dictionary (§12.3.5,
    /// Table 158), preserving other `/Collection` entries.
    ///
    /// A split value with neither direction nor position set removes
    /// `/Split`, and an empty `/Collection` is removed too. Invalid values
    /// and a non-dictionary `/Collection` are refused before the catalog
    /// changes.
    pub fn set_collection_split(&mut self, split: &CollectionSplit) -> Result<()> {
        let split_dict = crate::collection_write::collection_split_dictionary(split)?;
        let catalog = self.catalog_dictionary_mut()?;
        let mut collection = match catalog.get(b"Collection") {
            None | Some(Object::Null) => Dictionary::new(),
            Some(Object::Dictionary(dict)) => dict.clone(),
            _ => return Err(Error::malformed("/Collection must be a dictionary")),
        };
        match split_dict {
            Some(dict) => {
                collection.insert("Split", Object::Dictionary(dict));
            }
            None => {
                collection.remove(b"Split");
            }
        }
        if collection.is_empty() {
            catalog.remove(b"Collection");
        } else {
            catalog.insert("Collection", Object::Dictionary(collection));
        }
        Ok(())
    }

    /// Remove the catalog's `/Collection /Split` dictionary.
    pub fn clear_collection_split(&mut self) -> Result<()> {
        self.set_collection_split(&CollectionSplit::default())
    }
}

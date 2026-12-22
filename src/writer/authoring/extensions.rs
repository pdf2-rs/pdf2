//! Catalog `/Extensions` authoring on [`DocumentBuilder`] (§7.12).

use crate::DeveloperExtension;
use crate::error::Result;
use crate::extensions::extensions_dictionary;
use crate::object::Object;

impl super::DocumentBuilder {
    /// Replace the catalog's `/Extensions` dictionary (§7.12).
    ///
    /// Each [`DeveloperExtension`] becomes one entry keyed by its developer
    /// prefix with `/BaseVersion` written as a name and `/ExtensionLevel` as
    /// an integer. Empty or duplicate developer prefixes, empty version names,
    /// negative extension levels, entries with neither field, text past the
    /// 4096-byte cap and more than 4096 entries are refused before the builder
    /// changes. An empty slice removes `/Extensions`.
    pub fn set_developer_extensions(&mut self, extensions: &[DeveloperExtension]) -> Result<()> {
        if extensions.is_empty() {
            return self.clear_developer_extensions();
        }
        let dict = extensions_dictionary(extensions)?;
        self.catalog_dictionary_mut()?
            .insert("Extensions", Object::Dictionary(dict));
        Ok(())
    }

    /// Remove the catalog's `/Extensions` dictionary, if present.
    pub fn clear_developer_extensions(&mut self) -> Result<()> {
        self.catalog_dictionary_mut()?.remove(b"Extensions");
        Ok(())
    }
}

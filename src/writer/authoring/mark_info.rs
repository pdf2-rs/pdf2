//! Catalog `/MarkInfo` authoring (§14.7.1).

use crate::error::{Error, Result};
use crate::mark_info::MarkInfo;
use crate::object::{Dictionary, Object};

use super::DocumentBuilder;

impl DocumentBuilder {
    /// Write the catalog's `/MarkInfo` dictionary (§14.7.1), preserving any
    /// unrelated entries; all-false removes the entry.
    pub fn set_mark_info(&mut self, info: &MarkInfo) -> Result<()> {
        let mut dict = match self.catalog_dictionary_mut()?.get(b"MarkInfo") {
            Some(Object::Dictionary(dict)) => dict.clone(),
            _ => Dictionary::new(),
        };
        if dict.entries().len() > 4096 {
            return Err(Error::TooMany {
                what: "/MarkInfo entries",
                limit: 4096,
            });
        }
        crate::mark_info::write_into(&mut dict, info);
        let catalog = self.catalog_dictionary_mut()?;
        if dict.entries().is_empty() {
            catalog.remove(b"MarkInfo");
        } else {
            catalog.insert("MarkInfo", Object::Dictionary(dict));
        }
        Ok(())
    }

    /// Remove the catalog's `/MarkInfo` entry.
    pub fn clear_mark_info(&mut self) -> Result<()> {
        self.catalog_dictionary_mut()?.remove(b"MarkInfo");
        Ok(())
    }
}

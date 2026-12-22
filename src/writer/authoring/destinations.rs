//! Named destinations and named-destination open actions authored on
//! [`DocumentBuilder`] (§12.3.2).

use alloc::vec::Vec;

use crate::error::{Error, Result};
use crate::named_destination_write::{NamedDestinationEntry, named_destinations_tree, text_string};
use crate::object::{Dictionary, Object, PdfString};
use crate::writer::DocumentBuilder;

impl DocumentBuilder {
    /// Replace the catalog's named destinations (§12.3.2).
    ///
    /// Writes a sorted `/Names /Dests` name tree with its flat `/Names` array
    /// and `/Limits`, and removes any legacy `/Dests` dictionary. Each entry
    /// names a zero-based page among the pages added by
    /// [`DocumentBuilder::add_page`] and a destination view; an empty slice
    /// removes named destinations. Empty or duplicate names, out-of-range
    /// pages, non-finite view values and more than 4096 entries are refused
    /// before the builder changes.
    pub fn set_named_destinations(&mut self, entries: &[NamedDestinationEntry]) -> Result<()> {
        if entries.is_empty() {
            return self.clear_named_destinations();
        }
        let page_ids: Vec<Option<_>> = self.page_object_ids()?.into_iter().map(Some).collect();
        let tree = named_destinations_tree(entries, &page_ids)?;
        let catalog = self.catalog_dictionary_mut()?;
        catalog.remove(b"Dests");
        let mut names = match catalog.get(b"Names") {
            None | Some(Object::Null) => Dictionary::new(),
            Some(Object::Dictionary(dict)) => dict.clone(),
            Some(_) => return Err(Error::malformed("the catalog /Names is not a dictionary")),
        };
        names.insert("Dests", Object::Dictionary(tree));
        catalog.insert("Names", Object::Dictionary(names));
        Ok(())
    }

    /// Remove the catalog's named destinations (§12.3.2).
    ///
    /// Removes both a legacy `/Dests` dictionary and the `/Names /Dests`
    /// tree, keeping unrelated `/Names` entries and dropping an empty
    /// `/Names` dictionary.
    pub fn clear_named_destinations(&mut self) -> Result<()> {
        let catalog = self.catalog_dictionary_mut()?;
        catalog.remove(b"Dests");
        let mut names = match catalog.get(b"Names") {
            None | Some(Object::Null) => return Ok(()),
            Some(Object::Dictionary(dict)) => dict.clone(),
            Some(_) => return Err(Error::malformed("the catalog /Names is not a dictionary")),
        };
        if names.remove(b"Dests").is_some() {
            if names.entries().is_empty() {
                catalog.remove(b"Names");
            } else {
                catalog.insert("Names", Object::Dictionary(names));
            }
        }
        Ok(())
    }

    /// Point the catalog's `/OpenAction` at an authored named destination
    /// (§12.3.2).
    ///
    /// The name is written as a text string and must appear in the builder's
    /// `/Names /Dests` tree; an unknown or oversized name is refused before
    /// the catalog changes.
    pub fn set_open_action_destination(&mut self, name: &str) -> Result<()> {
        if name.is_empty() {
            return Err(Error::malformed("a named destination must not be empty"));
        }
        let key = text_string(name)?;
        let Object::String(key) = key else {
            return Err(Error::malformed("a named destination is not text"));
        };
        if !self.has_authored_named_destination(key.as_bytes())? {
            return Err(Error::malformed("no named destination with that name"));
        }
        let mut string = PdfString::literal(Vec::new());
        string.set_text_value(name);
        self.catalog_dictionary_mut()?
            .insert("OpenAction", Object::String(string));
        Ok(())
    }

    fn has_authored_named_destination(&self, key: &[u8]) -> Result<bool> {
        let Some(Object::Dictionary(catalog)) = self.objects.get(&self.catalog) else {
            return Err(Error::malformed("the catalog object is not a dictionary"));
        };
        let Some(Object::Dictionary(names)) = catalog.get(b"Names") else {
            return Ok(false);
        };
        let Some(Object::Dictionary(tree)) = names.get(b"Dests") else {
            return Ok(false);
        };
        let Some(Object::Array(items)) = tree.get(b"Names") else {
            return Ok(false);
        };
        Ok(items.chunks(2).any(|pair| {
            matches!(pair.first(), Some(Object::String(candidate)) if candidate.as_bytes() == key)
        }))
    }
}

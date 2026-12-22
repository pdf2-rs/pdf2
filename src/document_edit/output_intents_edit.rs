//! Catalog `/OutputIntents` authoring (§14.11.2).

use alloc::vec::Vec;

use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::intents::{OutputIntentEntry, output_intent_dictionary, validate_output_intents};
use crate::object::{Dictionary, Object, ObjectId, Stream};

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
    /// Replace the catalog's `/OutputIntents` array (§14.11.2).
    ///
    /// Each [`OutputIntentEntry`] becomes one `/Type /OutputIntent`
    /// dictionary in declaration order; a supplied ICC profile is embedded as
    /// an indirect `/DestOutputProfile` stream with its `/N` component count.
    /// Empty subtypes, missing or invalid profile component counts, empty or
    /// oversized (over 16 MiB) profiles and over-long text are refused before
    /// the overlay changes. An empty slice clears the array; unrelated catalog
    /// entries are preserved.
    pub fn set_output_intents(&mut self, intents: &[OutputIntentEntry]) -> Result<()> {
        if intents.is_empty() {
            return self.clear_output_intents();
        }
        validate_output_intents(intents)?;
        let (root_id, mut catalog) = catalog_state(self)?;
        let mut items = Vec::with_capacity(intents.len());
        for entry in intents {
            let profile = match &entry.profile {
                Some(bytes) => {
                    let mut dict = Dictionary::new();
                    dict.insert("N", Object::Integer(entry.profile_components.unwrap_or(3)));
                    let id =
                        self.try_add_object(Object::Stream(Stream::new(dict, bytes.clone())))?;
                    Some(id)
                }
                None => None,
            };
            items.push(output_intent_dictionary(entry, profile));
        }
        catalog.insert("OutputIntents", Object::Array(items));
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }

    /// Remove the catalog's `/OutputIntents` array, if present.
    pub fn clear_output_intents(&mut self) -> Result<()> {
        let (root_id, mut catalog) = catalog_state(self)?;
        if catalog.remove(b"OutputIntents").is_some() {
            self.set_object(root_id, Object::Dictionary(catalog));
        }
        Ok(())
    }
}

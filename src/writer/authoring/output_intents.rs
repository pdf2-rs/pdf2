//! Catalog `/OutputIntents` authoring on [`DocumentBuilder`] (§14.11.2).

use alloc::vec::Vec;

use crate::error::Result;
use crate::intents::{OutputIntentEntry, output_intent_dictionary, validate_output_intents};
use crate::object::{Dictionary, Object, ObjectId, Stream};

impl super::DocumentBuilder {
    /// Replace the catalog's `/OutputIntents` array (§14.11.2).
    ///
    /// Each [`OutputIntentEntry`] becomes one `/Type /OutputIntent`
    /// dictionary in declaration order; a supplied ICC profile is embedded as
    /// an indirect `/DestOutputProfile` stream carrying `/N` (its component
    /// count). Empty subtypes, missing or invalid profile component counts,
    /// empty or oversized (over 16 MiB) profiles and over-long text are refused
    /// before the builder changes. An empty slice clears the array and its
    /// profile streams.
    pub fn set_output_intents(&mut self, intents: &[OutputIntentEntry]) -> Result<()> {
        if intents.is_empty() {
            return self.clear_output_intents();
        }
        validate_output_intents(intents)?;
        let mut streams = Vec::with_capacity(intents.len());
        let mut items = Vec::with_capacity(intents.len());
        for entry in intents {
            let profile = match &entry.profile {
                Some(bytes) => {
                    let mut dict = Dictionary::new();
                    dict.insert("N", Object::Integer(entry.profile_components.unwrap_or(3)));
                    let number = self.add_object(Object::Stream(Stream::new(dict, bytes.clone())));
                    streams.push(number);
                    Some(ObjectId::new(number, 0))
                }
                None => None,
            };
            items.push(output_intent_dictionary(entry, profile));
        }
        for number in self.output_intent_streams.drain(..) {
            self.objects.remove(&number);
        }
        self.output_intent_streams = streams;
        self.catalog_dictionary_mut()?
            .insert("OutputIntents", Object::Array(items));
        Ok(())
    }

    /// Remove the catalog's `/OutputIntents` array and its authored profile
    /// streams, if present.
    pub fn clear_output_intents(&mut self) -> Result<()> {
        for number in self.output_intent_streams.drain(..) {
            self.objects.remove(&number);
        }
        self.catalog_dictionary_mut()?.remove(b"OutputIntents");
        Ok(())
    }
}

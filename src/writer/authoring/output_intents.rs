//! Catalog `/OutputIntents` authoring on [`DocumentBuilder`] (§14.11.2,
//! §14.11.5).

use alloc::vec;
use alloc::vec::Vec;

use crate::error::{Error, Result};
use crate::intents::{OutputIntentEntry, output_intent_dictionary, validate_output_intents};
use crate::intents_ref_write::{
    OutputIntentProfileRefEntry, output_intent_profile_ref_dictionary,
    validate_output_intent_profile_ref,
};
use crate::object::{Dictionary, Object, ObjectId, Stream};

impl super::DocumentBuilder {
    fn write_output_intents(
        &mut self,
        intents: &[OutputIntentEntry],
        refs: &[Option<OutputIntentProfileRefEntry>],
    ) -> Result<()> {
        let mut streams = Vec::with_capacity(intents.len());
        let mut items = Vec::with_capacity(intents.len());
        for (entry, reference) in intents.iter().zip(refs) {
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
            items.push(output_intent_dictionary(entry, profile, reference.as_ref()));
        }
        for number in self.output_intent_streams.drain(..) {
            self.objects.remove(&number);
        }
        self.output_intent_streams = streams;
        self.catalog_dictionary_mut()?
            .insert("OutputIntents", Object::Array(items));
        Ok(())
    }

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
        let refs = vec![None; intents.len()];
        self.write_output_intents(intents, &refs)
    }

    /// Replace the catalog's `/OutputIntents` array and each entry's
    /// `/DestOutputProfileRef` dictionary (§14.11.2, §14.11.5 Table 402).
    ///
    /// `refs` has one slot per entry; `Some` writes a URL/profile reference
    /// dictionary and `None` leaves `/DestOutputProfileRef` absent. Entries,
    /// embedded profiles and profile references are validated before the
    /// builder changes; an empty `intents` slice with empty `refs` clears the
    /// array and its profile streams.
    pub fn set_output_intents_with_profile_refs(
        &mut self,
        intents: &[OutputIntentEntry],
        refs: &[Option<OutputIntentProfileRefEntry>],
    ) -> Result<()> {
        if intents.is_empty() {
            if !refs.is_empty() {
                return Err(Error::malformed(
                    "output intent profile references need output intents",
                ));
            }
            return self.clear_output_intents();
        }
        if refs.len() != intents.len() {
            return Err(Error::malformed(
                "one profile reference slot per output intent is required",
            ));
        }
        validate_output_intents(intents)?;
        for reference in refs.iter().flatten() {
            validate_output_intent_profile_ref(reference)?;
        }
        self.write_output_intents(intents, refs)
    }

    /// Set or replace one existing output intent's `/DestOutputProfileRef`
    /// dictionary (§14.11.5 Table 402).
    ///
    /// Every unrelated key of the output intent, including `/DestOutputProfile`
    /// when present, is preserved. Validation runs before the builder changes,
    /// and an out-of-range index or non-dictionary entry is refused.
    pub fn set_output_intent_profile_ref(
        &mut self,
        index: usize,
        reference: &OutputIntentProfileRefEntry,
    ) -> Result<()> {
        validate_output_intent_profile_ref(reference)?;
        self.write_output_intent_profile_ref(index, Some(reference))
    }

    /// Remove one existing output intent's `/DestOutputProfileRef` dictionary,
    /// preserving its unrelated keys. An absent key is a no-op; an out-of-range
    /// index or non-dictionary entry is refused.
    pub fn clear_output_intent_profile_ref(&mut self, index: usize) -> Result<()> {
        self.write_output_intent_profile_ref(index, None)
    }

    fn write_output_intent_profile_ref(
        &mut self,
        index: usize,
        reference: Option<&OutputIntentProfileRefEntry>,
    ) -> Result<()> {
        let catalog = self.catalog_dictionary_mut()?;
        let Some(value) = catalog.get_mut(b"OutputIntents") else {
            return Err(Error::malformed(
                "output intent index is past the last output intent",
            ));
        };
        let Object::Array(items) = value else {
            if matches!(value, Object::Null) {
                return Err(Error::malformed(
                    "output intent index is past the last output intent",
                ));
            }
            return Err(Error::malformed("/OutputIntents must be an array"));
        };
        let Some(item) = items.get_mut(index) else {
            return Err(Error::malformed(
                "output intent index is past the last output intent",
            ));
        };
        let Object::Dictionary(dict) = item else {
            return Err(Error::malformed(
                "an /OutputIntents entry must be a dictionary",
            ));
        };
        match reference.map(output_intent_profile_ref_dictionary) {
            Some(dictionary) => {
                dict.insert("DestOutputProfileRef", dictionary);
            }
            None => {
                dict.remove(b"DestOutputProfileRef");
            }
        }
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

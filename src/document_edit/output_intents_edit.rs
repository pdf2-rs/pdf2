//! Catalog `/OutputIntents` authoring (§14.11.2, §14.11.5).

use alloc::vec;
use alloc::vec::Vec;

use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::intents::{OutputIntentEntry, output_intent_dictionary, validate_output_intents};
use crate::intents_ref_write::{
    OutputIntentProfileRefEntry, output_intent_profile_ref_dictionary,
    validate_output_intent_profile_ref,
};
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

fn resolve_shallow(edit: &MutableDocument, value: &Object) -> Result<Object> {
    match value {
        Object::Reference(id) => edit.get_object(*id),
        other => Ok(other.clone()),
    }
}

fn intent_array(
    edit: &MutableDocument,
    catalog: &Dictionary,
) -> Result<(Option<ObjectId>, Vec<Object>)> {
    let Some(value) = catalog.get(b"OutputIntents") else {
        return Err(Error::malformed(
            "output intent index is past the last output intent",
        ));
    };
    let array_id = match value {
        Object::Reference(id) => Some(*id),
        _ => None,
    };
    let resolved = resolve_shallow(edit, value)?;
    let Object::Array(items) = resolved else {
        if matches!(resolved, Object::Null) {
            return Err(Error::malformed(
                "output intent index is past the last output intent",
            ));
        }
        return Err(Error::malformed("/OutputIntents must be an array"));
    };
    if items.len() > 4096 {
        return Err(Error::TooMany {
            what: "/OutputIntents entries",
            limit: 4096,
        });
    }
    Ok((array_id, items))
}

fn store_intent_array(
    edit: &mut MutableDocument,
    root_id: ObjectId,
    catalog: &Dictionary,
    array_id: Option<ObjectId>,
    items: Vec<Object>,
) {
    match array_id {
        Some(id) => edit.set_object(id, Object::Array(items)),
        None => {
            let mut catalog = catalog.clone();
            catalog.insert("OutputIntents", Object::Array(items));
            edit.set_object(root_id, Object::Dictionary(catalog));
        }
    }
}

pub(super) fn output_intent_items(
    edit: &mut MutableDocument,
    intents: &[OutputIntentEntry],
    refs: &[Option<OutputIntentProfileRefEntry>],
) -> Result<Vec<Object>> {
    let mut items = Vec::with_capacity(intents.len());
    for (entry, reference) in intents.iter().zip(refs) {
        let profile = match &entry.profile {
            Some(bytes) => {
                let mut dict = Dictionary::new();
                dict.insert("N", Object::Integer(entry.profile_components.unwrap_or(3)));
                let id = edit.try_add_object(Object::Stream(Stream::new(dict, bytes.clone())))?;
                Some(id)
            }
            None => None,
        };
        items.push(output_intent_dictionary(entry, profile, reference.as_ref()));
    }
    Ok(items)
}

fn write_output_intents(
    edit: &mut MutableDocument,
    intents: &[OutputIntentEntry],
    refs: &[Option<OutputIntentProfileRefEntry>],
) -> Result<()> {
    edit.atomic(|edit| {
        let (root_id, mut catalog) = catalog_state(edit)?;
        let items = output_intent_items(edit, intents, refs)?;
        catalog.insert("OutputIntents", Object::Array(items));
        edit.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    })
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
        let refs = vec![None; intents.len()];
        write_output_intents(self, intents, &refs)
    }

    /// Replace the catalog's `/OutputIntents` array and each entry's
    /// `/DestOutputProfileRef` dictionary (§14.11.2, §14.11.5 Table 402).
    ///
    /// `refs` has one slot per entry; `Some` writes a URL/profile reference
    /// dictionary and `None` leaves `/DestOutputProfileRef` absent. Entries,
    /// embedded profiles and profile references are all validated before any
    /// catalog or stream changes. An empty `intents` slice with empty `refs`
    /// clears the array.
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
        write_output_intents(self, intents, refs)
    }

    /// Set or replace one existing output intent's `/DestOutputProfileRef`
    /// dictionary (§14.11.5 Table 402).
    ///
    /// The target `/OutputIntents` entry must be a dictionary, directly in the
    /// array or through an indirect reference; every unrelated key of that
    /// output intent, including `/DestOutputProfile` when present, is
    /// preserved. Validation runs before the overlay changes, so a refusal
    /// leaves the document untouched.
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
        let (root_id, catalog) = catalog_state(self)?;
        let (array_id, mut items) = intent_array(self, &catalog)?;
        let Some(item) = items.get(index).cloned() else {
            return Err(Error::malformed(
                "output intent index is past the last output intent",
            ));
        };
        let replacement = reference.map(output_intent_profile_ref_dictionary);
        match item {
            Object::Reference(id) => {
                let mut dict = match self.get_object(id)? {
                    Object::Dictionary(dict) => dict,
                    _ => {
                        return Err(Error::malformed(
                            "an /OutputIntents entry must be a dictionary",
                        ));
                    }
                };
                match replacement {
                    Some(dictionary) => {
                        dict.insert("DestOutputProfileRef", dictionary);
                    }
                    None => {
                        if dict.remove(b"DestOutputProfileRef").is_none() {
                            return Ok(());
                        }
                    }
                }
                self.set_object(id, Object::Dictionary(dict));
            }
            Object::Dictionary(mut dict) => {
                match replacement {
                    Some(dictionary) => {
                        dict.insert("DestOutputProfileRef", dictionary);
                    }
                    None => {
                        if dict.remove(b"DestOutputProfileRef").is_none() {
                            return Ok(());
                        }
                    }
                }
                items[index] = Object::Dictionary(dict);
                store_intent_array(self, root_id, &catalog, array_id, items);
            }
            _ => {
                return Err(Error::malformed(
                    "an /OutputIntents entry must be a dictionary",
                ));
            }
        }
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

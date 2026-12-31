//! Selector rendition authoring (§13.2.3.3, Table 283).
//!
//! [`set_selector_rendition`](MutableDocument::set_selector_rendition) writes
//! a selector rendition dictionary's `/S /SR` and `/R` array while preserving
//! unrelated keys; [`clear_selector_rendition`](MutableDocument::clear_selector_rendition)
//! removes them from a selector rendition while preserving unrelated keys.

use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::selector_rendition::{MAX_RENDITION_ENTRIES, validate_selector_targets};

fn rendition_dict(object: &Object) -> Option<&Dictionary> {
    match object {
        Object::Dictionary(dict) => Some(dict),
        Object::Stream(stream) => Some(stream.dict()),
        _ => None,
    }
}

fn rendition_dict_mut(object: &mut Object) -> Option<&mut Dictionary> {
    match object {
        Object::Dictionary(dict) => Some(dict),
        Object::Stream(stream) => Some(stream.dict_mut()),
        _ => None,
    }
}

impl MutableDocument {
    /// Set a selector rendition dictionary's `/S /SR` and `/R` array
    /// (§13.2.3.3, Table 283).
    ///
    /// `rendition` must name an existing dictionary or stream dictionary;
    /// unrelated keys are preserved (including the payload of a stream
    /// dictionary). Each target must name an existing rendition dictionary
    /// whose `/S` is `/MR` or `/SR`; selector targets are validated
    /// recursively, and a target or nested selector that leads back to
    /// `rendition` is refused as a cycle. An empty target list writes an empty
    /// `/R` array. More than 4096 targets, nested traversal past the entry or
    /// depth caps, or a dictionary past 4096 entries is refused as too many
    /// before the overlay changes.
    pub fn set_selector_rendition(
        &mut self,
        rendition: ObjectId,
        targets: &[ObjectId],
    ) -> Result<()> {
        let mut object = self.get_object(rendition)?;
        if rendition_dict(&object).is_none() {
            return Err(Error::malformed("a selector rendition is not a dictionary"));
        }
        validate_selector_targets(self, rendition, targets)?;
        let dict = rendition_dict_mut(&mut object)
            .ok_or_else(|| Error::malformed("a selector rendition is not a dictionary"))?;
        dict.insert("S", Object::name("SR"));
        dict.insert(
            "R",
            Object::Array(targets.iter().map(|&id| Object::Reference(id)).collect()),
        );
        if dict.entries().len() > MAX_RENDITION_ENTRIES {
            return Err(Error::TooMany {
                what: "a rendition dictionary's entries",
                limit: MAX_RENDITION_ENTRIES,
            });
        }
        self.set_object(rendition, object);
        Ok(())
    }

    /// Clear a selector rendition dictionary's `/S /SR` and `/R` entries
    /// (§13.2.3.3, Table 283).
    ///
    /// Removes `/S` and `/R` when `/S` is the name `/SR`, preserving every
    /// unrelated key (and stream data). A dictionary whose `/S` is absent or
    /// names another rendition kind is left untouched; a missing object or a
    /// non-dictionary object at `rendition` is refused.
    pub fn clear_selector_rendition(&mut self, rendition: ObjectId) -> Result<()> {
        let mut object = self.get_object(rendition)?;
        let Some(dict) = rendition_dict(&object) else {
            return Err(Error::malformed("a selector rendition is not a dictionary"));
        };
        let is_selector = match dict.get(b"S") {
            Some(value) => matches!(
                self.resolve_shallow(Some(value))?,
                Some(Object::Name(name)) if name.as_slice() == b"SR"
            ),
            None => false,
        };
        if !is_selector {
            return Ok(());
        }
        let dict = rendition_dict_mut(&mut object)
            .ok_or_else(|| Error::malformed("a selector rendition is not a dictionary"))?;
        dict.remove(b"S");
        dict.remove(b"R");
        self.set_object(rendition, object);
        Ok(())
    }
}

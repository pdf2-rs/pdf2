//! Redact annotation `/RO` replacement appearance (§12.5.6.23, Table 195).

use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};

/// One `/Redact` annotation's `/RO` replacement appearance reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RedactReplacement {
    /// Zero-based position of the `/Redact` annotation in the page's `/Annots`
    /// array.
    pub annotation_index: usize,
    /// The indirect Form XObject stream `/RO` points at, when present.
    pub form: Option<ObjectId>,
}

impl Document {
    /// Read the `/RO` replacement appearance of every `/Redact` annotation on
    /// page `index`, in `/Annots` order.
    ///
    /// Each entry records its positional index in the page's `/Annots` array so
    /// it can be passed straight to the authoring methods. A missing or null
    /// `/RO` reads as `None`; a value that is not an indirect reference to a
    /// stream with `/Subtype /Form` is rejected as malformed.
    pub fn redact_replacements(&self, index: usize) -> Result<Vec<RedactReplacement>> {
        let page = self.page(index)?;
        let entries = self.annotation_entries(&page)?;
        let mut out = Vec::new();
        for (annotation_index, entry) in entries.into_iter().enumerate() {
            let dict = match entry {
                Object::Dictionary(dict) => dict,
                Object::Reference(id) => match self.get_object(id)? {
                    Object::Dictionary(dict) => dict,
                    _ => continue,
                },
                _ => continue,
            };
            if self.annotation_subtype(&dict)?.as_deref() != Some("Redact") {
                continue;
            }
            let form = self.replacement_form(dict.get(b"RO"))?;
            out.push(RedactReplacement {
                annotation_index,
                form,
            });
        }
        Ok(out)
    }

    /// Read the `/RO` replacement appearance object ids of every `/Redact`
    /// annotation on page `index`, in `/Annots` order.
    pub fn redact_replacement_appearances(&self, index: usize) -> Result<Vec<Option<ObjectId>>> {
        Ok(self
            .redact_replacements(index)?
            .into_iter()
            .map(|entry| entry.form)
            .collect())
    }

    fn replacement_form(&self, value: Option<&Object>) -> Result<Option<ObjectId>> {
        let Some(value) = value else {
            return Ok(None);
        };
        match value {
            Object::Null => Ok(None),
            Object::Reference(id) => match self.get_object(*id)? {
                Object::Null => Ok(None),
                Object::Stream(stream) => {
                    match self.resolve_shallow(stream.dict().get(b"Subtype"))? {
                        Some(Object::Name(name)) if name == b"Form" => Ok(Some(*id)),
                        _ => Err(Error::malformed(
                            "a Redact /RO must reference a Form XObject stream",
                        )),
                    }
                }
                _ => Err(Error::malformed(
                    "a Redact /RO must reference a Form XObject stream",
                )),
            },
            _ => Err(Error::malformed(
                "a Redact /RO must be an indirect reference",
            )),
        }
    }
}

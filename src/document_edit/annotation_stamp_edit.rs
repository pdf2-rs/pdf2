//! Stamp annotation `/Name` and `/IT` authoring (§12.5.6.12 Table 184).

use crate::annotation_stamp::STAMP_INTENTS;
use crate::document::ObjectSource;
use crate::document_edit::stamp_annotation::validate_stamp_name;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::Object;

fn require_stamp(edit: &MutableDocument, index: usize, annotation_index: usize) -> Result<()> {
    let (_, page_dict) = edit.editable_page(index)?;
    let items = edit.page_annotations(&page_dict)?;
    let entry = items.get(annotation_index).cloned();
    let dict = match entry {
        Some(Object::Reference(id)) => edit.get_object(id)?.as_dict().cloned(),
        Some(Object::Dictionary(dict)) => Some(dict),
        _ => None,
    };
    let subtype = match dict.as_ref().and_then(|dict| dict.get(b"Subtype")).cloned() {
        Some(value) => ObjectSource::resolve(edit, Some(&value))?,
        None => None,
    };
    if subtype
        .and_then(|value| value.as_name().map(|name| name.to_vec()))
        .as_deref()
        != Some(&b"Stamp"[..])
    {
        return Err(Error::malformed(
            "the selected annotation is not a Stamp annotation",
        ));
    }
    Ok(())
}

impl MutableDocument {
    /// Set or clear one `/Stamp` annotation's `/Name` stamp name
    /// (§12.5.6.12 Table 184).
    ///
    /// The name must be non-empty, at most 64 bytes and free of control
    /// characters, matching [`Self::add_stamp_annotation`]; `None` removes
    /// `/Name`. Validation and the `/Stamp` subtype check happen before the
    /// annotation changes, and unrelated keys are preserved.
    pub fn set_page_annotation_stamp_name(
        &mut self,
        index: usize,
        annotation_index: usize,
        name: Option<&str>,
    ) -> Result<()> {
        if let Some(name) = name {
            validate_stamp_name(name)?;
        }
        require_stamp(self, index, annotation_index)?;
        self.update_annotation(index, annotation_index, |dict| match name {
            Some(name) => {
                dict.insert("Name", Object::name(name));
            }
            None => {
                dict.remove(b"Name");
            }
        })
    }

    /// Set or clear one `/Stamp` annotation's `/IT` intent
    /// (§12.5.6.12 Table 184).
    ///
    /// The intent must be one of [`STAMP_INTENTS`] (`Stamp`, `StampSnapshot`
    /// or `StampImage`); `None` removes `/IT`. Validation and the `/Stamp`
    /// subtype check happen before the annotation changes, and unrelated keys
    /// are preserved.
    pub fn set_page_annotation_stamp_intent(
        &mut self,
        index: usize,
        annotation_index: usize,
        intent: Option<&str>,
    ) -> Result<()> {
        if let Some(intent) = intent
            && !STAMP_INTENTS.contains(&intent)
        {
            return Err(Error::malformed(
                "a Stamp annotation /IT must be Stamp, StampSnapshot or StampImage",
            ));
        }
        require_stamp(self, index, annotation_index)?;
        self.update_annotation(index, annotation_index, |dict| match intent {
            Some(intent) => {
                dict.insert("IT", Object::name(intent));
            }
            None => {
                dict.remove(b"IT");
            }
        })
    }
}

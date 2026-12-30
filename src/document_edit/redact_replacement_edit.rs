//! Redact annotation `/RO` replacement appearance authoring (§12.5.6.23,
//! Table 195).

use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};

impl MutableDocument {
    /// Set or remove one `/Redact` annotation's `/RO` replacement appearance.
    ///
    /// The target entry at `annotation_index` in the page's `/Annots` array
    /// must be a `/Redact` annotation. When `form` is `Some`, the given object
    /// must already exist and be a stream whose `/Subtype` is `/Form`; `/RO`
    /// is then written as an indirect reference to it. When `form` is `None`,
    /// `/RO` is removed. Validation happens before mutation and the
    /// annotation's other keys, including `/OverlayText` and `/AP`, are
    /// preserved.
    pub fn set_page_annotation_redact_replacement(
        &mut self,
        index: usize,
        annotation_index: usize,
        form: Option<ObjectId>,
    ) -> Result<()> {
        require_redact_annotation(self, index, annotation_index)?;
        if let Some(id) = form {
            validate_form(self, id)?;
        }
        self.update_annotation(index, annotation_index, |dict| match form {
            Some(id) => {
                dict.insert("RO", Object::Reference(id));
            }
            None => {
                dict.remove(b"RO");
            }
        })
    }

    /// Clear one `/Redact` annotation's `/RO` replacement appearance.
    ///
    /// Refuses an out-of-range page or annotation and a non-`/Redact` target,
    /// rolling the overlay back on refusal.
    pub fn clear_page_annotation_redact_replacement(
        &mut self,
        index: usize,
        annotation_index: usize,
    ) -> Result<()> {
        self.set_page_annotation_redact_replacement(index, annotation_index, None)
    }
}

fn require_redact_annotation(
    edit: &MutableDocument,
    index: usize,
    annotation_index: usize,
) -> Result<()> {
    let (_, page_dict) = edit.editable_page(index)?;
    let entries = edit.page_annotations(&page_dict)?;
    let entry = entries
        .get(annotation_index)
        .ok_or_else(|| Error::malformed("annotation index is past the last annotation"))?;
    let dict = match entry {
        Object::Reference(id) => edit.get_object(*id)?.as_dict().cloned(),
        Object::Dictionary(dict) => Some(dict.clone()),
        _ => None,
    }
    .ok_or_else(|| Error::malformed("annotation is not a dictionary"))?;
    let subtype = match dict.get(b"Subtype") {
        Some(value) => ObjectSource::resolve_shallow(edit, Some(value))?,
        None => None,
    };
    if subtype
        .and_then(|value| value.as_name().map(|name| name.to_vec()))
        .as_deref()
        != Some(&b"Redact"[..])
    {
        return Err(Error::malformed(
            "the selected annotation is not a Redact annotation",
        ));
    }
    Ok(())
}

fn validate_form(edit: &MutableDocument, id: ObjectId) -> Result<()> {
    let Object::Stream(stream) = edit.get_object(id)? else {
        return Err(Error::malformed(
            "a Redact /RO must reference a Form XObject stream",
        ));
    };
    match ObjectSource::resolve_shallow(edit, stream.dict().get(b"Subtype"))? {
        Some(Object::Name(name)) if name == b"Form" => Ok(()),
        _ => Err(Error::malformed(
            "a Redact /RO must reference a Form XObject stream",
        )),
    }
}

//! Public `MutableDocument` annotation `/AF` authoring methods (§14.13,
//! Table 166).

use super::attachment_edit::{
    MAX_ATTACHMENTS, af_entry_name, attach_entry, resolve_top, validate_description, validate_name,
    validate_relationship,
};
use crate::associated_files;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use alloc::vec::Vec;

/// Resolve one annotation dictionary and check it is an annotation.
fn annotation_dictionary(
    edit: &MutableDocument,
    page_index: usize,
    annotation_index: usize,
) -> Result<Dictionary> {
    let (_, page_dict) = edit.editable_page(page_index)?;
    let entries = edit.page_annotations(&page_dict)?;
    let entry = entries
        .get(annotation_index)
        .ok_or_else(|| Error::malformed("annotation index is past the last annotation"))?;
    let dict = match entry {
        Object::Reference(id) => edit
            .get_object(*id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("annotation is not a dictionary"))?,
        Object::Dictionary(dict) => dict.clone(),
        _ => return Err(Error::malformed("annotation is not a dictionary")),
    };
    let Some(subtype) = dict.get(b"Subtype") else {
        return Err(Error::malformed("annotation has no /Subtype name"));
    };
    match resolve_top(edit, subtype)? {
        Object::Name(_) => Ok(dict),
        _ => Err(Error::malformed("annotation has no /Subtype name")),
    }
}

/// Read an annotation's `/AF` entries, accepting an array or a name tree.
fn annotation_af_items(edit: &MutableDocument, dict: &Dictionary) -> Result<Vec<Object>> {
    let Some(value) = dict.get(b"AF") else {
        return Ok(Vec::new());
    };
    associated_files::af_items(edit, value, true)
}

/// Write an annotation's `/AF` array, pruning the key when `items` is empty.
fn write_annotation_af(
    edit: &mut MutableDocument,
    page_index: usize,
    annotation_index: usize,
    items: Vec<Object>,
) -> Result<()> {
    edit.update_annotation(page_index, annotation_index, move |dict| {
        if items.is_empty() {
            dict.remove(b"AF");
        } else {
            dict.insert("AF", Object::Array(items));
        }
    })
}

impl MutableDocument {
    /// Attach a new embedded file and associate it with one annotation through
    /// the annotation's `/AF` array (§14.13, Table 166).
    ///
    /// The file is added to the catalog `/Names /EmbeddedFiles` tree as well,
    /// so `embedded_files`, `attachments` and the annotation's associated
    /// files all see it. `description` becomes `/Desc` and `relationship`
    /// becomes `/AFRelationship` when present. `annotation_index` is the
    /// zero-based position in the page's `/Annots` array. An existing `/AF`
    /// array or name tree is rewritten as an array with its unrelated entries
    /// preserved, and the annotation's other keys are untouched.
    ///
    /// Refuses an out-of-range page or annotation, a direct page, an entry
    /// without a `/Subtype` name, an `/AF` entry cap, a malformed `/AF` or
    /// name tree, a name already used in the name tree or on the annotation,
    /// and invalid metadata; every refusal rolls the overlay back.
    pub fn attach_file_to_annotation(
        &mut self,
        page_index: usize,
        annotation_index: usize,
        name: &str,
        data: &[u8],
        description: Option<&str>,
        relationship: Option<&str>,
    ) -> Result<ObjectId> {
        validate_name(name)?;
        validate_description(description)?;
        validate_relationship(relationship)?;
        self.atomic(|edit| {
            let dict = annotation_dictionary(edit, page_index, annotation_index)?;
            let mut items = annotation_af_items(edit, &dict)?;
            if items.len() >= MAX_ATTACHMENTS {
                return Err(Error::TooMany {
                    what: "/AF entries",
                    limit: MAX_ATTACHMENTS,
                });
            }
            for item in &items {
                if af_entry_name(edit, item)?.as_deref() == Some(name) {
                    return Err(Error::malformed(
                        "an associated file with that name already exists on the annotation",
                    ));
                }
            }
            let spec_id = attach_entry(edit, name, data, description, relationship)?;
            items.push(Object::Reference(spec_id));
            write_annotation_af(edit, page_index, annotation_index, items)?;
            Ok(spec_id)
        })
    }

    /// Remove an annotation's association with the file named `name` from its
    /// `/AF` array or name tree (§14.13, Table 166).
    ///
    /// The embedded file itself (its `/EmbeddedFiles` entry and stream) stays;
    /// use [`MutableDocument::remove_attachment`] to remove it as well. An
    /// empty `/AF` array is pruned and the annotation's other keys are
    /// preserved. `annotation_index` is the zero-based position in the page's
    /// `/Annots` array.
    ///
    /// Refuses an out-of-range page or annotation, a direct page, an entry
    /// without a `/Subtype` name, a malformed `/AF` or name tree, and a name
    /// that is not associated with the annotation.
    pub fn remove_annotation_attachment(
        &mut self,
        page_index: usize,
        annotation_index: usize,
        name: &str,
    ) -> Result<()> {
        validate_name(name)?;
        self.atomic(|edit| {
            let dict = annotation_dictionary(edit, page_index, annotation_index)?;
            if dict.get(b"AF").is_none() {
                return Err(Error::malformed("no annotation association with that name"));
            }
            let items = annotation_af_items(edit, &dict)?;
            let before = items.len();
            let mut kept: Vec<Object> = Vec::with_capacity(before);
            for item in items {
                if af_entry_name(edit, &item)?.as_deref() == Some(name) {
                    continue;
                }
                kept.push(item);
            }
            if kept.len() == before {
                return Err(Error::malformed("no annotation association with that name"));
            }
            write_annotation_af(edit, page_index, annotation_index, kept)
        })
    }
}

//! Movie action authoring on `/Link` annotations (§12.4, §12.6.4.16).

use crate::action_detail::MAX_ACTION_ENTRIES;
use crate::action_movie::{MovieAction, validate_operation};
use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use alloc::vec::Vec;

fn resolved_name(edit: &MutableDocument, value: &Object) -> Result<Option<Vec<u8>>> {
    match value {
        Object::Name(name) => Ok(Some(name.clone())),
        Object::Reference(id) => match edit.get_object(*id)? {
            Object::Name(name) => Ok(Some(name)),
            Object::Null => Ok(None),
            _ => Err(Error::malformed("a name reference is not a name")),
        },
        Object::Null => Ok(None),
        _ => Err(Error::malformed("a name entry is not a name")),
    }
}

fn validate_movie_target(edit: &MutableDocument, id: ObjectId) -> Result<()> {
    let object = edit
        .get_object(id)
        .map_err(|_| Error::malformed("a /Movie action /Annotation does not resolve"))?;
    let Object::Dictionary(dict) = object else {
        return Err(Error::malformed(
            "a /Movie action /Annotation must resolve to an annotation dictionary",
        ));
    };
    if dict.entries().len() > MAX_ACTION_ENTRIES {
        return Err(Error::TooMany {
            what: "a /Movie annotation dictionary's entries",
            limit: MAX_ACTION_ENTRIES,
        });
    }
    match dict.get(b"Subtype") {
        Some(value) => match resolved_name(edit, value)? {
            Some(name) if name == b"Movie" => Ok(()),
            Some(_) => Err(Error::malformed(
                "a /Movie action /Annotation must be a /Movie annotation",
            )),
            None => Err(Error::malformed("a /Movie annotation has no /Subtype")),
        },
        None => Err(Error::malformed("a /Movie annotation has no /Subtype")),
    }
}

fn movie_action_dictionary(edit: &MutableDocument, dict: &Dictionary) -> Result<Dictionary> {
    match dict.get(b"A") {
        Some(value) => match edit.resolve(Some(value))? {
            Some(Object::Dictionary(existing)) => {
                if existing.entries().len() > MAX_ACTION_ENTRIES {
                    return Err(Error::TooMany {
                        what: "a /Movie action dictionary's entries",
                        limit: MAX_ACTION_ENTRIES,
                    });
                }
                Ok(existing)
            }
            _ => Ok(Dictionary::new()),
        },
        None => Ok(Dictionary::new()),
    }
}

impl MutableDocument {
    /// Set or clear one `/Link` annotation's `/A` action as a `/Movie` action
    /// (§12.6.4.16 Table 202).
    ///
    /// `action` names the target movie annotation and an optional operation.
    /// The target must be an indirect reference resolving to an annotation
    /// dictionary with `/Subtype /Movie`, and the operation must be one of
    /// [`crate::MOVIE_OPERATIONS`]; validation happens before any annotation
    /// changes. Setting writes `/S /Movie`, `/Annotation` and `/Operation`
    /// (removing `/Operation` when absent) into the existing `/A` dictionary,
    /// preserving unrelated action and annotation keys. `None` removes the
    /// `/A` entry. The annotation must be a `/Link`.
    pub fn set_page_annotation_movie_action(
        &mut self,
        index: usize,
        annotation_index: usize,
        action: Option<&MovieAction>,
    ) -> Result<()> {
        if let Some(action) = action {
            validate_operation(action.operation.as_deref())?;
            validate_movie_target(self, action.annotation)?;
        }
        let (page_id, mut page_dict) = self.editable_page(index)?;
        let mut items = self.page_annotations(&page_dict)?;
        if annotation_index >= items.len() {
            return Err(Error::malformed(
                "annotation index is past the last annotation",
            ));
        }
        let (id, mut dict) = match items[annotation_index].clone() {
            Object::Reference(id) => {
                let dict = self
                    .get_object(id)?
                    .as_dict()
                    .cloned()
                    .ok_or_else(|| Error::malformed("annotation is not a dictionary"))?;
                (Some(id), dict)
            }
            Object::Dictionary(dict) => (None, dict),
            _ => return Err(Error::malformed("annotation is not a dictionary")),
        };
        let subtype = match dict.get(b"Subtype") {
            Some(value) => resolved_name(self, value)?,
            None => None,
        };
        if subtype.as_deref() != Some(b"Link".as_slice()) {
            return Err(Error::malformed("the annotation is not a /Link annotation"));
        }
        match action {
            None => {
                dict.remove(b"A");
            }
            Some(action) => {
                let mut action_dict = movie_action_dictionary(self, &dict)?;
                action_dict.insert("S", Object::name("Movie"));
                action_dict.insert("Annotation", Object::Reference(action.annotation));
                match &action.operation {
                    Some(operation) => {
                        action_dict.insert("Operation", Object::name(operation.as_str()));
                    }
                    None => {
                        action_dict.remove(b"Operation");
                    }
                }
                if action_dict.entries().len() > MAX_ACTION_ENTRIES {
                    return Err(Error::TooMany {
                        what: "a /Movie action dictionary's entries",
                        limit: MAX_ACTION_ENTRIES,
                    });
                }
                dict.insert("A", Object::Dictionary(action_dict));
            }
        }
        match id {
            Some(id) => self.set_object(id, Object::Dictionary(dict)),
            None => {
                items[annotation_index] = Object::Dictionary(dict);
                page_dict.insert("Annots", Object::Array(items));
                self.set_object(page_id, Object::Dictionary(page_dict));
            }
        }
        Ok(())
    }
}

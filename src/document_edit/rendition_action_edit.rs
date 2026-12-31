//! `/Rendition` action authoring on `/Link` annotations (§12.6.4.13,
//! Table 211).

use super::link_action_edit::link_annotation_index;
use crate::action_detail::MAX_ACTION_ENTRIES;
use crate::action_rendition::{RenditionAction, validate_rendition_action};
use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

fn is_rendition_action(edit: &MutableDocument, dict: &Dictionary) -> Result<bool> {
    let Some(value) = dict.get(b"S") else {
        return Ok(false);
    };
    Ok(matches!(
        edit.resolve(Some(value))?,
        Some(Object::Name(name)) if name.as_slice() == b"Rendition"
    ))
}

impl MutableDocument {
    /// Set or clear one `/Link` annotation's `/Rendition` action
    /// (§12.6.4.13, Table 211).
    ///
    /// The annotation must be a `/Link`; other annotations and an out-of-range
    /// index are refused. `Some` validates that `/R` references a rendition
    /// dictionary (a dictionary with `/S` set to `/MR` or `/SR`), that `/AN`
    /// when present references an annotation whose `/Subtype` is `/Screen`
    /// when stated, and that `/OP` when present lies in `0..=4`, before the
    /// annotation changes. The action dictionary is written with `/S
    /// /Rendition`, `/R`, and the optional `/AN` and `/OP`; unrelated keys of
    /// the annotation and of an existing `/A` dictionary are preserved.
    /// A write that would push the action dictionary past the 4096-entry
    /// action cap is refused as too many before the annotation changes.
    /// `None` removes the `/Rendition` entries from a rendition action,
    /// removing `/A` when nothing else remains; an action of another kind is
    /// left untouched.
    pub fn set_page_annotation_rendition_action(
        &mut self,
        index: usize,
        annotation_index: usize,
        action: Option<&RenditionAction>,
    ) -> Result<()> {
        if let Some(action) = action {
            validate_rendition_action(self, action)?;
        }
        let (page_id, mut page_dict, mut items) =
            link_annotation_index(self, index, annotation_index)?;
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
        match action {
            Some(action) => {
                let mut action_dict = match dict.get(b"A") {
                    Some(value) => match self.resolve(Some(value))? {
                        Some(Object::Dictionary(action_dict)) => action_dict,
                        None | Some(Object::Null) => Dictionary::new(),
                        Some(_) => {
                            return Err(Error::malformed("annotation /A must be a dictionary"));
                        }
                    },
                    None => Dictionary::new(),
                };
                for key in [b"S".as_slice(), b"R", b"AN", b"OP"] {
                    action_dict.remove(key);
                }
                action_dict.insert("S", Object::name("Rendition"));
                action_dict.insert("R", Object::Reference(action.rendition));
                if let Some(annotation) = action.annotation {
                    action_dict.insert("AN", Object::Reference(annotation));
                }
                if let Some(operation) = action.operation {
                    action_dict.insert("OP", Object::Integer(operation));
                }
                if action_dict.entries().len() > MAX_ACTION_ENTRIES {
                    return Err(Error::TooMany {
                        what: "a /Rendition action dictionary's entries",
                        limit: MAX_ACTION_ENTRIES,
                    });
                }
                dict.insert("A", Object::Dictionary(action_dict));
            }
            None => {
                if let Some(value) = dict.get(b"A").cloned()
                    && let Some(Object::Dictionary(mut action_dict)) = self.resolve(Some(&value))?
                    && is_rendition_action(self, &action_dict)?
                {
                    for key in [b"S".as_slice(), b"R", b"AN", b"OP"] {
                        action_dict.remove(key);
                    }
                    if action_dict.entries().is_empty() {
                        dict.remove(b"A");
                    } else {
                        dict.insert("A", Object::Dictionary(action_dict));
                    }
                }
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

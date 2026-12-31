//! `/URI` action authoring on `/Link` annotations (§12.6.4.8 Table 210).

use crate::action_detail::MAX_ACTION_ENTRIES;
use crate::action_uri::{UriActionDetail, validate_uri};
use crate::action_write::checked_text;
use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};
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

fn uri_action_dictionary(edit: &MutableDocument, dict: &Dictionary) -> Result<Dictionary> {
    match dict.get(b"A") {
        Some(value) => match edit.resolve(Some(value))? {
            Some(Object::Dictionary(existing)) => {
                if existing.entries().len() > MAX_ACTION_ENTRIES {
                    return Err(Error::TooMany {
                        what: "a /URI action dictionary's entries",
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
    /// Set or clear one `/Link` annotation's `/A` action as a `/URI` action
    /// (§12.6.4.8 Table 210).
    ///
    /// `action` names the target URI and optional `/IsMap` flag; the URI must
    /// be non-empty, within the text cap and free of control characters, and
    /// validation happens before any annotation changes. Setting writes
    /// `/S /URI`, `/URI` and, when `is_map` is `true`, `/IsMap true`; a false
    /// flag removes any older `/IsMap` entry. Existing `/A` keys such as
    /// `/Next` are preserved, as are unrelated annotation keys. `None` removes
    /// `/A`. The annotation must be a `/Link`.
    pub fn set_page_annotation_uri_action(
        &mut self,
        index: usize,
        annotation_index: usize,
        action: Option<&UriActionDetail>,
    ) -> Result<()> {
        if let Some(action) = action {
            validate_uri(&action.uri)?;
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
                let mut action_dict = uri_action_dictionary(self, &dict)?;
                action_dict.insert("S", Object::name("URI"));
                action_dict.insert("URI", checked_text(&action.uri)?);
                if action.is_map {
                    action_dict.insert("IsMap", Object::Boolean(true));
                } else {
                    action_dict.remove(b"IsMap");
                }
                if action_dict.entries().len() > MAX_ACTION_ENTRIES {
                    return Err(Error::TooMany {
                        what: "a /URI action dictionary's entries",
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

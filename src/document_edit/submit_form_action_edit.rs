//! `/SubmitForm` action authoring on `/Link` annotations (§12.7.6.2).

use alloc::string::String;
use alloc::vec::Vec;

use crate::action_detail::SUBMIT_FORM_FLAG_MASK;
use crate::action_detail_write::MAX_ACTION_FIELDS;
use crate::action_submit_form::{SubmitFormAction, validate_submit_form_charset};
use crate::document_edit::link_action_edit::link_annotation_index;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, PdfString};

fn checked_text(text: &str) -> Result<Object> {
    crate::caps::check_text(text)?;
    let mut string = PdfString::literal(Vec::new());
    string.set_text_value(text);
    Ok(Object::String(string))
}

fn field_list(fields: &[String]) -> Result<Object> {
    if fields.len() > MAX_ACTION_FIELDS {
        return Err(Error::TooMany {
            what: "an action's /Fields entries",
            limit: MAX_ACTION_FIELDS,
        });
    }
    let mut items = Vec::with_capacity(fields.len());
    for field in fields {
        items.push(checked_text(field)?);
    }
    Ok(Object::Array(items))
}

struct ValidatedEntries {
    file: Object,
    fields: Option<Object>,
    flags: Option<Object>,
    charset: Option<Object>,
}

fn validated_values(action: &SubmitFormAction) -> Result<ValidatedEntries> {
    if action.flags & !SUBMIT_FORM_FLAG_MASK != 0 {
        return Err(Error::malformed(
            "a /SubmitForm action has reserved flag bits set",
        ));
    }
    if action.file.is_empty() {
        return Err(Error::malformed("a /SubmitForm action needs a URL"));
    }
    let file = checked_text(&action.file)?;
    let fields = if action.fields.is_empty() {
        None
    } else {
        Some(field_list(&action.fields)?)
    };
    let flags = if action.flags == 0 {
        None
    } else {
        Some(Object::Integer(i64::from(action.flags)))
    };
    let charset = match &action.charset {
        Some(charset) => {
            validate_submit_form_charset(charset)?;
            Some(checked_text(charset)?)
        }
        None => None,
    };
    Ok(ValidatedEntries {
        file,
        fields,
        flags,
        charset,
    })
}

impl MutableDocument {
    /// Set or clear one `/Link` annotation's `/A` action as a `/SubmitForm`
    /// action with its optional `/CharSet` entry (§12.7.6.2, Table 239).
    ///
    /// With `Some(action)`, the annotation's existing `/A` dictionary is
    /// updated in place when present, preserving `/Next` and unrelated
    /// annotation and action keys, and the SubmitForm `/F`, `/Fields`,
    /// `/Flags` and `/CharSet` entries are written; an empty `/Fields`, zero
    /// `/Flags` or absent `/CharSet` removes that entry. With `None`, the
    /// annotation's `/A` entry is removed while unrelated annotation keys are
    /// preserved. The annotation must be a `/Link`. Validation happens before
    /// the annotation changes, so a reserved flag bit, an empty URL, an empty,
    /// non-ASCII or overlong `/CharSet`, too many `/Fields` entries or a
    /// non-`/Link` annotation leaves the document unchanged.
    pub fn set_page_annotation_submit_form_action(
        &mut self,
        index: usize,
        annotation_index: usize,
        action: Option<&SubmitFormAction>,
    ) -> Result<()> {
        let values = match action {
            Some(action) => Some(validated_values(action)?),
            None => None,
        };
        let (page_id, mut page_dict, mut items) =
            link_annotation_index(self, index, annotation_index)?;
        let (annot_id, mut annot, inline) = match items[annotation_index].clone() {
            Object::Reference(id) => {
                let dict = self
                    .get_object(id)?
                    .as_dict()
                    .cloned()
                    .ok_or_else(|| Error::malformed("annotation is not a dictionary"))?;
                (Some(id), dict, false)
            }
            Object::Dictionary(dict) => (None, dict, true),
            _ => return Err(Error::malformed("annotation is not a dictionary")),
        };
        match values {
            None => {
                annot.remove(b"A");
            }
            Some(ValidatedEntries {
                file,
                fields,
                flags,
                charset,
            }) => {
                let (action_target, mut action_dict) = match annot.get(b"A") {
                    Some(Object::Reference(id)) => {
                        let existing = self.get_object(*id)?;
                        let dict = existing.as_dict().cloned().unwrap_or_default();
                        (Some(*id), dict)
                    }
                    Some(Object::Dictionary(dict)) => (None, dict.clone()),
                    _ => (None, Dictionary::new()),
                };
                action_dict.insert("S", Object::name("SubmitForm"));
                action_dict.insert("F", file);
                match fields {
                    Some(fields) => {
                        action_dict.insert("Fields", fields);
                    }
                    None => {
                        action_dict.remove(b"Fields");
                    }
                }
                match flags {
                    Some(flags) => {
                        action_dict.insert("Flags", flags);
                    }
                    None => {
                        action_dict.remove(b"Flags");
                    }
                }
                match charset {
                    Some(charset) => {
                        action_dict.insert("CharSet", charset);
                    }
                    None => {
                        action_dict.remove(b"CharSet");
                    }
                }
                match action_target {
                    Some(id) => {
                        self.set_object(id, Object::Dictionary(action_dict));
                    }
                    None => {
                        annot.insert("A", Object::Dictionary(action_dict));
                    }
                }
            }
        }
        if inline {
            items[annotation_index] = Object::Dictionary(annot);
            page_dict.insert("Annots", Object::Array(items));
            self.set_object(page_id, Object::Dictionary(page_dict));
        } else if let Some(id) = annot_id {
            self.set_object(id, Object::Dictionary(annot));
        }
        Ok(())
    }
}

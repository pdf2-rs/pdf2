//! `/Launch` action `/Unix` compatibility entry authoring on `/Link`
//! annotations (§12.4, §12.6.4.6 Table 207).

use crate::action_detail::MAX_ACTION_ENTRIES;
use crate::action_launch_unix::{LaunchUnixDetail, check_unix_bounds};
use crate::document::ObjectSource;
use crate::document_edit::link_action_edit::link_annotation_index;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

fn validate_unix_detail(detail: &LaunchUnixDetail) -> Result<()> {
    match &detail.value {
        Object::Null => Err(Error::malformed("a /Launch action /Unix must not be null")),
        Object::Stream(_) => Err(Error::malformed(
            "a /Launch action /Unix must not be a stream",
        )),
        value => check_unix_bounds(value),
    }
}

fn launch_action_dictionary(edit: &MutableDocument, dict: &Dictionary) -> Result<Dictionary> {
    match dict.get(b"A") {
        Some(value) => match edit.resolve(Some(value))? {
            Some(Object::Dictionary(existing)) => Ok(existing),
            _ => Ok(Dictionary::new()),
        },
        None => Ok(Dictionary::new()),
    }
}

impl MutableDocument {
    /// Set or clear one `/Link` annotation's `/Launch` action `/Unix`
    /// compatibility entry (§12.6.4.6, Table 207).
    ///
    /// `Some` writes `/S /Launch` and the opaque `/Unix` value into the
    /// existing `/A` dictionary, preserving `/F`, `/NewWindow`, `/Next`,
    /// unrelated action keys and annotation keys. Because PDF 2.0 leaves the
    /// `/Unix` type undefined, the value is written verbatim; it must not be
    /// null or a stream, and a dictionary or array is capped at the action
    /// entry limit. `None` removes only `/Unix` while preserving the action and
    /// annotation. Validation happens before any annotation changes.
    pub fn set_page_annotation_launch_unix_detail(
        &mut self,
        index: usize,
        annotation_index: usize,
        detail: Option<&LaunchUnixDetail>,
    ) -> Result<()> {
        if let Some(detail) = detail {
            validate_unix_detail(detail)?;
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
        match detail {
            Some(detail) => {
                let mut action_dict = launch_action_dictionary(self, &dict)?;
                action_dict.insert("S", Object::name("Launch"));
                action_dict.insert("Unix", detail.value.clone());
                if action_dict.entries().len() > MAX_ACTION_ENTRIES {
                    return Err(Error::TooMany {
                        what: "a /Launch action dictionary's entries",
                        limit: MAX_ACTION_ENTRIES,
                    });
                }
                dict.insert("A", Object::Dictionary(action_dict));
            }
            None => {
                let mut action_dict = match self.resolve(dict.get(b"A"))? {
                    Some(Object::Dictionary(existing)) => existing,
                    _ => return Ok(()),
                };
                if action_dict.remove(b"Unix").is_none() {
                    return Ok(());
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

//! `/Trans` transition action authoring on `/Link` annotations (§12.6.4.15,
//! Table 219).

use super::link_action_edit::link_annotation_index;
use crate::action_detail::MAX_ACTION_ENTRIES;
use crate::action_transition::{TransitionAction, is_transition_action, transition_action_object};
use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::Object;

impl MutableDocument {
    /// Set or clear one `/Link` annotation's `/Trans` transition action
    /// (§12.6.4.15, Table 219).
    ///
    /// The annotation must be a `/Link`; other annotations and an out-of-range
    /// index are refused. With `Some(action)` the optional transition entries
    /// are validated before the annotation changes and `/S /Trans` plus the
    /// required `/Trans` transition dictionary are written into the existing
    /// `/A` action dictionary, preserving unrelated action and annotation
    /// keys. With `None`, a `/Trans` action's `/S` and `/Trans` entries are
    /// removed (and `/A` itself when nothing else remains); an action of
    /// another kind is left untouched.
    pub fn set_page_annotation_transition_action(
        &mut self,
        index: usize,
        annotation_index: usize,
        action: Option<&TransitionAction>,
    ) -> Result<()> {
        if let Some(action) = action {
            crate::action_transition::validate_transition_action(action)?;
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
        let mut action_dict = match dict.get(b"A").cloned() {
            None => None,
            Some(value) => match ObjectSource::resolve_shallow(self, Some(&value))? {
                None | Some(Object::Null) => None,
                Some(Object::Dictionary(current)) => Some(current),
                Some(_) => {
                    return Err(Error::malformed("annotation /A must be a dictionary"));
                }
            },
        };
        match action {
            Some(action) => {
                let value = transition_action_object(action)?;
                let Object::Dictionary(new_action) = value else {
                    return Err(Error::malformed("a /Trans action is not a dictionary"));
                };
                let Some(trans) = new_action.get(b"Trans").cloned() else {
                    return Err(Error::malformed(
                        "a /Trans action needs a /Trans dictionary",
                    ));
                };
                let mut action_dict = action_dict.unwrap_or_default();
                action_dict.insert("S", Object::name("Trans"));
                action_dict.insert("Trans", trans);
                if action_dict.entries().len() > MAX_ACTION_ENTRIES {
                    return Err(Error::TooMany {
                        what: "a /Trans action dictionary's entries",
                        limit: MAX_ACTION_ENTRIES,
                    });
                }
                dict.insert("A", Object::Dictionary(action_dict));
            }
            None => {
                if let Some(current) = action_dict.take()
                    && is_transition_action(self, &current)?
                {
                    let mut current = current;
                    current.remove(b"S");
                    current.remove(b"Trans");
                    if current.entries().is_empty() {
                        dict.remove(b"A");
                    } else {
                        dict.insert("A", Object::Dictionary(current));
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

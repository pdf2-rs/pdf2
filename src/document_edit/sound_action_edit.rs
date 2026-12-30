//! `/Sound` action authoring on `/Link` annotations (§12.6.4.14 Table 212).

use crate::action_sound::{SoundAction, is_sound_action, validate_sound_stream};
use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

impl MutableDocument {
    /// Set or clear one `/Link` annotation's `/Sound` action (§12.6.4.14).
    ///
    /// `Some` validates the action before changing anything: the sound
    /// reference must resolve to a `/Sound` stream with `/Type /Sound` and
    /// valid `/R`, `/C` and `/B`, and `/Volume` must be finite and within
    /// `-1.0..=1.0`. The `/A` entry is then replaced with a `/Sound` action
    /// dictionary, preserving every other annotation key.
    ///
    /// `None` removes `/A` only when it is absent, null or a `/Sound` action;
    /// an annotation carrying any other action is refused so its action is not
    /// silently discarded. Other keys are preserved.
    pub fn set_page_annotation_sound_action(
        &mut self,
        index: usize,
        annotation_index: usize,
        action: Option<&SoundAction>,
    ) -> Result<()> {
        let (_, page_dict) = self.editable_page(index)?;
        let items = self.page_annotations(&page_dict)?;
        if annotation_index >= items.len() {
            return Err(Error::malformed(
                "annotation index is past the last annotation",
            ));
        }
        let annotation = match &items[annotation_index] {
            Object::Reference(id) => self.get_object(*id)?,
            value => value.clone(),
        };
        let Some(dict) = annotation.as_dict() else {
            return Err(Error::malformed("annotation is not a dictionary"));
        };
        let subtype = ObjectSource::resolve_shallow(self, dict.get(b"Subtype"))?;
        if subtype.as_ref().and_then(Object::as_name) != Some(b"Link".as_slice()) {
            return Err(Error::malformed("the annotation is not a /Link annotation"));
        }
        if action.is_none() {
            match ObjectSource::resolve_shallow(self, dict.get(b"A"))? {
                None | Some(Object::Null) => {}
                Some(Object::Dictionary(current)) if is_sound_action(self, &current)? => {}
                Some(_) => {
                    return Err(Error::malformed("the annotation /A is not a /Sound action"));
                }
            }
        }
        let value = match action {
            Some(action) => {
                if !action.volume.is_finite() || !(-1.0..=1.0).contains(&action.volume) {
                    return Err(Error::malformed(
                        "a /Sound action /Volume must be a number between -1 and 1",
                    ));
                }
                validate_sound_stream(self, action.sound)?;
                let mut dict = Dictionary::new();
                dict.insert("S", Object::name("Sound"));
                dict.insert("Sound", Object::Reference(action.sound));
                dict.insert("Volume", Object::Real(action.volume));
                Some(Object::Dictionary(dict))
            }
            None => None,
        };
        self.update_annotation(index, annotation_index, |dict| match &value {
            Some(value) => {
                dict.insert("A", value.clone());
            }
            None => {
                dict.remove(b"A");
            }
        })
    }
}

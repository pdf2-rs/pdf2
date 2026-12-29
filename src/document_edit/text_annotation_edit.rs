//! Text annotation `/Name` icon and `/Open` state authoring (§12.5.6.4).

use crate::annotation_text_state::{TEXT_ANNOTATION_ICONS, TextAnnotationState};
use crate::document::ObjectSource;
use crate::document_edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::Object;

impl MutableDocument {
    /// Set or clear one `/Text` annotation's `/Name` icon and `/Open` state.
    ///
    /// `state` must carry an icon from [`TEXT_ANNOTATION_ICONS`]; `None`
    /// removes `/Name` and `/Open` so the defaults `Note` and `false` apply.
    /// Unknown icons, non-`Text` annotations and missing targets are refused
    /// before the annotation changes, and every other key is preserved.
    pub fn set_text_annotation_state(
        &mut self,
        index: usize,
        annotation_index: usize,
        state: Option<&TextAnnotationState>,
    ) -> Result<()> {
        if let Some(state) = state
            && !TEXT_ANNOTATION_ICONS.contains(&state.icon.as_str())
        {
            return Err(Error::malformed(
                "a Text annotation /Name must be a standard icon",
            ));
        }
        let subtype_is_text = {
            let (_, page_dict) = self.editable_page(index)?;
            let items = self.page_annotations(&page_dict)?;
            let entry = items.get(annotation_index).cloned();
            let dict = match entry {
                Some(Object::Reference(id)) => self.get_object(id)?.as_dict().cloned(),
                Some(Object::Dictionary(dict)) => Some(dict),
                _ => None,
            };
            let subtype = match dict.as_ref().and_then(|dict| dict.get(b"Subtype")).cloned() {
                Some(value) => ObjectSource::resolve(self, Some(&value))?,
                None => None,
            };
            subtype
                .and_then(|value| value.as_name().map(|name| name.to_vec()))
                .as_deref()
                == Some(&b"Text"[..])
        };
        if !subtype_is_text {
            return Err(Error::malformed(
                "the selected annotation is not a Text annotation",
            ));
        }
        self.update_annotation(index, annotation_index, |dict| match state {
            Some(state) => {
                dict.insert("Name", Object::name(state.icon.as_str()));
                dict.insert("Open", Object::Boolean(state.open));
            }
            None => {
                dict.remove(b"Name");
                dict.remove(b"Open");
            }
        })
    }
}

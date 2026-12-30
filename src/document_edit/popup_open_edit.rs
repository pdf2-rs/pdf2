//! Popup annotation initially-open flag authoring (§12.5.6.15 Table 188).

use crate::document::ObjectSource;
use crate::document_edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

impl MutableDocument {
    /// Set or clear the `/Open` flag on the popup annotation at
    /// `annotation_index` on page `index`.
    ///
    /// The target must carry `/Subtype /Popup`; `Some(open)` writes the
    /// `/Open` boolean and `None` removes `/Open` (restoring the `false`
    /// default). All other keys, including `/Parent`, are preserved.
    pub fn set_page_annotation_popup_open(
        &mut self,
        index: usize,
        annotation_index: usize,
        open: Option<bool>,
    ) -> Result<()> {
        let (_, page_dict) = self.editable_page(index)?;
        let items = self.page_annotations(&page_dict)?;
        let item = items
            .get(annotation_index)
            .ok_or_else(|| Error::malformed("annotation index is past the last annotation"))?;
        let dict = match item {
            Object::Reference(id) => self
                .get_object(*id)?
                .as_dict()
                .cloned()
                .ok_or_else(|| Error::malformed("annotation is not a dictionary"))?,
            Object::Dictionary(dict) => dict.clone(),
            _ => return Err(Error::malformed("annotation is not a dictionary")),
        };
        let is_popup = matches!(
            self.resolve(dict.get(b"Subtype"))?,
            Some(Object::Name(name)) if name.as_slice() == b"Popup"
        );
        if !is_popup {
            return Err(Error::malformed(
                "the target annotation must have /Subtype /Popup",
            ));
        }
        self.update_annotation(
            index,
            annotation_index,
            |dict: &mut Dictionary| match open {
                Some(open) => {
                    dict.insert("Open", Object::Boolean(open));
                }
                None => {
                    dict.remove(b"Open");
                }
            },
        )
    }
}

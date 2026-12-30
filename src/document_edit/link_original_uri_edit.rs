//! Link annotation original URI (`/PA`) authoring (§12.5.6.5 Table 176).

use alloc::vec::Vec;

use super::link_action_edit::link_annotation_index;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, PdfString};

fn original_uri_action(uri: &str) -> Result<Object> {
    if uri.is_empty() {
        return Err(Error::malformed(
            "a link annotation original URI must not be empty",
        ));
    }
    if uri.chars().any(char::is_control) {
        return Err(Error::malformed(
            "a link annotation original URI must not contain control characters",
        ));
    }
    crate::caps::check_text(uri)?;
    let mut string = PdfString::literal(Vec::new());
    string.set_text_value(uri);
    let mut action = Dictionary::new();
    action.insert("S", Object::name("URI"));
    action.insert("URI", Object::String(string));
    Ok(Object::Dictionary(action))
}

impl MutableDocument {
    /// Set or clear one `/Link` annotation's original URI action (`/PA`,
    /// §12.5.6.5 Table 176).
    ///
    /// `uri` must be non-empty, within the text cap and free of control
    /// characters. The value is written as a `/URI` action dictionary
    /// `<< /S /URI /URI (uri) >>`; existing `/A`, `/Dest` and unrelated keys
    /// are preserved. `None` removes `/PA`. The target annotation must be a
    /// `/Link`; refusals leave the overlay unchanged.
    pub fn set_page_link_original_uri(
        &mut self,
        index: usize,
        annotation_index: usize,
        uri: Option<&str>,
    ) -> Result<()> {
        let action = match uri {
            Some(uri) => Some(original_uri_action(uri)?),
            None => None,
        };
        let (page_id, mut page_dict, mut items) =
            link_annotation_index(self, index, annotation_index)?;
        match items[annotation_index].clone() {
            Object::Reference(id) => {
                let mut dict = self
                    .get_object(id)?
                    .as_dict()
                    .cloned()
                    .ok_or_else(|| Error::malformed("annotation is not a dictionary"))?;
                match action {
                    Some(action) => {
                        dict.insert("PA", action);
                    }
                    None => {
                        dict.remove(b"PA");
                    }
                }
                self.set_object(id, Object::Dictionary(dict));
            }
            Object::Dictionary(mut dict) => {
                match action {
                    Some(action) => {
                        dict.insert("PA", action);
                    }
                    None => {
                        dict.remove(b"PA");
                    }
                }
                items[annotation_index] = Object::Dictionary(dict);
                page_dict.insert("Annots", Object::Array(items));
                self.set_object(page_id, Object::Dictionary(page_dict));
            }
            _ => return Err(Error::malformed("annotation is not a dictionary")),
        }
        Ok(())
    }

    /// Remove one `/Link` annotation's original URI action (`/PA`).
    ///
    /// The target must be a `/Link` annotation; `/A`, `/Dest` and unrelated
    /// keys are preserved.
    pub fn clear_page_link_original_uri(
        &mut self,
        index: usize,
        annotation_index: usize,
    ) -> Result<()> {
        self.set_page_link_original_uri(index, annotation_index, None)
    }
}

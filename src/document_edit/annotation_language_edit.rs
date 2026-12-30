//! Annotation `/Lang` authoring (§12.5.2 Table 166).

use alloc::vec::Vec;

use crate::caps;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Object, PdfString};

fn language_object(language: Option<&str>) -> Result<Option<Object>> {
    let Some(text) = language else {
        return Ok(None);
    };
    if text.is_empty() {
        return Err(Error::malformed("an annotation /Lang must not be empty"));
    }
    if text.chars().any(char::is_control) {
        return Err(Error::malformed(
            "an annotation /Lang must not contain control characters",
        ));
    }
    caps::check_text(text)?;
    let mut string = PdfString::literal(Vec::new());
    string.set_text_value(text);
    Ok(Some(Object::String(string)))
}

impl MutableDocument {
    /// Set or clear one annotation's `/Lang` language string (§12.5.2 Table
    /// 166).
    ///
    /// `Some` writes `language` as a PDF text string; it must be non-empty,
    /// contain no control characters and fit the reader's text cap. `None`
    /// removes `/Lang`. Other annotation keys are preserved, and validation
    /// happens before the annotation changes.
    pub fn set_page_annotation_language(
        &mut self,
        index: usize,
        annotation_index: usize,
        language: Option<&str>,
    ) -> Result<()> {
        let object = language_object(language)?;
        self.update_annotation(index, annotation_index, |dict| match &object {
            Some(value) => {
                dict.insert("Lang", value.clone());
            }
            None => {
                dict.remove(b"Lang");
            }
        })
    }
}

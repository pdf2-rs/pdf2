//! Page annotation language strings (`/Lang`, §12.5.2 Table 166).

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::Object;

impl Document {
    /// The `/Lang` language strings of page `index`'s annotations, in `/Annots`
    /// order (§12.5.2 Table 166).
    ///
    /// Each entry is `None` when the annotation has no `/Lang` (or carries a
    /// null value). A `/Lang` that is not a PDF text string is refused as
    /// malformed, and a string past the reader's text limit is refused as too
    /// many bytes rather than being truncated.
    pub fn page_annotation_languages(&self, index: usize) -> Result<Vec<Option<String>>> {
        let mut out = Vec::new();
        for (_, dict) in self.annotation_dicts(index)? {
            let language = match dict.get(b"Lang") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::String(text)) => {
                        let language = crate::caps::text(&text)?;
                        if language.is_empty() {
                            return Err(Error::malformed("an annotation /Lang must not be empty"));
                        }
                        if language.chars().any(char::is_control) {
                            return Err(Error::malformed(
                                "an annotation /Lang must not contain control characters",
                            ));
                        }
                        Some(language)
                    }
                    Some(Object::Null) | None => None,
                    _ => {
                        return Err(Error::malformed(
                            "an annotation /Lang must be a text string",
                        ));
                    }
                },
                None => None,
            };
            out.push(language);
        }
        Ok(out)
    }
}

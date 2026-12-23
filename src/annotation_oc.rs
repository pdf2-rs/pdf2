//! Annotation optional content membership (`/OC`, §12.5.2 Table 164).

use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};

impl Document {
    /// The `/OC` optional-content references of the page's annotations, in
    /// `/Annots` order.
    ///
    /// An annotation without `/OC` contributes `None`. The entry must be an
    /// indirect reference to an optional content group or membership
    /// dictionary; a direct dictionary, name, array or other value is refused
    /// as malformed rather than silently treated as always visible.
    pub fn page_annotation_optional_content(&self, index: usize) -> Result<Vec<Option<ObjectId>>> {
        let entries = self.annotation_dicts(index)?;
        let mut out = Vec::with_capacity(entries.len());
        for (_, dict) in entries {
            let Some(value) = dict.get(b"OC") else {
                out.push(None);
                continue;
            };
            match value {
                Object::Reference(id) => out.push(Some(*id)),
                Object::Null => out.push(None),
                _ => {
                    return Err(Error::malformed(
                        "an annotation /OC must be an indirect reference",
                    ));
                }
            }
        }
        Ok(out)
    }
}

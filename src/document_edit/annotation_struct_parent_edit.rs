//! Annotation `/StructParent` authoring (§12.5.2 Table 166).

use crate::document_edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::Object;

impl MutableDocument {
    /// Set or clear one annotation's `/StructParent` struct-tree key
    /// (§12.5.2 Table 166).
    ///
    /// `None` removes `/StructParent`; otherwise the value must be
    /// non-negative. Missing or non-dictionary annotations are refused and
    /// every other key is preserved.
    pub fn set_page_annotation_struct_parent(
        &mut self,
        index: usize,
        annotation_index: usize,
        value: Option<i64>,
    ) -> Result<()> {
        if let Some(parent) = value
            && parent < 0
        {
            return Err(Error::malformed(
                "annotation /StructParent must be a non-negative integer",
            ));
        }
        self.update_annotation(index, annotation_index, |dict| match value {
            Some(parent) => {
                dict.insert("StructParent", Object::Integer(parent));
            }
            None => {
                dict.remove(b"StructParent");
            }
        })
    }
}

//! Annotation `/StructParent` keys (§12.5.2 Table 166).

use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::Object;

fn struct_parent_value(value: Option<&Object>) -> Result<Option<i64>> {
    Ok(match value {
        None | Some(Object::Null) => None,
        Some(Object::Integer(parent)) => {
            if *parent < 0 {
                return Err(Error::malformed(
                    "annotation /StructParent must be a non-negative integer",
                ));
            }
            Some(*parent)
        }
        Some(_) => {
            return Err(Error::malformed(
                "annotation /StructParent must be an integer",
            ));
        }
    })
}

impl Document {
    /// The `/StructParent` integer keys of the page's annotations, `None` when
    /// absent, in `/Annots` order (§12.5.2 Table 166).
    ///
    /// An explicit `null` maps to `None`; a negative or non-integer value is
    /// refused.
    pub fn page_annotation_struct_parents(&self, index: usize) -> Result<Vec<Option<i64>>> {
        let mut out = Vec::new();
        for (_, dict) in self.annotation_dicts(index)? {
            let value = match dict.get(b"StructParent") {
                None => None,
                Some(value) => self.resolve_shallow(Some(value))?,
            };
            out.push(struct_parent_value(value.as_ref())?);
        }
        Ok(out)
    }
}

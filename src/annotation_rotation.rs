//! Annotation `/Rotate` rotation authoring and reading (§12.5.2 Table 164).

use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::Object;

fn rotation_value(value: Option<&Object>) -> Result<Option<i64>> {
    Ok(match value {
        None | Some(Object::Null) => None,
        Some(Object::Integer(angle)) => {
            if !angle.rem_euclid(90).eq(&0) {
                return Err(Error::malformed(
                    "annotation /Rotate must be a multiple of 90",
                ));
            }
            Some(*angle)
        }
        Some(_) => return Err(Error::malformed("annotation /Rotate must be an integer")),
    })
}

impl Document {
    /// The `/Rotate` rotation in degrees of the page's annotations, `None`
    /// when absent, in `/Annots` order (§12.5.2 Table 164).
    ///
    /// A non-integer or a value that is not a multiple of 90 is refused.
    pub fn page_annotation_rotations(&self, index: usize) -> Result<Vec<Option<i64>>> {
        let mut out = Vec::new();
        for (_, dict) in self.annotation_dicts(index)? {
            let value = match dict.get(b"Rotate") {
                None => None,
                Some(value) => self.resolve_shallow(Some(value))?,
            };
            out.push(rotation_value(value.as_ref())?);
        }
        Ok(out)
    }
}

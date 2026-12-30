//! Page `/StructParents` key (§7.7.3.4 Table 30).

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::Object;

impl Document {
    /// Read page `index`'s `/StructParents` integer (§7.7.3.4 Table 30).
    ///
    /// Returns `None` when the entry is absent, present as `null`, or the
    /// page is direct. A non-integer value or a negative integer is refused.
    pub fn page_struct_parents(&self, index: usize) -> Result<Option<i64>> {
        let page = self.page(index)?;
        let Some(id) = page.id else {
            return Ok(None);
        };
        let value = self.with_object(id, |object| {
            Ok(object
                .as_dict()
                .and_then(|dict| dict.get(b"StructParents").cloned()))
        })?;
        let Some(value) = value else {
            return Ok(None);
        };
        match self.resolve_shallow(Some(&value))? {
            Some(Object::Integer(number)) if number >= 0 => Ok(Some(number)),
            Some(Object::Integer(_)) => Err(Error::malformed(
                "page /StructParents must be a non-negative integer",
            )),
            Some(Object::Null) | None => Ok(None),
            _ => Err(Error::malformed(
                "page /StructParents must be a non-negative integer",
            )),
        }
    }
}

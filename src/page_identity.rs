//! Page `/LastModified` reader (§7.7.3.3 Table 30).

use crate::date::PdfDate;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::Object;

impl Document {
    /// Read page `index`'s `/LastModified` date (§7.7.3.3 Table 30).
    ///
    /// Returns `None` when the entry is absent; a non-string value or a
    /// malformed date string is refused.
    pub fn page_last_modified(&self, index: usize) -> Result<Option<PdfDate>> {
        let page = self.page(index)?;
        let Some(id) = page.id else {
            return Ok(None);
        };
        let value = self.with_object(id, |object| {
            Ok(object
                .as_dict()
                .and_then(|dict| dict.get(b"LastModified").cloned()))
        })?;
        let Some(value) = value else {
            return Ok(None);
        };
        match self.resolve_shallow(Some(&value))? {
            Some(Object::String(text)) => {
                let text = crate::caps::text(&text)?;
                Ok(Some(PdfDate::parse(&text)?))
            }
            Some(Object::Null) | None => Ok(None),
            _ => Err(Error::malformed("page /LastModified must be a date string")),
        }
    }
}

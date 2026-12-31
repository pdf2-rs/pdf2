//! Page `/TemplateInstantiated` (§7.7.3.3 Table 30) reader.

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::Object;

impl Document {
    /// Read page `index`'s `/TemplateInstantiated` flag (§7.7.3.3 Table 30).
    ///
    /// Returns `None` when the entry is absent or null; a non-boolean value is
    /// refused.
    pub fn page_template_instantiated(&self, index: usize) -> Result<Option<bool>> {
        let page = self.page(index)?;
        let Some(id) = page.id else {
            return Ok(None);
        };
        let value = self.with_object(id, |object| {
            Ok(object
                .as_dict()
                .and_then(|dict| dict.get(b"TemplateInstantiated").cloned()))
        })?;
        let Some(value) = value else {
            return Ok(None);
        };
        match self.resolve_shallow(Some(&value))? {
            Some(Object::Boolean(flag)) => Ok(Some(flag)),
            Some(Object::Null) | None => Ok(None),
            _ => Err(Error::malformed(
                "page /TemplateInstantiated must be a boolean",
            )),
        }
    }
}

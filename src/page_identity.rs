//! Page `/LastModified` (§7.7.3.3 Table 30) and preferred zoom `/PZ`
//! (§7.7.3.3 Table 31, §14.10.6) readers.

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

    /// Read page `index`'s preferred zoom `/PZ` (§7.7.3.3 Table 31,
    /// §14.10.6).
    ///
    /// Returns `None` when the entry is absent or null; a non-number value or
    /// a non-finite or non-positive number is refused.
    pub fn page_preferred_zoom(&self, index: usize) -> Result<Option<f64>> {
        let page = self.page(index)?;
        let Some(id) = page.id else {
            return Ok(None);
        };
        let value = self.with_object(id, |object| {
            Ok(object.as_dict().and_then(|dict| dict.get(b"PZ").cloned()))
        })?;
        let Some(value) = value else {
            return Ok(None);
        };
        match self.resolve_shallow(Some(&value))? {
            Some(Object::Real(zoom)) if zoom.is_finite() && zoom > 0.0 => Ok(Some(zoom)),
            Some(Object::Integer(zoom)) if zoom > 0 => Ok(Some(zoom as f64)),
            Some(Object::Null) | None => Ok(None),
            _ => Err(Error::malformed(
                "page /PZ must be a finite positive number",
            )),
        }
    }
}

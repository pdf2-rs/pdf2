//! Page `/LastModified` and `/UserUnit` authoring for new documents
//! (§7.7.3.3 Table 30, §7.7.3.4).

use alloc::vec::Vec;

use crate::date::PdfDate;
use crate::error::{Error, Result};
use crate::object::{Object, PdfString};

use super::DocumentBuilder;

const MAX_DATE_BYTES: usize = 64;

impl DocumentBuilder {
    /// Set or clear page `index`'s `/LastModified` date (§7.7.3.3 Table 30).
    ///
    /// The date must be a valid PDF date (§7.9.4) of at most 64 bytes; `None`
    /// removes `/LastModified`. An out-of-range page or invalid date is
    /// refused before the page changes.
    pub fn set_page_last_modified(&mut self, index: usize, date: Option<&str>) -> Result<()> {
        let object = match date {
            Some(text) => {
                if text.len() > MAX_DATE_BYTES {
                    return Err(Error::TooMany {
                        what: "a page /LastModified date",
                        limit: MAX_DATE_BYTES,
                    });
                }
                PdfDate::parse(text)?;
                let mut string = PdfString::literal(Vec::new());
                string.set_text_value(text);
                Some(Object::String(string))
            }
            None => None,
        };
        let page = self.page_dictionary_mut(index)?;
        match object {
            Some(value) => {
                page.insert("LastModified", value);
            }
            None => {
                page.remove(b"LastModified");
            }
        }
        Ok(())
    }

    /// Set page `index`'s `/UserUnit` (§7.7.3.4).
    ///
    /// The value must be finite and positive; an out-of-range page or
    /// non-positive value is refused before the page changes.
    pub fn set_page_user_unit(&mut self, index: usize, unit: f64) -> Result<()> {
        if !unit.is_finite() || unit <= 0.0 {
            return Err(Error::malformed("/UserUnit must be positive"));
        }
        self.page_dictionary_mut(index)?
            .insert("UserUnit", Object::Real(unit));
        Ok(())
    }

    /// Remove page `index`'s `/UserUnit`, restoring the default user unit of
    /// 1.0 (§7.7.3.4).
    pub fn clear_page_user_unit(&mut self, index: usize) -> Result<()> {
        self.page_dictionary_mut(index)?.remove(b"UserUnit");
        Ok(())
    }
}

//! Page `/LastModified`, `/UserUnit`, and preferred zoom `/PZ` authoring
//! (§7.7.3.3 Table 30/Table 31, §7.7.3.4, §14.10.6).

use alloc::vec::Vec;

use crate::date::PdfDate;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Object, PdfString};

const MAX_DATE_BYTES: usize = 64;

fn date_object(value: Option<&str>) -> Result<Option<Object>> {
    let Some(text) = value else {
        return Ok(None);
    };
    if text.len() > MAX_DATE_BYTES {
        return Err(Error::TooMany {
            what: "a page /LastModified date",
            limit: MAX_DATE_BYTES,
        });
    }
    PdfDate::parse(text)?;
    let mut string = PdfString::literal(Vec::new());
    string.set_text_value(text);
    Ok(Some(Object::String(string)))
}

impl MutableDocument {
    /// Set or clear a page's `/LastModified` date (§7.7.3.3 Table 30).
    ///
    /// The date must be a valid PDF date (§7.9.4) of at most 64 bytes; `None`
    /// removes `/LastModified`. Validation happens before the page changes.
    pub fn set_page_last_modified(&mut self, index: usize, date: Option<&str>) -> Result<()> {
        let object = date_object(date)?;
        let (page_id, mut page) = self.editable_page(index)?;
        match object {
            Some(value) => {
                page.insert("LastModified", value);
            }
            None => {
                page.remove(b"LastModified");
            }
        }
        self.set_object(page_id, Object::Dictionary(page));
        Ok(())
    }

    /// Set or clear a page's preferred zoom `/PZ` (§7.7.3.3 Table 31,
    /// §14.10.6).
    ///
    /// The zoom must be finite and positive; `None` removes `/PZ`. Validation
    /// happens before the page changes.
    pub fn set_page_preferred_zoom(&mut self, index: usize, zoom: Option<f64>) -> Result<()> {
        if let Some(zoom) = zoom
            && (!zoom.is_finite() || zoom <= 0.0)
        {
            return Err(Error::malformed(
                "page /PZ must be a finite positive number",
            ));
        }
        let (page_id, mut page) = self.editable_page(index)?;
        match zoom {
            Some(zoom) => {
                page.insert("PZ", Object::Real(zoom));
                self.set_object(page_id, Object::Dictionary(page));
            }
            None => {
                if page.remove(b"PZ").is_some() {
                    self.set_object(page_id, Object::Dictionary(page));
                }
            }
        }
        Ok(())
    }

    /// Remove a page's `/UserUnit` entry, restoring the default user unit of
    /// 1.0 (§7.7.3.4).
    pub fn clear_page_user_unit(&mut self, index: usize) -> Result<()> {
        let (page_id, mut page) = self.editable_page(index)?;
        if page.remove(b"UserUnit").is_some() {
            self.set_object(page_id, Object::Dictionary(page));
        }
        Ok(())
    }
}

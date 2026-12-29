//! Annotation identity and timestamp authoring (§12.5.2 Table 164, §7.9.4).

use alloc::vec::Vec;

use crate::date::PdfDate;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Object, PdfString};

const MAX_DATE_BYTES: usize = 64;

fn date_object(value: Option<&str>, what: &'static str) -> Result<Option<Object>> {
    let Some(text) = value else {
        return Ok(None);
    };
    if text.len() > MAX_DATE_BYTES {
        return Err(Error::TooMany {
            what,
            limit: MAX_DATE_BYTES,
        });
    }
    PdfDate::parse(text)?;
    let mut string = PdfString::literal(Vec::new());
    string.set_text_value(text);
    Ok(Some(Object::String(string)))
}

impl MutableDocument {
    /// Set or clear one annotation's `/M` modification date (§12.5.2 Table 164).
    ///
    /// The date must be a valid PDF date (§7.9.4); `None` removes `/M`.
    /// Validation happens before the annotation changes.
    pub fn set_page_annotation_modification_date(
        &mut self,
        index: usize,
        annotation_index: usize,
        date: Option<&str>,
    ) -> Result<()> {
        let object = date_object(date, "an annotation /M date")?;
        self.update_annotation(index, annotation_index, |dict| match &object {
            Some(value) => {
                dict.insert("M", value.clone());
            }
            None => {
                dict.remove(b"M");
            }
        })
    }

    /// Set or clear one annotation's `/CreationDate` creation date (§12.5.2
    /// Table 164).
    ///
    /// The date must be a valid PDF date (§7.9.4); `None` removes
    /// `/CreationDate`. Validation happens before the annotation changes.
    pub fn set_page_annotation_creation_date(
        &mut self,
        index: usize,
        annotation_index: usize,
        date: Option<&str>,
    ) -> Result<()> {
        let object = date_object(date, "an annotation /CreationDate date")?;
        self.update_annotation(index, annotation_index, |dict| match &object {
            Some(value) => {
                dict.insert("CreationDate", value.clone());
            }
            None => {
                dict.remove(b"CreationDate");
            }
        })
    }

    /// Set or clear one annotation's `/NM` unique name (§12.5.2 Table 164).
    ///
    /// The text is capped at the reader's text limit; `None` removes `/NM`.
    pub fn set_page_annotation_unique_name(
        &mut self,
        index: usize,
        annotation_index: usize,
        name: Option<&str>,
    ) -> Result<()> {
        if let Some(text) = name {
            crate::caps::check_text(text)?;
        }
        self.update_annotation(index, annotation_index, |dict| match name {
            Some(text) => {
                let mut string = PdfString::literal(Vec::new());
                string.set_text_value(text);
                dict.insert("NM", Object::String(string));
            }
            None => {
                dict.remove(b"NM");
            }
        })
    }
}

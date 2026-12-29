//! New-document authoring of the trailer `/Info` dictionary (§14.3.3),
//! including `/Trapped` and custom string entries.

use alloc::string::ToString;

use crate::error::Result;
use crate::info::{DocumentInfo, InfoExtras, InfoTrapped};
use crate::object::{Dictionary, Object};

use super::DocumentBuilder;

impl DocumentBuilder {
    fn current_info_dictionary(&self) -> Result<Option<&Dictionary>> {
        let Some(number) = self.info else {
            return Ok(None);
        };
        match self.objects.get(&number) {
            Some(Object::Dictionary(dict)) => Ok(Some(dict)),
            _ => Ok(None),
        }
    }

    fn current_info_fields(&self) -> Result<DocumentInfo> {
        match self.current_info_dictionary()? {
            Some(dict) => crate::info::fields_from_dictionary(dict),
            None => Ok(DocumentInfo::default()),
        }
    }

    fn current_info_extras(&self) -> Result<InfoExtras> {
        match self.current_info_dictionary()? {
            Some(dict) => crate::info::extras_from_dictionary(dict),
            None => Ok(InfoExtras::default()),
        }
    }

    fn write_info(&mut self, fields: &DocumentInfo, extras: &InfoExtras) -> Result<()> {
        let dict = crate::info::dictionary_with_extras(fields, extras)?;
        if let Some(number) = self.info {
            self.objects.insert(number, Object::Dictionary(dict));
        } else {
            let number = self.add_object(Object::Dictionary(dict));
            self.info = Some(number);
        }
        Ok(())
    }

    /// Author the trailer's `/Info` dictionary (§14.3.3).
    ///
    /// Only present fields are written, encoded as text strings capped at the
    /// reader's text limit; `/CreationDate` and `/ModDate` are validated with
    /// [`PdfDate::parse`](crate::PdfDate::parse). Existing `/Trapped` and
    /// custom string entries are preserved when the standard fields are
    /// replaced. Calling it again replaces the dictionary in place.
    /// [`DocumentBuilder::save`] carries the `/Info` reference in the
    /// cross-reference stream dictionary (the PDF 2.0 trailer) and keeps the
    /// dictionary encrypted with the other non-stream objects when
    /// [`DocumentBuilder::encrypt`] is active.
    pub fn set_info_fields(&mut self, info: &DocumentInfo) -> Result<()> {
        let extras = self.current_info_extras()?;
        self.write_info(info, &extras)
    }

    /// Set or clear the `/Info` `/Trapped` entry (§14.3.3).
    ///
    /// Standard fields and custom entries are preserved; `None` removes
    /// `/Trapped`. Inputs are validated before the builder changes.
    pub fn set_info_trapped(&mut self, trapped: Option<InfoTrapped>) -> Result<()> {
        let fields = self.current_info_fields()?;
        let mut extras = self.current_info_extras()?;
        extras.trapped = trapped;
        self.write_info(&fields, &extras)
    }

    /// Set or remove one custom string entry in the `/Info` dictionary
    /// (§14.3.3).
    ///
    /// `name` is the PDF name without the leading `/`; it must be non-empty,
    /// contain no NUL and not be a standard [`DocumentInfo`] or `/Trapped`
    /// key. `Some(value)` writes a text string capped at 4096 bytes and `None`
    /// removes the entry. Standard fields and other extras are preserved; a
    /// refusal leaves the builder unchanged.
    pub fn set_info_entry(&mut self, name: &str, value: Option<&str>) -> Result<()> {
        crate::info::validate_entry(name, value)?;
        let fields = self.current_info_fields()?;
        let mut extras = self.current_info_extras()?;
        match value {
            Some(value) => {
                extras.entries.insert(name.to_string(), value.to_string());
            }
            None => {
                extras.entries.remove(name);
            }
        }
        self.write_info(&fields, &extras)
    }

    /// Remove one custom string entry from the `/Info` dictionary.
    ///
    /// Equivalent to [`set_info_entry`](Self::set_info_entry) with `None`.
    pub fn remove_info_entry(&mut self, name: &str) -> Result<()> {
        self.set_info_entry(name, None)
    }

    /// Replace `/Trapped` and all custom string entries in the `/Info`
    /// dictionary, preserving the standard [`DocumentInfo`] fields.
    ///
    /// Validation matches [`set_info_entry`](Self::set_info_entry) plus the
    /// 4096-entry `/Info` ceiling; `InfoExtras::default()` clears them all. A
    /// refusal leaves the builder unchanged.
    pub fn set_info_extras(&mut self, extras: &InfoExtras) -> Result<()> {
        let fields = self.current_info_fields()?;
        self.write_info(&fields, extras)
    }
}

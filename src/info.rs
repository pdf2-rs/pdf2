//! The trailer's `/Info` dictionary (§14.3.3).

use alloc::string::String;
use alloc::vec::Vec;

use crate::date::PdfDate;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, PdfString};

/// The standard fields of a document's `/Info` dictionary.
///
/// Every field is optional: writers include what they choose, and an absent
/// key stays `None` rather than an empty string.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DocumentInfo {
    /// `/Title`
    pub title: Option<String>,
    /// `/Author`
    pub author: Option<String>,
    /// `/Subject`
    pub subject: Option<String>,
    /// `/Keywords`
    pub keywords: Option<String>,
    /// `/Creator`
    pub creator: Option<String>,
    /// `/Producer`
    pub producer: Option<String>,
    /// `/CreationDate` as written, usually a `D:...` PDF date string.
    pub creation_date: Option<String>,
    /// `/ModDate` as written.
    pub modification_date: Option<String>,
}

// Build the `/Info` dictionary the incremental editor and the new-document
// writer both emit; only present fields are written and dates are validated.
pub(crate) fn dictionary(info: &DocumentInfo) -> Result<Dictionary> {
    let mut dict = Dictionary::new();
    let mut put = |key: &[u8], value: &Option<String>| -> Result<()> {
        if let Some(text) = value {
            crate::caps::check_text(text)?;
            let mut string = PdfString::literal(Vec::new());
            string.set_text_value(text);
            dict.insert(key.to_vec(), Object::String(string));
        }
        Ok(())
    };
    put(b"Title", &info.title)?;
    put(b"Author", &info.author)?;
    put(b"Subject", &info.subject)?;
    put(b"Keywords", &info.keywords)?;
    put(b"Creator", &info.creator)?;
    put(b"Producer", &info.producer)?;
    for (key, value) in [
        (b"CreationDate".as_slice(), &info.creation_date),
        (b"ModDate".as_slice(), &info.modification_date),
    ] {
        if let Some(text) = value {
            PdfDate::parse(text)?;
            let mut string = PdfString::literal(Vec::new());
            string.set_text_value(text);
            dict.insert(key.to_vec(), Object::String(string));
        }
    }
    Ok(dict)
}

impl Document {
    /// Read the trailer's `/Info` dictionary (§14.3.3).
    ///
    /// Returns `None` when the trailer has no `/Info` entry. A `/Info` object
    /// that is not a dictionary is refused as malformed; non-string entries
    /// are skipped.
    pub fn info_fields(&self) -> Result<Option<DocumentInfo>> {
        let Some(info) = self.trailer().get(b"Info") else {
            return Ok(None);
        };
        if let Object::Dictionary(dict) = info
            && dict.entries().len() > 4096
        {
            return Err(Error::TooMany {
                what: "/Info entries",
                limit: 4096,
            });
        }
        let dict = match self.resolve_shallow(Some(info))? {
            Some(Object::Dictionary(dict)) => dict,
            Some(Object::Null) | None => return Ok(None),
            _ => return Err(Error::malformed("/Info must be a dictionary")),
        };
        if dict.entries().len() > 4096 {
            return Err(Error::TooMany {
                what: "/Info entries",
                limit: 4096,
            });
        }
        let get = |key: &[u8]| -> Result<Option<String>> {
            let Some(value) = dict.get(key) else {
                return Ok(None);
            };
            match self.resolve_shallow(Some(value))? {
                Some(Object::String(string)) => Ok(Some(crate::caps::text(&string)?)),
                _ => Ok(None),
            }
        };
        Ok(Some(DocumentInfo {
            title: get(b"Title")?,
            author: get(b"Author")?,
            subject: get(b"Subject")?,
            keywords: get(b"Keywords")?,
            creator: get(b"Creator")?,
            producer: get(b"Producer")?,
            creation_date: get(b"CreationDate")?,
            modification_date: get(b"ModDate")?,
        }))
    }
}

//! Bounded text and name-key conversions for untrusted documents.

use alloc::string::String;

use crate::error::{Error, Result};
use crate::object::PdfString;

pub(crate) const MAX_TEXT_BYTES: usize = 4096;
pub(crate) const MAX_ENCODED_TEXT_BYTES: usize = MAX_TEXT_BYTES * 2 + 2;

pub(crate) fn check_text(text: &str) -> Result<()> {
    if text.len() > MAX_TEXT_BYTES {
        return Err(Error::TooMany {
            what: "a text string",
            limit: MAX_TEXT_BYTES,
        });
    }
    Ok(())
}

pub(crate) fn text(value: &PdfString) -> Result<String> {
    text_named(value, "a text string")
}

/// Decode a bounded text string, naming it in the error when it is too long.
///
/// The cap is checked on the encoded bytes before decoding so a tiny stream
/// cannot expand without bound, and again on the decoded text.
pub(crate) fn text_named(value: &PdfString, what: &'static str) -> Result<String> {
    if value.as_bytes().len() > MAX_ENCODED_TEXT_BYTES {
        return Err(Error::TooMany {
            what,
            limit: MAX_TEXT_BYTES,
        });
    }
    let text = value.text_value();
    if text.len() > MAX_TEXT_BYTES {
        return Err(Error::TooMany {
            what,
            limit: MAX_TEXT_BYTES,
        });
    }
    Ok(text)
}

pub(crate) fn bytes(value: &[u8]) -> Result<String> {
    if value.len() > MAX_TEXT_BYTES {
        return Err(Error::TooMany {
            what: "a name-key string",
            limit: MAX_TEXT_BYTES,
        });
    }
    Ok(String::from_utf8_lossy(value).into_owned())
}

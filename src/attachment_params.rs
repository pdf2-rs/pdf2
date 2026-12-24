//! Embedded file parameter metadata reading (§7.11.4.2, Table 44).

use alloc::string::String;
use alloc::vec::Vec;

use crate::date::PdfDate;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::Object;

const MAX_PARAMETER_TEXT_BYTES: usize = 4096;
const MAX_CHECKSUM_BYTES: usize = 64;

/// The `/Subtype` MIME type and `/Params` metadata of one embedded file
/// (§7.11.4.2, Table 44).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AttachmentParameters {
    /// The `/EmbeddedFile` stream `/Subtype` name, e.g. `text/plain`.
    pub subtype: Option<String>,
    /// `/Params /Size`, the decoded size in bytes.
    pub size: Option<i64>,
    /// `/Params /CreationDate`.
    pub creation_date: Option<PdfDate>,
    /// `/Params /ModDate`.
    pub modification_date: Option<PdfDate>,
    /// `/Params /CheckSum`, the raw digest bytes.
    pub checksum: Option<Vec<u8>>,
}

fn date_value(document: &Document, value: Option<&Object>) -> Result<Option<PdfDate>> {
    let Some(value) = value else {
        return Ok(None);
    };
    match document.resolve_shallow(Some(value))? {
        None | Some(Object::Null) => Ok(None),
        Some(Object::String(text)) => {
            let text = crate::caps::text(&text)?;
            if text.len() > MAX_PARAMETER_TEXT_BYTES {
                return Err(Error::TooMany {
                    what: "an attachment parameter string",
                    limit: MAX_PARAMETER_TEXT_BYTES,
                });
            }
            Ok(Some(PdfDate::parse(&text)?))
        }
        Some(_) => Err(Error::malformed(
            "an attachment parameter date must be a string",
        )),
    }
}

impl Document {
    /// The embedded file named `name`'s `/Subtype` and `/Params` metadata,
    /// `None` when no embedded file has that name.
    pub fn attachment_parameters(&self, name: &str) -> Result<Option<AttachmentParameters>> {
        let Some(file) = self
            .embedded_files()?
            .into_iter()
            .find(|file| file.name == name)
        else {
            return Ok(None);
        };
        let spec = match self.get_object(file.id)? {
            Object::Dictionary(spec) => spec,
            _ => {
                return Err(Error::malformed(
                    "an attachment /Filespec is not a dictionary",
                ));
            }
        };
        let ef = match spec.get(b"EF") {
            Some(value) => match self.resolve_shallow(Some(value))? {
                None | Some(Object::Null) => {
                    return Err(Error::malformed("an attachment has no /EF dictionary"));
                }
                Some(Object::Dictionary(ef)) => ef,
                _ => return Err(Error::malformed("an attachment /EF is not a dictionary")),
            },
            None => return Err(Error::malformed("an attachment has no /EF dictionary")),
        };
        let stream_ref = ef
            .get(b"F")
            .or_else(|| ef.get(b"UF"))
            .ok_or_else(|| Error::malformed("an attachment /EF has no stream"))?;
        let stream_id = stream_ref
            .as_reference()
            .ok_or_else(|| Error::malformed("an attachment stream is not indirect"))?;
        let stream = match self.get_object(stream_id)? {
            Object::Stream(stream) => stream,
            _ => return Err(Error::malformed("an attachment /EF entry is not a stream")),
        };
        let subtype = match stream.dict().get(b"Subtype") {
            None => None,
            Some(value) => match self.resolve_shallow(Some(value))? {
                None | Some(Object::Null) => None,
                Some(Object::Name(name)) => {
                    if name.len() > MAX_PARAMETER_TEXT_BYTES {
                        return Err(Error::TooMany {
                            what: "an attachment /Subtype name",
                            limit: MAX_PARAMETER_TEXT_BYTES,
                        });
                    }
                    Some(String::from_utf8_lossy(&name).into_owned())
                }
                Some(_) => {
                    return Err(Error::malformed("an attachment /Subtype must be a name"));
                }
            },
        };
        let mut size = None;
        let mut creation_date = None;
        let mut modification_date = None;
        let mut checksum = None;
        if let Some(params) = stream.dict().get(b"Params") {
            let params = match self.resolve_shallow(Some(params))? {
                None | Some(Object::Null) => None,
                Some(Object::Dictionary(dict)) => Some(dict),
                _ => {
                    return Err(Error::malformed(
                        "an attachment /Params is not a dictionary",
                    ));
                }
            };
            if let Some(params) = params {
                size = match params.get(b"Size") {
                    None => None,
                    Some(value) => match self.resolve_shallow(Some(value))? {
                        None | Some(Object::Null) => None,
                        Some(Object::Integer(number)) if number >= 0 => Some(number),
                        _ => {
                            return Err(Error::malformed(
                                "an attachment /Params /Size must be a non-negative integer",
                            ));
                        }
                    },
                };
                creation_date = date_value(self, params.get(b"CreationDate"))?;
                modification_date = date_value(self, params.get(b"ModDate"))?;
                checksum = match params.get(b"CheckSum") {
                    None => None,
                    Some(value) => match self.resolve_shallow(Some(value))? {
                        None | Some(Object::Null) => None,
                        Some(Object::String(text)) => {
                            let bytes = text.as_bytes();
                            if bytes.len() > MAX_CHECKSUM_BYTES {
                                return Err(Error::TooMany {
                                    what: "an attachment /Params /CheckSum",
                                    limit: MAX_CHECKSUM_BYTES,
                                });
                            }
                            Some(bytes.to_vec())
                        }
                        Some(_) => {
                            return Err(Error::malformed(
                                "an attachment /Params /CheckSum must be a string",
                            ));
                        }
                    },
                };
            }
        }
        Ok(Some(AttachmentParameters {
            subtype,
            size,
            creation_date,
            modification_date,
            checksum,
        }))
    }
}

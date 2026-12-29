//! Embedded file parameter metadata reading (§7.11.4.2, Table 44).

use alloc::string::String;
use alloc::vec::Vec;

use crate::date::PdfDate;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::md5::md5;
use crate::object::{Dictionary, Object, ObjectId};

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

/// Verified integrity of an embedded file's decoded bytes against its
/// `/Params /Size` and `/Params /CheckSum` entries (§7.11.4.2, Table 44).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachmentIntegrity {
    /// The stored `/Params /Size`, when present.
    pub size: Option<i64>,
    /// The decoded byte length of the embedded file stream.
    pub computed_size: usize,
    /// Whether the stored `/Params /Size` equals `computed_size`, `None` when
    /// the entry is absent.
    pub size_matches: Option<bool>,
    /// The stored `/Params /CheckSum`, when present.
    pub checksum: Option<Vec<u8>>,
    /// The MD5 digest of the decoded embedded file bytes.
    pub computed_checksum: [u8; 16],
    /// Whether the stored `/Params /CheckSum` equals `computed_checksum`,
    /// `None` when the entry is absent.
    pub checksum_matches: Option<bool>,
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
        let Some((_, spec)) = self.embedded_file_spec(name)? else {
            return Ok(None);
        };
        let (_, parameters) = self.attachment_stream_and_parameters(&spec)?;
        Ok(Some(parameters))
    }

    /// Verify the embedded file named `name`'s `/Params /Size` and `/CheckSum`
    /// against its decoded bytes (§7.11.4.2, Table 44).
    ///
    /// Computes the decoded size and MD5 digest and compares them with the
    /// stored `/Params` entries when present; an absent entry leaves its match
    /// flag `None`. Returns `None` when no embedded file has that name and
    /// refuses malformed `/Params`, malformed embedded-file structure and
    /// decoded-stream errors.
    pub fn verify_attachment(&self, name: &str) -> Result<Option<AttachmentIntegrity>> {
        let Some((_, spec)) = self.embedded_file_spec(name)? else {
            return Ok(None);
        };
        let (stream_id, parameters) = self.attachment_stream_and_parameters(&spec)?;
        let limit = self.decoded_limit();
        let (computed_size, computed_checksum) =
            self.visit_stream_data(stream_id, limit, |data| (data.len(), md5(data)))?;
        let size_matches = parameters
            .size
            .map(|size| usize::try_from(size).is_ok_and(|stored| stored == computed_size));
        let checksum_matches = parameters
            .checksum
            .as_ref()
            .map(|checksum| checksum.as_slice() == computed_checksum.as_slice());
        Ok(Some(AttachmentIntegrity {
            size: parameters.size,
            computed_size,
            size_matches,
            checksum: parameters.checksum,
            computed_checksum,
            checksum_matches,
        }))
    }

    /// Resolve a `/Filespec`'s `/EF` stream id and read its `/Subtype` and
    /// `/Params` metadata in one pass, borrowing the stream dictionary instead
    /// of cloning its payload.
    fn attachment_stream_and_parameters(
        &self,
        spec: &Dictionary,
    ) -> Result<(ObjectId, AttachmentParameters)> {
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
        let (subtype, params) = self.with_object(stream_id, |object| {
            let Object::Stream(stream) = object else {
                return Err(Error::malformed("an attachment /EF entry is not a stream"));
            };
            let dict = stream.dict();
            Ok((dict.get(b"Subtype").cloned(), dict.get(b"Params").cloned()))
        })?;
        let parameters = self.attachment_parameters_of(subtype.as_ref(), params.as_ref())?;
        Ok((stream_id, parameters))
    }

    /// Read `/Subtype` and `/Params` metadata from a stream's entries.
    fn attachment_parameters_of(
        &self,
        subtype_value: Option<&Object>,
        params_value: Option<&Object>,
    ) -> Result<AttachmentParameters> {
        let subtype = match subtype_value {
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
        if let Some(params) = params_value {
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
        Ok(AttachmentParameters {
            subtype,
            size,
            creation_date,
            modification_date,
            checksum,
        })
    }
}

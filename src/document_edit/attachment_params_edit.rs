//! Embedded file parameter metadata authoring (§7.11.4.2, Table 44).

use alloc::vec::Vec;

use super::attachment_edit::{catalog_state, embedded_entries};
use crate::attachment_params::AttachmentParameters;
use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, PdfString};

const MAX_PARAMETER_TEXT_BYTES: usize = 4096;
const MAX_CHECKSUM_BYTES: usize = 64;

fn pdf_string(text: &str) -> Result<Object> {
    crate::caps::check_text(text)?;
    let mut string = PdfString::literal(Vec::new());
    string.set_text_value(text);
    Ok(Object::String(string))
}

impl MutableDocument {
    /// Replace the `/Subtype` MIME type and `/Params` metadata of the embedded
    /// file named `name` (§7.11.4.2, Table 44).
    ///
    /// Absent fields are removed from the stream dictionary and `/Params`;
    /// unmodelled `/Params` entries are preserved. The size must be
    /// non-negative, the subtype non-empty and bounded, the checksum at most
    /// 64 bytes, and the file must exist; validation happens before the
    /// overlay changes.
    pub fn set_attachment_parameters(
        &mut self,
        name: &str,
        parameters: &AttachmentParameters,
    ) -> Result<()> {
        if let Some(subtype) = &parameters.subtype {
            if subtype.is_empty() {
                return Err(Error::malformed("an attachment /Subtype must not be empty"));
            }
            if subtype.len() > MAX_PARAMETER_TEXT_BYTES {
                return Err(Error::TooMany {
                    what: "an attachment /Subtype",
                    limit: MAX_PARAMETER_TEXT_BYTES,
                });
            }
            crate::caps::check_text(subtype)?;
        }
        if let Some(size) = parameters.size
            && size < 0
        {
            return Err(Error::malformed(
                "an attachment /Params /Size must be non-negative",
            ));
        }
        if let Some(checksum) = &parameters.checksum
            && checksum.len() > MAX_CHECKSUM_BYTES
        {
            return Err(Error::TooMany {
                what: "an attachment /Params /CheckSum",
                limit: MAX_CHECKSUM_BYTES,
            });
        }
        let (_, _, names) = catalog_state(self)?;
        let entries = embedded_entries(self, &names)?;
        let spec_id = entries
            .iter()
            .find(|(existing, _)| existing == name)
            .map(|(_, id)| *id)
            .ok_or_else(|| Error::malformed("no attachment with that name"))?;
        let spec = self
            .get_object(spec_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("an attachment /Filespec is not a dictionary"))?;
        let ef_value = spec
            .get(b"EF")
            .ok_or_else(|| Error::malformed("an attachment has no /EF dictionary"))?;
        let ef = match self.resolve(Some(ef_value))? {
            Some(Object::Dictionary(ef)) => ef,
            _ => return Err(Error::malformed("an attachment /EF is not a dictionary")),
        };
        let stream_id = match ef.get(b"F").or_else(|| ef.get(b"UF")) {
            Some(Object::Reference(id)) => *id,
            _ => return Err(Error::malformed("an attachment stream is not indirect")),
        };
        let mut stream = match self.get_object(stream_id)? {
            Object::Stream(stream) => stream,
            _ => return Err(Error::malformed("an attachment /EF entry is not a stream")),
        };
        let existing_params = stream.dict().get(b"Params").cloned();
        let mut params = match existing_params {
            None => Dictionary::new(),
            Some(value) => match self.resolve(Some(&value))? {
                None | Some(Object::Null) => Dictionary::new(),
                Some(Object::Dictionary(dict)) => dict,
                _ => {
                    return Err(Error::malformed(
                        "an attachment /Params is not a dictionary",
                    ));
                }
            },
        };
        for key in [b"Size".as_slice(), b"CreationDate", b"ModDate", b"CheckSum"] {
            params.remove(key);
        }
        if let Some(size) = parameters.size {
            params.insert("Size", Object::Integer(size));
        }
        if let Some(date) = &parameters.creation_date {
            params.insert("CreationDate", pdf_string(&date.format())?);
        }
        if let Some(date) = &parameters.modification_date {
            params.insert("ModDate", pdf_string(&date.format())?);
        }
        if let Some(checksum) = &parameters.checksum {
            params.insert(
                "CheckSum",
                Object::String(PdfString::literal(checksum.clone())),
            );
        }
        match &parameters.subtype {
            Some(subtype) => {
                stream
                    .dict_mut()
                    .insert("Subtype", Object::name(subtype.as_str()));
            }
            None => {
                stream.dict_mut().remove(b"Subtype");
            }
        }
        if params.entries().is_empty() {
            stream.dict_mut().remove(b"Params");
        } else {
            stream
                .dict_mut()
                .insert("Params", Object::Dictionary(params));
        }
        self.set_object(stream_id, Object::Stream(stream));
        Ok(())
    }
}

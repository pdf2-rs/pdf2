//! Fetching and decoding a stream's payload through the document cache.
//!
//! An unfiltered cleartext stream is the common case for page content streams:
//! the cached stream is borrowed for its payload alone, so fetching it does not
//! clone the stream dictionary as `Document::stream` would. The same borrow
//! covers a stream whose `/Filter` and `/DecodeParms` are direct entries: it
//! is decoded in place instead of cloning the payload and decoding the clone.

use crate::crypt_filter::{decrypt_stream_data, split_crypt};
use crate::document::Document;
use crate::error::{Error, Result};
use crate::filter::{self, FilterSpec};
use crate::object::{Dictionary, Object, ObjectId, Stream};
use alloc::vec;
use alloc::vec::Vec;

impl Document {
    /// Fetch a stream by id and decode its payload in one step.
    pub fn stream_data(&self, id: ObjectId) -> Result<Vec<u8>> {
        self.stream_data_with_limit(id, self.decoded_limit())
    }

    /// Fetch a stream by id and decode its payload under an explicit byte
    /// ceiling.
    pub(crate) fn stream_data_with_limit(&self, id: ObjectId, limit: usize) -> Result<Vec<u8>> {
        if !self.is_encrypted()
            && let Some(result) = self.with_object(id, |object| match object {
                Object::Stream(stream)
                    if stream.dict().get(b"Filter").is_none()
                        && stream.dict().get(b"DecodeParms").is_none() =>
                {
                    let data = stream.data();
                    Ok(Some(if data.len() > limit {
                        Err(Error::Limit {
                            what: "the unfiltered stream",
                            limit,
                        })
                    } else {
                        Ok(data.to_vec())
                    }))
                }
                // A filtered stream with direct entries decodes in place under
                // the same borrow; `self.stream(id)` would clone the whole
                // compressed payload first only to decode and drop it.
                Object::Stream(stream) if Document::stream_entries_are_direct(stream.dict()) => {
                    Ok(Some(self.decode_stream_with_limit(stream, limit)))
                }
                _ => Ok(None),
            })?
        {
            return result;
        }
        let stream = self.stream(id)?;
        if stream.dict().get(b"Filter").is_some() || self.is_encrypted() {
            return self.decode_stream_owned(stream, limit);
        }
        self.decode_stream_with_limit(&stream, limit)
    }

    /// Decode a stream by id and hand its payload to `f` under an explicit
    /// byte ceiling.
    ///
    /// An unfiltered cleartext stream is borrowed from the object cache while
    /// `f` runs, so a caller that only consumes the bytes does not allocate a
    /// copy of the payload first. The cache borrow is held while `f` runs on
    /// that path, so `f` must not fetch other objects.
    pub(crate) fn visit_stream_data<R>(
        &self,
        id: ObjectId,
        limit: usize,
        f: impl FnOnce(&[u8]) -> R,
    ) -> Result<R> {
        let mut visitor = Some(f);
        if !self.is_encrypted()
            && let Some(result) = self.with_object(id, |object| match object {
                Object::Stream(stream)
                    if stream.dict().get(b"Filter").is_none()
                        && stream.dict().get(b"DecodeParms").is_none() =>
                {
                    let data = stream.data();
                    Ok(Some(if data.len() > limit {
                        Err(Error::Limit {
                            what: "the unfiltered stream",
                            limit,
                        })
                    } else {
                        let visitor = visitor.take().expect("stream data visitor");
                        Ok(visitor(data))
                    }))
                }
                Object::Stream(stream) if Document::stream_entries_are_direct(stream.dict()) => {
                    let decoded = self.decode_stream_with_limit(stream, limit)?;
                    let visitor = visitor.take().expect("stream data visitor");
                    Ok(Some(Ok(visitor(&decoded))))
                }
                _ => Ok(None),
            })?
        {
            return result;
        }
        let decoded = self.stream_data_with_limit(id, limit)?;
        let visitor = visitor.take().expect("stream data visitor");
        Ok(visitor(&decoded))
    }

    /// Fetch a stream's payload with decryption applied and its filters left alone.
    ///
    /// A caller that brings its own decoder — the renderer's `/DCTDecode` path —
    /// needs the bytes the file holds, decrypted if the document is encrypted,
    /// because [`Document::decode_stream`] would refuse an image filter.
    pub fn stream_bytes(&self, id: ObjectId) -> Result<Vec<u8>> {
        // An unencrypted stream whose filter entries are direct can be read
        // under the cache borrow: `self.stream(id)` would clone the whole
        // payload first, only for the result to be copied again below. A
        // large `/DCTDecode` image would pay for two copies of its bytes.
        if !self.is_encrypted()
            && let Some(result) = self.with_object(id, |object| {
                let Object::Stream(stream) = object else {
                    return Ok(None);
                };
                if !Self::stream_entries_are_direct(stream.dict()) {
                    return Ok(None);
                }
                Ok(Some(self.stream_bytes_of(stream)))
            })?
        {
            return result;
        }
        let stream = self.stream(id)?;
        self.stream_bytes_of(&stream)
    }

    /// Decode one stream's raw bytes, given the stream itself.
    fn stream_bytes_of(&self, stream: &Stream) -> Result<Vec<u8>> {
        if stream.dict().get(b"Filter").is_some() || stream.dict().get(b"DecodeParms").is_some() {
            let resolved = self.resolve_stream_entries(stream.dict())?;
            let (crypt, _) = split_crypt(resolved)?;
            return decrypt_stream_data(self.base_encryption(), stream, crypt.as_deref());
        }
        match self.base_encryption() {
            // Cross-reference and cleartext metadata streams pass through, as in
            // `decode_stream`; both rules live in `decrypt_stream`.
            Some(encryption) => encryption.decrypt_stream(stream),
            None => Ok(stream.data().to_vec()),
        }
    }

    /// Fetch a stream's bytes with decryption and every non-image filter
    /// decoded, leaving the terminal image codec (`/DCTDecode`, `/JPXDecode`,
    /// `/JBIG2Decode` or `/CCITTFaxDecode`) to the caller.
    ///
    /// `/Filter [ /FlateDecode /DCTDecode ]` is legal and real scanners write
    /// it; a caller that decodes the JPEG itself needs the Flate stage unwound
    /// first rather than the still-compressed bytes.
    pub fn image_stream_data(&self, id: ObjectId) -> Result<Vec<u8>> {
        if !self.is_encrypted()
            && let Some(result) = self.with_object(id, |object| {
                let Object::Stream(stream) = object else {
                    return Ok(None);
                };
                if !Self::stream_entries_are_direct(stream.dict()) {
                    return Ok(None);
                }
                Ok(Some(self.image_stream_data_of(stream)))
            })?
        {
            return result;
        }
        let stream = self.stream(id)?;
        self.image_stream_data_of(&stream)
    }

    /// Read an image stream's bytes from a borrowed stream, with its filter
    /// entries already known to be direct.
    pub(crate) fn image_stream_data_of(&self, stream: &Stream) -> Result<Vec<u8>> {
        let dict = stream.dict();
        let direct = self.base_encryption().is_none()
            && Self::stream_entries_are_direct(dict)
            && !Self::stream_filter_has_crypt(dict);
        let resolved_owned;
        let resolved: &Dictionary;
        let data: Vec<u8>;
        if direct {
            resolved = dict;
            data = stream.data().to_vec();
        } else {
            let entries = self.resolve_stream_entries(dict)?;
            let (crypt, reduced) = split_crypt(entries)?;
            data = decrypt_stream_data(self.base_encryption(), stream, crypt.as_deref())?;
            resolved_owned = reduced;
            resolved = &resolved_owned;
        }
        self.decode_image_data(resolved, data)
    }

    /// Decode an image payload whose `/Filter` and `/DecodeParms` entries are
    /// already resolved, leaving a terminal image codec encoded.
    ///
    /// Shared by resource images and inline images: generic filters before a
    /// terminal `/DCTDecode`, `/JPXDecode`, `/JBIG2Decode` or
    /// `/CCITTFaxDecode` are decoded in order, and a chain with no terminal
    /// codec is decoded in full.
    pub(crate) fn decode_image_data(
        &self,
        resolved: &Dictionary,
        data: Vec<u8>,
    ) -> Result<Vec<u8>> {
        let names: Vec<Vec<u8>> = match resolved.get(b"Filter") {
            None | Some(Object::Null) => return Ok(data),
            Some(Object::Name(name)) => vec![name.clone()],
            Some(Object::Array(items)) => {
                let mut names = Vec::with_capacity(items.len());
                for item in items {
                    let Object::Name(name) = item else {
                        return Err(Error::Malformed {
                            what: "/Filter array entries must be names",
                            offset: None,
                        });
                    };
                    names.push(name.clone());
                }
                names
            }
            Some(_) => {
                return Err(Error::Malformed {
                    what: "/Filter must be a name or an array of names",
                    offset: None,
                });
            }
        };
        let is_image = |name: &[u8]| {
            matches!(
                name,
                b"DCTDecode" | b"JPXDecode" | b"JBIG2Decode" | b"CCITTFaxDecode"
            )
        };
        let Some((terminal, prefix)) = names.split_last() else {
            return Ok(data);
        };
        if !is_image(terminal) {
            return self.finish_decode(resolved, data, self.decoded_limit());
        }
        if prefix.is_empty() {
            return Ok(data);
        }
        let mut specs = Vec::with_capacity(prefix.len());
        let parms_object = resolved.get(b"DecodeParms");
        for (index, name) in prefix.iter().enumerate() {
            let filter = filter::Filter::from_name(name)?;
            let parms = match parms_object {
                None | Some(Object::Null) => None,
                Some(Object::Dictionary(dict)) if index == 0 => Some(dict.clone()),
                Some(Object::Array(items)) => match items.get(index) {
                    None | Some(Object::Null) => None,
                    Some(Object::Dictionary(dict)) => Some(dict.clone()),
                    Some(Object::Reference(id)) => match self.get_object(*id)? {
                        Object::Dictionary(dict) => Some(dict),
                        Object::Null => None,
                        _ => {
                            return Err(Error::Malformed {
                                what: "/DecodeParms array entries must be dictionaries or null",
                                offset: None,
                            });
                        }
                    },
                    Some(_) => {
                        return Err(Error::Malformed {
                            what: "/DecodeParms array entries must be dictionaries or null",
                            offset: None,
                        });
                    }
                },
                Some(_) => {
                    return Err(Error::Malformed {
                        what: "/DecodeParms must be a dictionary or an array",
                        offset: None,
                    });
                }
            };
            specs.push(FilterSpec { filter, parms });
        }
        let limit = self.decoded_limit();
        filter::decode_chain_with_limit(&data, &specs, limit)
    }

    /// Whether a stream's `/Filter` and `/DecodeParms` entries name no other
    /// object, so resolution cannot re-enter the object cache while it is
    /// borrowed.
    pub(crate) fn stream_entries_are_direct(dict: &Dictionary) -> bool {
        fn direct_filter(value: Option<&Object>) -> bool {
            match value {
                None | Some(Object::Null) => true,
                Some(Object::Reference(_)) => false,
                Some(Object::Array(items)) => items
                    .iter()
                    .all(|item| !matches!(item, Object::Reference(_))),
                Some(_) => true,
            }
        }
        fn direct_parms(value: Option<&Object>) -> bool {
            match value {
                None | Some(Object::Null) => true,
                Some(Object::Reference(_)) => false,
                Some(Object::Array(items)) => items.iter().all(|item| direct_parms(Some(item))),
                Some(Object::Dictionary(dict)) => {
                    dict.iter().all(|(_, value)| direct_parms(Some(value)))
                }
                Some(_) => true,
            }
        }
        direct_filter(dict.get(b"Filter")) && direct_parms(dict.get(b"DecodeParms"))
    }

    /// Decode a direct-entry stream from a borrowed payload, without copying
    /// the still-encoded bytes or rebuilding the filter dictionary.
    pub(crate) fn decode_stream_direct(
        &self,
        dict: &Dictionary,
        data: &[u8],
        limit: usize,
    ) -> Result<Vec<u8>> {
        if let Some(decoded) = self.decode_fax_chain(dict, data, limit)? {
            return Ok(decoded);
        }
        let chain = FilterSpec::from_dict(dict)?;
        if chain.is_empty() {
            if data.len() > limit {
                return Err(Error::Limit {
                    what: "the unfiltered stream",
                    limit,
                });
            }
            return Ok(data.to_vec());
        }
        filter::decode_chain_with_limit(data, &chain, limit)
    }

    /// Whether a stream's `/Filter` names a `/Crypt` filter, which is the one
    /// filter `split_crypt` removes before the rest of the chain is decoded.
    pub(crate) fn stream_filter_has_crypt(dict: &Dictionary) -> bool {
        match dict.get(b"Filter") {
            Some(Object::Name(name)) => name == b"Crypt",
            Some(Object::Array(items)) => items
                .iter()
                .any(|item| matches!(item, Object::Name(name) if name == b"Crypt")),
            _ => false,
        }
    }
}

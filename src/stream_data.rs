//! Fetching and decoding a stream's payload through the document cache.
//!
//! An unfiltered cleartext stream is the common case for page content streams:
//! the cached stream is borrowed for its payload alone, so fetching it does not
//! clone the stream dictionary as `Document::stream` would.

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};
use alloc::vec::Vec;

impl Document {
    /// Fetch a stream by id and decode its payload in one step.
    pub fn stream_data(&self, id: ObjectId) -> Result<Vec<u8>> {
        let limit = self.decoded_limit();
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
                _ => Ok(None),
            })?
        {
            return result;
        }
        let stream = self.stream(id)?;
        if stream.dict().get(b"Filter").is_some() || self.is_encrypted() {
            return self.decode_stream_owned(stream, limit);
        }
        self.decode_stream(&stream)
    }
}

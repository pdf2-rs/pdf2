//! Stream payload access with decryption kept out of the way.

use alloc::borrow::Cow;

use crate::crypto::Encryption;
use crate::error::{Error, Result};
use crate::object::Stream;

/// Decrypt a stream payload: explicit `/Crypt` names use that filter and skip `/StmF`.
///
/// Unencrypted payloads with no `/Crypt` filter borrow the stream's bytes so a
/// filter chain can decode them without first copying the encoded input.
pub(crate) fn decrypt_stream_data_cow<'a>(
    encryption: Option<&Encryption>,
    stream: &'a Stream,
    crypt: Option<&[u8]>,
) -> Result<Cow<'a, [u8]>> {
    match (encryption, crypt) {
        (Some(encryption), Some(name)) => Ok(Cow::Owned(
            encryption.decrypt_named_stream_at(stream, None, name)?,
        )),
        (Some(encryption), None) => Ok(Cow::Owned(encryption.decrypt_stream(stream)?)),
        (None, Some(name)) if name == b"Identity" => Ok(Cow::Borrowed(stream.data())),
        (None, Some(_)) => Err(Error::Malformed {
            what: "a /Crypt filter requires an encrypted document",
            offset: None,
        }),
        (None, None) => Ok(Cow::Borrowed(stream.data())),
    }
}

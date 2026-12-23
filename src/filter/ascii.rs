//! `/ASCIIHexDecode`: hex digits in pairs, `>` terminates, whitespace is ignored.

use alloc::vec::Vec;

use crate::error::{Error, Result};
use crate::lexer::{hex_value, is_whitespace};

/// Decode an ASCIIHex stream; the caller checks the decoded length against its
/// limit.
///
/// A hex stream is two digits per byte almost everywhere: decode each adjacent
/// pair directly and leave `>`, whitespace, odd nibbles and bad bytes to the
/// general loop, which keeps every error unchanged.
pub(super) fn decode(data: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(data.len() / 2);
    let mut high: Option<u8> = None;
    let mut offset = 0;
    while offset < data.len() {
        if high.is_none()
            && offset + 1 < data.len()
            && let (Some(high_digit), Some(low_digit)) =
                (hex_value(data[offset]), hex_value(data[offset + 1]))
        {
            out.push((high_digit << 4) | low_digit);
            offset += 2;
            continue;
        }
        let byte = data[offset];
        offset += 1;
        if byte == b'>' {
            break;
        }
        if is_whitespace(byte) {
            continue;
        }
        let value = hex_value(byte).ok_or(Error::UnexpectedByte {
            byte,
            offset: offset - 1,
            what: "ASCIIHexDecode payload",
        })?;
        match high.take() {
            Some(high) => out.push((high << 4) | value),
            None => high = Some(value),
        }
    }
    if let Some(high) = high {
        // An odd final digit is the high nibble of a byte padded with 0.
        out.push(high << 4);
    }
    Ok(out)
}

//! `/ASCIIHexDecode`: hex digits in pairs, `>` terminates, whitespace is ignored.

use alloc::vec::Vec;

use crate::error::{Error, Result};
use crate::lexer::is_whitespace;

const INVALID_HEX: u8 = 0xFF;
const HEX: [u8; 256] = {
    let mut table = [INVALID_HEX; 256];
    let mut digit = 0_u8;
    while digit < 10 {
        table[b'0' as usize + digit as usize] = digit;
        digit += 1;
    }
    let mut letter = 0_u8;
    while letter < 6 {
        table[b'a' as usize + letter as usize] = letter + 10;
        table[b'A' as usize + letter as usize] = letter + 10;
        letter += 1;
    }
    table
};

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
        if high.is_none() {
            while offset + 1 < data.len() {
                let high_digit = HEX[usize::from(data[offset])];
                let low_digit = HEX[usize::from(data[offset + 1])];
                if (high_digit | low_digit) < 16 {
                    out.push((high_digit << 4) | low_digit);
                    offset += 2;
                } else {
                    break;
                }
            }
            if offset >= data.len() {
                break;
            }
        }
        let byte = data[offset];
        offset += 1;
        if byte == b'>' {
            break;
        }
        if is_whitespace(byte) {
            continue;
        }
        let value = HEX[usize::from(byte)];
        if value == INVALID_HEX {
            return Err(Error::UnexpectedByte {
                byte,
                offset: offset - 1,
                what: "ASCIIHexDecode payload",
            });
        }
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

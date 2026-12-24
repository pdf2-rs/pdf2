//! Hex/token scanning and text building for `/ToUnicode` CMaps.

use alloc::string::String;
use alloc::vec::Vec;

use crate::error::{Error, Result};
use crate::lexer::{HEX_DIGITS, INVALID_HEX};

#[path = "cmap_pair.rs"]
mod pair;

/// A mapped text value, stored inline when short so a large CMap does not
/// allocate one heap string per entry.
#[derive(Debug, Clone)]
pub(super) enum Text {
    Inline { len: u8, bytes: [u8; 15] },
    Heap(String),
}

impl Text {
    pub(super) fn len(&self) -> usize {
        match self {
            Self::Inline { len, .. } => usize::from(*len),
            Self::Heap(text) => text.len(),
        }
    }

    pub(super) fn as_str(&self) -> &str {
        match self {
            Self::Inline { len, bytes } => {
                core::str::from_utf8(&bytes[..usize::from(*len)]).unwrap_or("")
            }
            Self::Heap(text) => text,
        }
    }
}

/// Builds a mapped string inline while it fits, moving to the heap only for
/// longer destinations.
struct TextBuilder {
    bytes: [u8; 15],
    len: usize,
    heap: Option<String>,
}

impl TextBuilder {
    fn new() -> Self {
        Self {
            bytes: [0; 15],
            len: 0,
            heap: None,
        }
    }

    fn push(&mut self, character: char) {
        let mut buffer = [0_u8; 4];
        let encoded = character.encode_utf8(&mut buffer);
        if let Some(heap) = &mut self.heap {
            heap.push_str(encoded);
        } else if self.len + encoded.len() <= self.bytes.len() {
            self.bytes[self.len..self.len + encoded.len()].copy_from_slice(encoded.as_bytes());
            self.len += encoded.len();
        } else {
            let mut heap = String::with_capacity(self.len + encoded.len() + 16);
            heap.push_str(core::str::from_utf8(&self.bytes[..self.len]).unwrap_or(""));
            heap.push_str(encoded);
            self.heap = Some(heap);
        }
    }

    fn finish(self) -> Text {
        match self.heap {
            Some(heap) => Text::Heap(heap),
            None => Text::Inline {
                len: u8::try_from(self.len).unwrap_or(0),
                bytes: self.bytes,
            },
        }
    }
}

/// A one-character inline mapping: every UTF-8 character fits the 15-byte
/// inline buffer, so the builder is unnecessary for the common destination.
#[inline]
fn inline_char(character: char) -> Text {
    let mut bytes = [0_u8; 15];
    let len = character.encode_utf8(&mut bytes).len();
    Text::Inline {
        len: u8::try_from(len).unwrap_or(0),
        bytes,
    }
}

/// Decode a hex token's digits: UTF-16BE when the byte count is even, bytes as
/// Latin-1 when odd (some writers emit one byte where the standard asks for two).
#[inline]
pub(super) fn decode(digits: &[u8], byte_count: usize) -> Text {
    if byte_count == 2 && digits.len() == 4 {
        // Most destinations are one BMP code unit: decode it straight from
        // the digit table without initialising the text builder.
        let high = (HEX_DIGITS[usize::from(digits[0])] << 4) | HEX_DIGITS[usize::from(digits[1])];
        let low = (HEX_DIGITS[usize::from(digits[2])] << 4) | HEX_DIGITS[usize::from(digits[3])];
        let unit = u16::from_be_bytes([high, low]);
        return inline_char(char::from_u32(u32::from(unit)).unwrap_or('\u{FFFD}'));
    }
    let mut builder = TextBuilder::new();
    if byte_count % 2 == 1 {
        for byte in HexBytes::new(digits).take(byte_count) {
            builder.push(char::from(byte));
        }
        return builder.finish();
    }
    if digits.len() == byte_count * 2 {
        let units = TightUnits { digits, index: 0 };
        for unit in core::char::decode_utf16(units) {
            builder.push(unit.unwrap_or('\u{FFFD}'));
        }
        return builder.finish();
    }
    let units = HexUnits {
        bytes: HexBytes::new(digits),
        remaining: byte_count / 2,
    };
    for unit in core::char::decode_utf16(units) {
        builder.push(unit.unwrap_or('\u{FFFD}'));
    }
    builder.finish()
}

/// Decode one UTF-16BE code unit, the common two-byte `bfrange` destination.
pub(super) fn decode_unit(unit: u16) -> Text {
    inline_char(char::from_u32(u32::from(unit)).unwrap_or('\u{FFFD}'))
}

/// [`decode`] for a destination already collected into bytes (the incrementing
/// destination of a `bfrange`).
pub(super) fn decode_bytes(bytes: &[u8]) -> Text {
    let mut builder = TextBuilder::new();
    if bytes.len() % 2 == 1 {
        for &byte in bytes {
            builder.push(char::from(byte));
        }
        return builder.finish();
    }
    let units = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| u16::from_be_bytes(*p));
    for unit in core::char::decode_utf16(units) {
        builder.push(unit.unwrap_or('\u{FFFD}'));
    }
    builder.finish()
}

#[inline]
fn nibble(byte: u8) -> u8 {
    HEX_DIGITS[usize::from(byte)]
}

pub(super) fn pack(digits: &[u8]) -> u32 {
    // A code or bound is one to four bytes of adjacent hex digits almost
    // everywhere: pack them straight from the table. Embedded whitespace or
    // an unusual width stays on the iterator path.
    if digits.len() <= 8 && digits.len().is_multiple_of(2) {
        let mut value = 0_u32;
        let mut valid = true;
        for pair in digits.as_chunks::<2>().0 {
            let high = HEX_DIGITS[usize::from(pair[0])];
            let low = HEX_DIGITS[usize::from(pair[1])];
            if (high | low) >= 16 {
                valid = false;
                break;
            }
            value = (value << 8) | u32::from((high << 4) | low);
        }
        if valid {
            return value;
        }
    }
    HexBytes::new(digits).fold(0_u32, |value, byte| (value << 8) | u32::from(byte))
}

/// The bytes of a validated hex token, skipping embedded whitespace.
pub(super) struct HexBytes<'a> {
    digits: &'a [u8],
    position: usize,
}

impl<'a> HexBytes<'a> {
    pub(super) fn new(digits: &'a [u8]) -> Self {
        Self {
            digits,
            position: 0,
        }
    }

    fn next_nibble(&mut self) -> Option<u8> {
        loop {
            let &byte = self.digits.get(self.position)?;
            self.position += 1;
            if is_space(byte) {
                continue;
            }
            let value = HEX_DIGITS[usize::from(byte)];
            return (value != INVALID_HEX).then_some(value);
        }
    }
}

impl Iterator for HexBytes<'_> {
    type Item = u8;

    fn next(&mut self) -> Option<u8> {
        let high = self.next_nibble()?;
        let low = self.next_nibble()?;
        Some((high << 4) | low)
    }
}

struct HexUnits<'a> {
    bytes: HexBytes<'a>,
    remaining: usize,
}

impl Iterator for HexUnits<'_> {
    type Item = u16;

    fn next(&mut self) -> Option<u16> {
        if self.remaining == 0 {
            return None;
        }
        let high = self.bytes.next()?;
        let low = self.bytes.next()?;
        self.remaining -= 1;
        Some(u16::from_be_bytes([high, low]))
    }
}

/// UTF-16 code units from a hex token that has no embedded whitespace.
struct TightUnits<'a> {
    digits: &'a [u8],
    index: usize,
}

impl Iterator for TightUnits<'_> {
    type Item = u16;

    fn next(&mut self) -> Option<u16> {
        if self.index >= self.digits.len() {
            return None;
        }
        let first = (nibble(self.digits[self.index]) << 4) | nibble(self.digits[self.index + 1]);
        let second =
            (nibble(self.digits[self.index + 2]) << 4) | nibble(self.digits[self.index + 3]);
        self.index += 4;
        Some(u16::from_be_bytes([first, second]))
    }
}

/// Increment a big-endian byte string in place; `false` when it wrapped.
pub(super) fn increment_be(bytes: &mut [u8]) -> bool {
    for byte in bytes.iter_mut().rev() {
        let (next, carry) = byte.overflowing_add(1);
        *byte = next;
        if !carry {
            return true;
        }
    }
    false
}

pub(super) enum Token<'a> {
    Hex { digits: &'a [u8], len: usize },
    Keyword(&'a [u8]),
    ArrayOpen,
    ArrayClose,
}

/// A byte-level lexer for the parts of a CMap this module reads.
pub(super) struct Lexer<'a> {
    data: &'a [u8],
    position: usize,
}

impl<'a> Lexer<'a> {
    pub(super) fn new(data: &'a [u8]) -> Lexer<'a> {
        Lexer { data, position: 0 }
    }

    #[inline]
    pub(super) fn next_token(&mut self) -> Result<Option<Token<'a>>> {
        let data = self.data;
        let mut position = self.position;
        loop {
            let Some(&byte) = data.get(position) else {
                self.position = position;
                return Ok(None);
            };
            match byte {
                b'%' => {
                    // A PostScript comment runs to the end of the line; an
                    // end-of-line marker may be CR, LF or CRLF (§7.2.2), so
                    // stop at either byte and let the whitespace branch skip
                    // the pair.
                    while data
                        .get(position)
                        .is_some_and(|&byte| byte != b'\n' && byte != b'\r')
                    {
                        position += 1;
                    }
                }
                b'<' => {
                    // `<<` opens a PostScript dictionary; only a single `<`
                    // starts a hex string this module needs.
                    if data.get(position + 1) == Some(&b'<') {
                        position += 2;
                        continue;
                    }
                    position += 1;
                    let start = position;
                    let mut digits = 0_usize;
                    // Most tokens are one run of hex digits ending in `>`: scan
                    // that run without entering the general whitespace loop.
                    let mut scan = start;
                    while scan < data.len() {
                        if data[scan].is_ascii_hexdigit() {
                            scan += 1;
                        } else {
                            break;
                        }
                    }
                    if scan < data.len() && data[scan] == b'>' {
                        digits = scan - start;
                        self.position = scan + 1;
                    } else {
                        loop {
                            let Some(&byte) = data.get(position) else {
                                return Err(Error::malformed("unterminated hex string"));
                            };
                            position += 1;
                            match byte {
                                b'>' => break,
                                byte if byte.is_ascii_hexdigit() => digits += 1,
                                byte if is_space(byte) => {}
                                _ => {
                                    return Err(Error::malformed("a hex string with a stray byte"));
                                }
                            }
                        }
                        self.position = position;
                    }
                    if !digits.is_multiple_of(2) {
                        return Err(Error::malformed("a hex string with an odd digit count"));
                    }
                    let end = self.position - 1;
                    return Ok(Some(Token::Hex {
                        digits: &data[start..end],
                        len: digits / 2,
                    }));
                }
                b'[' => {
                    self.position = position + 1;
                    return Ok(Some(Token::ArrayOpen));
                }
                b']' => {
                    self.position = position + 1;
                    return Ok(Some(Token::ArrayClose));
                }
                b'{' | b'}' | b')' | b'(' | b'>' => {
                    // Braces, literal strings and stray closers carry nothing this
                    // module reads; `<<` and `>>` are consumed a byte at a time.
                    position += 1;
                }
                byte if is_space(byte) => position += 1,
                _ => {
                    let start = position;
                    while let Some(&byte) = data.get(position) {
                        if is_space(byte) || is_special(byte) {
                            break;
                        }
                        position += 1;
                    }
                    if start == position {
                        return Err(Error::malformed("stray byte in a /ToUnicode CMap"));
                    }
                    self.position = position;
                    return Ok(Some(Token::Keyword(&data[start..position])));
                }
            }
        }
    }
}

fn is_space(byte: u8) -> bool {
    crate::lexer::is_whitespace(byte)
}

fn is_special(byte: u8) -> bool {
    matches!(
        byte,
        b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'%' | b'(' | b')'
    )
}

/// An indexed view of a generated predefined CMap table.
///
/// The shipped tables store runs of varint deltas; scanning them from the start
/// for every glyph makes text extraction quadratic in the table size. Reading
/// the table once into sorted entries keeps each lookup logarithmic, and keeps
/// the first mapping for a duplicated code as the scan did.
#[derive(Debug, Clone)]
pub(super) enum PredefinedTable {
    /// `P2CV`: code → character, sorted by code (codes up to `u16::MAX`).
    Codes(Vec<(u16, char)>),
    /// `P2VR`: covered `[start, end)` code intervals, sorted and merged.
    Ranges(Vec<(u32, u32)>),
}

impl PredefinedTable {
    /// Index the generated table `data` (header `P2CV` or `P2VR`).
    pub(super) fn new(data: &[u8]) -> Self {
        if data.starts_with(b"P2VR") {
            Self::ranges(data)
        } else {
            Self::codes(data)
        }
    }

    fn codes(data: &[u8]) -> Self {
        let mut entries: Vec<(u16, char)> = Vec::new();
        let mut position = 8;
        let (mut code, mut text) = (0_u32, 0_u32);
        let mut seen = None;
        while let Some((code_delta, after)) = super::read_varint(data, position) {
            position = after;
            let Some((zigzag, after)) = super::read_varint(data, position) else {
                break;
            };
            position = after;
            let Some(next_code) = code.checked_add(code_delta) else {
                break;
            };
            code = next_code;
            let delta = i64::from(zigzag >> 1) ^ -i64::from(zigzag & 1);
            let Some(next_text) = i64::from(text)
                .checked_add(delta)
                .and_then(|value| u32::try_from(value).ok())
            else {
                break;
            };
            text = next_text;
            let Ok(key) = u16::try_from(code) else {
                break;
            };
            if seen != Some(key) {
                seen = Some(key);
                if let Some(character) = core::char::from_u32(text) {
                    entries.push((key, character));
                }
            }
        }
        Self::Codes(entries)
    }

    fn ranges(data: &[u8]) -> Self {
        let Some(header) = data.get(6..8) else {
            return Self::Ranges(Vec::new());
        };
        let count = usize::from(u16::from_be_bytes([header[0], header[1]]));
        let mut intervals: Vec<(u32, u32)> = Vec::new();
        let mut position = 8;
        let mut start = 0_u32;
        for _ in 0..count {
            let Some((delta, after)) = super::read_varint(data, position) else {
                break;
            };
            position = after;
            let Some((length, after)) = super::read_varint(data, position) else {
                break;
            };
            position = after;
            start = start.saturating_add(delta);
            let end = start.saturating_add(length);
            match intervals.last_mut() {
                Some(last) if start <= last.1 => last.1 = last.1.max(end),
                _ => intervals.push((start, end)),
            }
        }
        Self::Ranges(intervals)
    }

    /// Whether a merged interval list covers `code`.
    pub(super) fn covers(intervals: &[(u32, u32)], code: u32) -> bool {
        let index = intervals.partition_point(|&(start, _)| start <= code);
        index > 0 && code < intervals[index - 1].1
    }
}

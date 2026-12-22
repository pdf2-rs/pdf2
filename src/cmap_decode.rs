//! Hex/token scanning and text building for `/ToUnicode` CMaps.

use alloc::string::String;

use crate::error::{Error, Result};

/// A mapped text value, stored inline when short so a large CMap does not
/// allocate one heap string per entry.
#[derive(Debug, Clone)]
pub(super) enum Text {
    Inline { len: u8, bytes: [u8; 15] },
    Heap(String),
}

impl Text {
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

/// Decode a hex token's digits: UTF-16BE when the byte count is even, bytes as
/// Latin-1 when odd (some writers emit one byte where the standard asks for two).
pub(super) fn decode(digits: &[u8], byte_count: usize) -> Text {
    let mut builder = TextBuilder::new();
    if byte_count % 2 == 1 {
        for byte in HexBytes::new(digits).take(byte_count) {
            builder.push(char::from(byte));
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

pub(super) fn pack(digits: &[u8]) -> u32 {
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
            return Some(match byte {
                b'0'..=b'9' => byte - b'0',
                b'a'..=b'f' => byte - b'a' + 10,
                b'A'..=b'F' => byte - b'A' + 10,
                _ => return None,
            });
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

    pub(super) fn next_token(&mut self) -> Result<Option<Token<'a>>> {
        loop {
            let Some(&byte) = self.data.get(self.position) else {
                return Ok(None);
            };
            match byte {
                b'%' => {
                    while self
                        .data
                        .get(self.position)
                        .is_some_and(|&byte| byte != b'\n')
                    {
                        self.position += 1;
                    }
                }
                b'<' => {
                    // `<<` opens a PostScript dictionary; only a single `<`
                    // starts a hex string this module needs.
                    if self.data.get(self.position + 1) == Some(&b'<') {
                        self.position += 2;
                        continue;
                    }
                    self.position += 1;
                    let start = self.position;
                    let mut digits = 0_usize;
                    loop {
                        let Some(&byte) = self.data.get(self.position) else {
                            return Err(Error::malformed("unterminated hex string"));
                        };
                        self.position += 1;
                        match byte {
                            b'>' => break,
                            b'0'..=b'9' | b'a'..=b'f' | b'A'..=b'F' => digits += 1,
                            byte if is_space(byte) => {}
                            _ => return Err(Error::malformed("a hex string with a stray byte")),
                        }
                    }
                    if !digits.is_multiple_of(2) {
                        return Err(Error::malformed("a hex string with an odd digit count"));
                    }
                    let end = self.position - 1;
                    return Ok(Some(Token::Hex {
                        digits: &self.data[start..end],
                        len: digits / 2,
                    }));
                }
                b'[' => {
                    self.position += 1;
                    return Ok(Some(Token::ArrayOpen));
                }
                b']' => {
                    self.position += 1;
                    return Ok(Some(Token::ArrayClose));
                }
                b'{' | b'}' | b')' | b'(' | b'>' => {
                    // Braces, literal strings and stray closers carry nothing this
                    // module reads; `<<` and `>>` are consumed a byte at a time.
                    self.position += 1;
                }
                byte if is_space(byte) => self.position += 1,
                _ => {
                    let start = self.position;
                    while self
                        .data
                        .get(self.position)
                        .is_some_and(|&byte| !is_space(byte) && !is_special(byte))
                    {
                        self.position += 1;
                    }
                    if start == self.position {
                        return Err(Error::malformed("stray byte in a /ToUnicode CMap"));
                    }
                    return Ok(Some(Token::Keyword(&self.data[start..self.position])));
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

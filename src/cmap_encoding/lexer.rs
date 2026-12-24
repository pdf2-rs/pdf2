//! Byte-level lexer for the parts of an encoding CMap the parser reads.

use alloc::vec::Vec;

use crate::error::{Error, Result};
use crate::lexer::{HEX_DIGITS, INVALID_HEX, hex_value, is_delimiter, is_whitespace};

pub(super) enum Token {
    Hex(Vec<u8>),
    Name(Vec<u8>),
    Integer(i64),
    Keyword(Vec<u8>),
}

/// A byte-level lexer for the parts of an encoding CMap this module reads.
pub(super) struct Lexer<'a> {
    data: &'a [u8],
    position: usize,
}

impl<'a> Lexer<'a> {
    pub(super) fn new(data: &'a [u8]) -> Self {
        Self { data, position: 0 }
    }

    pub(super) fn next_token(&mut self) -> Result<Option<Token>> {
        loop {
            let Some(&byte) = self.data.get(self.position) else {
                return Ok(None);
            };
            match byte {
                b'%' => {
                    while let Some(&byte) = self.data.get(self.position) {
                        self.position += 1;
                        if byte == b'\n' || byte == b'\r' {
                            break;
                        }
                    }
                }
                byte if is_whitespace(byte) => self.position += 1,
                b'<' => {
                    if self.data.get(self.position + 1) == Some(&b'<') {
                        self.position += 2;
                        continue;
                    }
                    self.position += 1;
                    let start = self.position;
                    // Most tokens are one run of hex digits ending in `>`: pack
                    // the pairs straight from the input, with no nibble buffer
                    // and no second pass over the token.
                    let mut scan = start;
                    while let Some(&byte) = self.data.get(scan) {
                        if byte.is_ascii_hexdigit() {
                            scan += 1;
                        } else {
                            break;
                        }
                    }
                    if self.data.get(scan) == Some(&b'>') {
                        let digits = &self.data[start..scan];
                        if !digits.len().is_multiple_of(2) {
                            return Err(Error::malformed("a hex string with an odd digit count"));
                        }
                        let mut bytes = Vec::with_capacity(digits.len() / 2);
                        for pair in digits.as_chunks::<2>().0 {
                            bytes.push(
                                (HEX_DIGITS[usize::from(pair[0])] << 4)
                                    | HEX_DIGITS[usize::from(pair[1])],
                            );
                        }
                        self.position = scan + 1;
                        return Ok(Some(Token::Hex(bytes)));
                    }
                    // Embedded whitespace keeps the general loop, still packing
                    // each pair directly instead of staging every nibble.
                    let mut bytes = Vec::new();
                    let mut high = None;
                    loop {
                        let Some(&byte) = self.data.get(self.position) else {
                            return Err(Error::malformed("unterminated hex string"));
                        };
                        self.position += 1;
                        if byte == b'>' {
                            break;
                        }
                        let value = HEX_DIGITS[usize::from(byte)];
                        if value == INVALID_HEX {
                            if !is_whitespace(byte) {
                                return Err(Error::malformed(
                                    "an encoding CMap hex string with a stray byte",
                                ));
                            }
                        } else if let Some(high) = high.take() {
                            bytes.push((high << 4) | value);
                        } else {
                            high = Some(value);
                        }
                    }
                    if high.is_some() {
                        return Err(Error::malformed("a hex string with an odd digit count"));
                    }
                    return Ok(Some(Token::Hex(bytes)));
                }
                b'>' => {
                    if self.data.get(self.position + 1) == Some(&b'>') {
                        self.position += 2;
                        continue;
                    }
                    return Err(Error::malformed("a stray '>' in an encoding CMap"));
                }
                b'/' => {
                    self.position += 1;
                    let mut name = Vec::new();
                    while let Some(&byte) = self.data.get(self.position) {
                        if is_whitespace(byte) || is_delimiter(byte) {
                            break;
                        }
                        if byte == b'#' {
                            let high = self
                                .data
                                .get(self.position + 1)
                                .copied()
                                .and_then(hex_value)
                                .ok_or_else(|| Error::malformed("a bad name escape"))?;
                            let low = self
                                .data
                                .get(self.position + 2)
                                .copied()
                                .and_then(hex_value)
                                .ok_or_else(|| Error::malformed("a bad name escape"))?;
                            name.push((high << 4) | low);
                            self.position += 3;
                        } else {
                            name.push(byte);
                            self.position += 1;
                        }
                    }
                    if name.is_empty() {
                        return Err(Error::malformed("an empty name in an encoding CMap"));
                    }
                    return Ok(Some(Token::Name(name)));
                }
                b'(' => {
                    self.position += 1;
                    let mut depth = 1_usize;
                    while depth > 0 {
                        let Some(&byte) = self.data.get(self.position) else {
                            return Err(Error::malformed("unterminated string in a CMap"));
                        };
                        self.position += 1;
                        match byte {
                            b'\\' => self.position += 1,
                            b'(' => depth += 1,
                            b')' => depth -= 1,
                            _ => {}
                        }
                    }
                }
                b')' | b'{' | b'}' | b'[' | b']' => self.position += 1,
                b'+' | b'-' | b'0'..=b'9' => {
                    let start = self.position;
                    self.position += 1;
                    while let Some(&byte) = self.data.get(self.position) {
                        if is_whitespace(byte) || is_delimiter(byte) {
                            break;
                        }
                        self.position += 1;
                    }
                    let text = &self.data[start..self.position];
                    match parse_integer(text) {
                        Some(value) => return Ok(Some(Token::Integer(value))),
                        None => return Ok(Some(Token::Keyword(text.to_vec()))),
                    }
                }
                _ => {
                    let start = self.position;
                    while let Some(&byte) = self.data.get(self.position) {
                        if is_whitespace(byte) || is_delimiter(byte) {
                            break;
                        }
                        self.position += 1;
                    }
                    if start == self.position {
                        return Err(Error::malformed("stray byte in an encoding CMap"));
                    }
                    return Ok(Some(Token::Keyword(
                        self.data[start..self.position].to_vec(),
                    )));
                }
            }
        }
    }
}

fn parse_integer(bytes: &[u8]) -> Option<i64> {
    let (negative, digits) = match bytes.first()? {
        b'-' => (true, &bytes[1..]),
        b'+' => (false, &bytes[1..]),
        _ => (false, bytes),
    };
    if digits.is_empty() {
        return None;
    }
    let mut value = 0_i64;
    for &byte in digits {
        if !byte.is_ascii_digit() {
            return None;
        }
        value = value.checked_mul(10)?.checked_add(i64::from(byte - b'0'))?;
    }
    if negative {
        value.checked_neg()
    } else {
        Some(value)
    }
}

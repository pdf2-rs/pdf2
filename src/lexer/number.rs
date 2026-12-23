//! Numeric literal parsing for the PDF tokenizer.

use alloc::string::String;

use super::Token;
use crate::error::{Error, Result};

/// Classify a run of regular characters starting with a digit, sign or dot.
///
/// Lenient where readers are lenient (`3.` and `.5` parse as reals) and strict
/// where laxness would hide corruption (`1.2.3` is an error).
pub(super) fn parse_number(text: &[u8]) -> Result<Token> {
    // The common case is a plain decimal integer: read its digits directly
    // instead of paying for UTF-8 validation, the dot scan and `str::parse`
    // on every number in a large page tree or object stream.
    if let Some(value) = parse_plain_integer(text) {
        return Ok(Token::Integer(value));
    }
    let invalid = || Error::InvalidNumber {
        text: String::from_utf8_lossy(text).into_owned(),
    };
    let text_str = core::str::from_utf8(text).map_err(|_| invalid())?;
    let has_dot = text.contains(&b'.');
    let mut dots = 0;
    for (index, byte) in text.iter().enumerate() {
        match byte {
            b'+' | b'-' if index == 0 => {}
            b'.' => {
                dots += 1;
                if dots > 1 {
                    return Err(invalid());
                }
            }
            b'0'..=b'9' => {}
            _ => return Err(invalid()),
        }
    }
    if has_dot {
        text_str
            .parse::<f64>()
            .map(Token::Real)
            .map_err(|_| invalid())
    } else {
        match text_str.parse::<i64>() {
            Ok(value) => Ok(Token::Integer(value)),
            // PDF has no exponent syntax, but writers emit oversized numeric
            // literals (for example a float maximum written without a decimal
            // point). A finite out-of-i64 run is still a number to every reader;
            // keep it as a real rather than rejecting the whole document.
            Err(_) => text_str
                .parse::<f64>()
                .ok()
                .filter(|value| value.is_finite())
                .map(Token::Real)
                .ok_or_else(invalid),
        }
    }
}

/// Parse a run of decimal digits with an optional leading sign as an `i64`.
///
/// Returns `None` for anything else — a real, an invalid literal or a value
/// outside `i64` — so the generic path keeps its exact results and errors.
pub(super) fn parse_plain_integer(text: &[u8]) -> Option<i64> {
    let (negative, digits) = match text.first() {
        Some(b'-') => (true, &text[1..]),
        Some(b'+') => (false, &text[1..]),
        _ => (false, text),
    };
    if digits.is_empty() {
        return None;
    }
    let mut magnitude = 0_u64;
    for &byte in digits {
        if !byte.is_ascii_digit() {
            return None;
        }
        magnitude = magnitude
            .checked_mul(10)?
            .checked_add(u64::from(byte - b'0'))?;
    }
    if negative {
        if magnitude == (i64::MAX as u64) + 1 {
            Some(i64::MIN)
        } else {
            i64::try_from(magnitude).ok().map(|value| -value)
        }
    } else {
        i64::try_from(magnitude).ok()
    }
}

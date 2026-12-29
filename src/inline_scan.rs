//! Scanning inline images (`BI` / `ID` / `EI`) in a content stream.
//!
//! Inline images live entirely inside the content stream: an abridged
//! dictionary after `BI`, one whitespace byte after `ID`, then image data up
//! to the closing `EI` operator (§8.9.7). The scanner normalizes abbreviated
//! dictionary keys and values to their full PDF names so callers can read the
//! dictionary like any other image dictionary.

use alloc::vec::Vec;

use crate::error::{Error, Result};
use crate::lexer::Token;
use crate::lexer::{is_delimiter, is_whitespace};
use crate::object::{Dictionary, Object};
use crate::parser::Parser;

/// Most inline images one content stream may carry before it is refused.
pub const MAX_INLINE_IMAGES: usize = 4096;

/// One inline image found in a content stream: its normalized dictionary and
/// the byte range of its payload within that stream.
#[derive(Debug, Clone, PartialEq)]
pub struct InlineImage {
    /// The inline image dictionary with abbreviated keys and values
    /// normalized to their full PDF names.
    pub dict: Dictionary,
    /// Offset of the first payload byte in the content stream.
    pub start: usize,
    /// Offset one past the payload bytes. For an unfiltered image this is the
    /// computed sample length when the dictionary determines it, otherwise
    /// trailing whitespace before `EI` is excluded; a filtered payload keeps
    /// every byte up to the closing `EI`, because compressed data may end in
    /// a whitespace byte.
    pub end: usize,
}

/// Scan a page's content stream for inline images, returning each image's
/// dictionary and payload range.
///
/// Dictionaries have abbreviated keys and values normalized to their full PDF
/// names. A malformed stream, an inline dictionary without `ID`, a dictionary
/// key that is not a name, an inline image without a closing `EI`, or more than
/// [`MAX_INLINE_IMAGES`] inline images is refused.
pub fn inline_images(content: &[u8]) -> Result<Vec<InlineImage>> {
    let mut parser = Parser::new(content);
    let mut images = Vec::new();
    loop {
        let token = parser.next_token()?;
        match token {
            Token::Eof => break,
            Token::Keyword(keyword) if keyword == b"BI" => {
                if images.len() >= MAX_INLINE_IMAGES {
                    return Err(Error::TooMany {
                        what: "inline images in a content stream",
                        limit: MAX_INLINE_IMAGES,
                    });
                }
                images.push(scan_inline(&mut parser)?);
            }
            _ => {}
        }
    }
    Ok(images)
}

/// Scan a page's content stream for inline images.
///
/// Returns each inline image's dictionary with abbreviated keys and values
/// normalized to their full PDF names. A malformed stream, an inline
/// dictionary without `ID`, a dictionary key that is not a name, or an inline
/// image without a closing `EI` is refused.
pub fn inline_image_dicts(content: &[u8]) -> Result<Vec<Dictionary>> {
    Ok(inline_images(content)?
        .into_iter()
        .map(|image| image.dict)
        .collect())
}

/// Skip an inline image whose `BI` keyword was just consumed.
///
/// Returns `false` when the dictionary or closing `EI` cannot be found; the
/// caller abandons the scan rather than guessing at the data boundary.
pub fn skip_inline_image(parser: &mut Parser<'_>) -> bool {
    read_inline_image(parser).is_some()
}

/// Parse an inline image dictionary whose `BI` keyword was just consumed, skip
/// its data to the closing `EI`, and return the normalized dictionary with the
/// number of data bytes between `ID` and the whitespace before `EI`.
pub fn read_inline_image(parser: &mut Parser<'_>) -> Option<(Dictionary, usize)> {
    let mut dict = Dictionary::new();
    loop {
        match parser.next_token() {
            Ok(Token::Keyword(keyword)) if keyword == b"ID" => break,
            Ok(Token::Name(key)) => {
                let value = parser.parse_object().ok()?;
                let key = inline_key(&key).to_vec();
                let value = normalize_inline_value(&key, value);
                dict.insert(key, value);
            }
            _ => return None,
        }
    }
    let content = parser.content();
    let start = data_start(content, parser.raw_position());
    let (end, after) = inline_end(content, start, &dict)?;
    parser.seek(after);
    let mut data_end = end;
    while data_end > start && is_whitespace(content[data_end - 1]) {
        data_end -= 1;
    }
    Some((dict, data_end - start))
}

/// Parse one inline image's dictionary and payload range.
fn scan_inline(parser: &mut Parser<'_>) -> Result<InlineImage> {
    let mut dict = Dictionary::new();
    loop {
        let token = parser.next_token()?;
        match token {
            Token::Eof => {
                return Err(Error::malformed(
                    "an inline image dictionary without an ID keyword",
                ));
            }
            Token::Keyword(keyword) if keyword == b"ID" => break,
            Token::Name(key) => {
                let value = parser.parse_object()?;
                let key = inline_key(&key).to_vec();
                let value = normalize_inline_value(&key, value);
                dict.insert(key, value);
            }
            _ => {
                return Err(Error::malformed(
                    "an inline image dictionary key that is not a name",
                ));
            }
        }
    }
    let content = parser.content();
    let start = data_start(content, parser.raw_position());
    let Some((end, after)) = inline_end(content, start, &dict) else {
        return Err(Error::malformed("an inline image without a closing EI"));
    };
    parser.seek(after);
    Ok(InlineImage { dict, start, end })
}

/// The inline image dictionary's abbreviated keys mapped to their full names.
fn inline_key(name: &[u8]) -> &[u8] {
    match name {
        b"W" => b"Width",
        b"H" => b"Height",
        b"BPC" => b"BitsPerComponent",
        b"CS" => b"ColorSpace",
        b"F" => b"Filter",
        b"DP" => b"DecodeParms",
        b"IM" => b"ImageMask",
        b"I" => b"Interpolate",
        b"L" => b"Length",
        b"D" => b"Decode",
        other => other,
    }
}

/// Map inline color-space and filter abbreviations to their full PDF names.
fn normalize_inline_value(key: &[u8], value: Object) -> Object {
    match key {
        b"ColorSpace" => match value {
            Object::Name(name) => Object::Name(inline_color_space(&name)),
            Object::Array(mut items) => {
                if let Some(Object::Name(name)) = items.first_mut() {
                    *name = inline_color_space(name);
                }
                Object::Array(items)
            }
            other => other,
        },
        b"Filter" => match value {
            Object::Name(name) => Object::Name(inline_filter(&name)),
            Object::Array(items) => Object::Array(
                items
                    .into_iter()
                    .map(|item| match item {
                        Object::Name(name) => Object::Name(inline_filter(&name)),
                        other => other,
                    })
                    .collect(),
            ),
            other => other,
        },
        _ => value,
    }
}

fn inline_color_space(name: &[u8]) -> Vec<u8> {
    let mapped: &[u8] = match name {
        b"G" => b"DeviceGray",
        b"RGB" => b"DeviceRGB",
        b"CMYK" => b"DeviceCMYK",
        b"I" => b"Indexed",
        other => other,
    };
    mapped.to_vec()
}

fn inline_filter(name: &[u8]) -> Vec<u8> {
    let mapped: &[u8] = match name {
        b"Fl" => b"FlateDecode",
        b"LZW" => b"LZWDecode",
        b"A85" => b"ASCII85Decode",
        b"AHx" => b"ASCIIHexDecode",
        b"RL" => b"RunLengthDecode",
        b"CCF" => b"CCITTFaxDecode",
        b"DCT" => b"DCTDecode",
        b"JPX" => b"JPXDecode",
        b"JBIG2" => b"JBIG2Decode",
        other => other,
    };
    mapped.to_vec()
}

/// The data after `ID` starts after one whitespace byte (CRLF counts as one).
fn data_start(content: &[u8], raw: usize) -> usize {
    let mut start = raw.min(content.len());
    if content.get(start).is_some_and(|byte| is_whitespace(*byte)) {
        let was_cr = content[start] == b'\r';
        start += 1;
        if was_cr && content.get(start) == Some(&b'\n') {
            start += 1;
        }
    }
    start
}

/// The offset one past the payload and of the token after `EI`.
fn inline_end(content: &[u8], start: usize, dict: &Dictionary) -> Option<(usize, usize)> {
    if let Some(Object::Integer(length)) = dict.get(b"Length")
        && *length >= 0
        && let Ok(length) = usize::try_from(*length)
        && let Some(candidate) = start.checked_add(length)
        && candidate <= content.len()
    {
        if let Some(after) = ei_after_whitespace(content, candidate) {
            return Some((candidate, after));
        }
        if let Some(offset) = find_operator(&content[candidate..], b"EI") {
            let end = candidate + offset;
            return Some((end, end + 2));
        }
    }
    if !has_filter(dict)
        && let Some(expected) = expected_unfiltered_bytes(dict)
        && let Some(end) = start.checked_add(expected)
        && end <= content.len()
        && let Some(after) = ei_after_whitespace(content, end)
    {
        return Some((end, after));
    }
    let offset = find_operator(content.get(start..)?, b"EI")?;
    let end = start + offset;
    Some((end, end + 2))
}

/// Whether the inline dictionary names a filter (even an empty array is not
/// unfiltered; only an absent or null `/Filter` is).
fn has_filter(dict: &Dictionary) -> bool {
    matches!(
        dict.get(b"Filter"),
        Some(Object::Name(_) | Object::Array(_))
    )
}

/// The unfiltered sample bytes the image dictionary declares, for the device
/// direct and `/Indexed` colour spaces this scanner can size.
fn expected_unfiltered_bytes(dict: &Dictionary) -> Option<usize> {
    let mask = matches!(dict.get(b"ImageMask"), Some(Object::Boolean(true)));
    let width = positive_integer(dict, b"Width")?;
    let height = positive_integer(dict, b"Height")?;
    let (components, bits) = if mask {
        (1usize, 1usize)
    } else {
        let bits = dict
            .get(b"BitsPerComponent")
            .and_then(Object::as_integer)
            .unwrap_or(8);
        let bits = usize::try_from(bits).ok()?;
        if !matches!(bits, 1 | 2 | 4 | 8 | 16) {
            return None;
        }
        (components_of(dict.get(b"ColorSpace"))?, bits)
    };
    let row_bits = width.checked_mul(components)?.checked_mul(bits)?;
    let row_bytes = row_bits.checked_add(7)? / 8;
    row_bytes.checked_mul(height)
}

fn positive_integer(dict: &Dictionary, key: &[u8]) -> Option<usize> {
    let value = dict.get(key)?.as_integer()?;
    usize::try_from(value).ok().filter(|value| *value > 0)
}

fn components_of(object: Option<&Object>) -> Option<usize> {
    match object? {
        Object::Name(name) => match name.as_slice() {
            b"DeviceGray" | b"G" | b"CalGray" => Some(1),
            b"DeviceRGB" | b"RGB" | b"CalRGB" => Some(3),
            b"DeviceCMYK" | b"CMYK" => Some(4),
            b"Indexed" | b"I" | b"Lab" => Some(1),
            _ => None,
        },
        Object::Array(items) => match items.first()?.as_name()? {
            b"Indexed" | b"I" | b"Separation" => Some(1),
            b"CalRGB" | b"DeviceRGB" | b"RGB" => Some(3),
            b"CalGray" | b"DeviceGray" | b"G" => Some(1),
            b"DeviceCMYK" | b"CMYK" => Some(4),
            b"DeviceN" => items.get(1).and_then(Object::as_array).map(<[Object]>::len),
            _ => None,
        },
        _ => None,
    }
}

/// The offset just past `EI` when only whitespace separates it from `from`.
fn ei_after_whitespace(content: &[u8], from: usize) -> Option<usize> {
    let mut at = from;
    while at < content.len() && is_whitespace(content[at]) {
        at += 1;
    }
    if content.get(at) == Some(&b'E') && content.get(at + 1) == Some(&b'I') {
        let after = at + 2;
        let separated =
            after >= content.len() || is_whitespace(content[after]) || is_delimiter(content[after]);
        if separated {
            return Some(after);
        }
    }
    None
}

/// Find `needle` as a whole operator: bounded by whitespace or delimiters.
fn find_operator(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    let mut index = 0;
    while index + needle.len() <= haystack.len() {
        if &haystack[index..index + needle.len()] == needle {
            let before_ok = index == 0
                || is_whitespace(haystack[index - 1])
                || is_delimiter(haystack[index - 1]);
            let after = index + needle.len();
            let after_ok = after >= haystack.len()
                || is_whitespace(haystack[after])
                || is_delimiter(haystack[after]);
            if before_ok && after_ok {
                return Some(index);
            }
        }
        index += 1;
    }
    None
}

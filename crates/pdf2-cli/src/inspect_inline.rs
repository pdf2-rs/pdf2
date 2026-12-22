//! Inline image dictionary scanning for `pdf2 images`.

use pdf2::{Dictionary, Object, Parser, Token};

use crate::args::{Failure, Run};
use crate::commands::{at, display};

/// Scan a page's content stream for inline images and return their dictionaries
/// with abbreviated keys and values normalized to their full PDF names.
pub(crate) fn inline_dicts(
    run: &Run,
    content: &[u8],
    page_number: usize,
) -> Result<Vec<Dictionary>, Failure> {
    let mut parser = Parser::new(content);
    let mut dicts = Vec::new();
    loop {
        let token = parser.next_token().map_err(|error| at(run, error))?;
        match token {
            Token::Eof => break,
            Token::Keyword(keyword) if keyword == b"BI" => {
                dicts.push(scan_inline(&mut parser, run, page_number)?);
            }
            _ => {}
        }
    }
    Ok(dicts)
}

/// Skip an inline image whose `BI` keyword was just consumed.
///
/// Returns false when the dictionary or closing `EI` cannot be found; the
/// caller abandons the scan rather than guessing at the data boundary.
pub(crate) fn skip_inline_image(parser: &mut Parser<'_>) -> bool {
    read_inline_image(parser).is_some()
}

/// Parse an inline image dictionary whose `BI` keyword was just consumed, skip
/// its data to the closing `EI`, and return the normalized dictionary with the
/// number of data bytes between `ID` and the whitespace before `EI`.
pub(crate) fn read_inline_image(parser: &mut Parser<'_>) -> Option<(Dictionary, usize)> {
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
    while data_end > start && pdf2::lexer::is_whitespace(content[data_end - 1]) {
        data_end -= 1;
    }
    Some((dict, data_end - start))
}

/// Parse one inline image's dictionary and skip its data to the closing `EI`.
fn scan_inline(
    parser: &mut Parser<'_>,
    run: &Run,
    page_number: usize,
) -> Result<Dictionary, Failure> {
    let what = format!("page {page_number} inline image");
    let mut dict = Dictionary::new();
    loop {
        let token = parser.next_token().map_err(|error| at(run, error))?;
        match token {
            Token::Eof => {
                return Err(Failure::input(format!(
                    "{}: {what} has no ID keyword",
                    display(run)
                )));
            }
            Token::Keyword(keyword) if keyword == b"ID" => break,
            Token::Name(key) => {
                let value = parser.parse_object().map_err(|error| at(run, error))?;
                let key = inline_key(&key).to_vec();
                let value = normalize_inline_value(&key, value);
                dict.insert(key, value);
            }
            _ => {
                return Err(Failure::input(format!(
                    "{}: {what} dictionary key is not a name",
                    display(run)
                )));
            }
        }
    }
    let content = parser.content();
    let start = data_start(content, parser.raw_position());
    let Some((_end, after)) = inline_end(content, start, &dict) else {
        return Err(Failure::input(format!(
            "{}: {what} has no closing EI",
            display(run)
        )));
    };
    parser.seek(after);
    Ok(dict)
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
    if content
        .get(start)
        .is_some_and(|byte| pdf2::lexer::is_whitespace(*byte))
    {
        let was_cr = content[start] == b'\r';
        start += 1;
        if was_cr && content.get(start) == Some(&b'\n') {
            start += 1;
        }
    }
    start
}

/// The offset of the closing `EI` and of the token after it.
fn inline_end(content: &[u8], start: usize, dict: &Dictionary) -> Option<(usize, usize)> {
    if let Some(Object::Integer(length)) = dict.get(b"Length")
        && *length >= 0
        && let Ok(length) = usize::try_from(*length)
        && let Some(candidate) = start.checked_add(length)
        && candidate <= content.len()
        && let Some(offset) = find_operator(&content[candidate..], b"EI")
    {
        let end = candidate + offset;
        return Some((end, end + 2));
    }
    let offset = find_operator(content.get(start..)?, b"EI")?;
    let end = start + offset;
    Some((end, end + 2))
}

/// Find `needle` as a whole operator: bounded by whitespace or delimiters.
fn find_operator(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    let mut index = 0;
    while index + needle.len() <= haystack.len() {
        if &haystack[index..index + needle.len()] == needle {
            let before_ok = index == 0
                || pdf2::lexer::is_whitespace(haystack[index - 1])
                || pdf2::lexer::is_delimiter(haystack[index - 1]);
            let after = index + needle.len();
            let after_ok = after >= haystack.len()
                || pdf2::lexer::is_whitespace(haystack[after])
                || pdf2::lexer::is_delimiter(haystack[after]);
            if before_ok && after_ok {
                return Some(index);
            }
        }
        index += 1;
    }
    None
}

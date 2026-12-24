//! Classic `xref` table reader.
//!
//! The token parser does one [`crate::lexer::Token`] allocation per entry for
//! the `n`/`f` keyword and parses both integers through the generic number
//! path. A large table is tens of thousands of entries, so the common syntax
//! (decimal numbers and `n`/`f` separated by whitespace) is read directly from
//! the bytes; anything else falls back to the token parser, which remains the
//! semantic reference for errors and unusual input.

mod digits;

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use digits::{eight_digits, four_digits, two_digits};

use crate::document::{DEFAULT_OBJECT_LIMIT, XrefEntry};
use crate::error::{Error, Result};
use crate::lexer::{Token, is_regular, is_whitespace};
use crate::object::{Dictionary, Object};
use crate::parser::Parser;

/// Most entries one classic table or any of its subsections may declare,
/// matching the cross-reference stream ceiling and the default object budget.
const MAX_XREF_ENTRIES: usize = DEFAULT_OBJECT_LIMIT;

/// Parse the cross-reference section at `offset` when it is a classic table.
///
/// Returns `None` when the first token is not the `xref` keyword, leaving the
/// caller to read a cross-reference stream or report an error through its
/// token path.
pub(crate) fn parse_classic(
    data: &[u8],
    offset: usize,
) -> Option<Result<(BTreeMap<u32, XrefEntry>, Dictionary)>> {
    let slice = data.get(offset..)?;
    let start = skip_trivia(slice, 0);
    let mut end = start;
    while end < slice.len() && is_regular(slice[end]) {
        end += 1;
    }
    if &slice[start..end] != b"xref" {
        return None;
    }
    Some(parse_table(data, offset, slice, end))
}

/// Parse a classic table whose `xref` keyword the caller already consumed as a
/// token.
pub(crate) fn parse_with_parser(
    data: &[u8],
    offset: usize,
    parser: Parser<'_>,
) -> Result<(BTreeMap<u32, XrefEntry>, Dictionary)> {
    parse_generic(data, offset, parser)
}

fn malformed(what: &'static str, offset: usize) -> Error {
    Error::Malformed {
        what,
        offset: Some(offset),
    }
}

/// A classic table's entries collected in reading order before the map is
/// built in one bulk pass.
///
/// A table is written with increasing object numbers, so a `BTreeMap` built
/// from the finished vector takes the sorted bulk-build path instead of one
/// tree search and node split per row — on a 65 000-object table that is most
/// of the open time. A repeated or out-of-order number falls back to a stable
/// sort plus dedup that keeps the first entry, the same `entry().or_insert()`
/// semantics the per-row insert had.
pub(crate) struct XrefBuilder {
    entries: Vec<(u32, XrefEntry)>,
    sorted: bool,
}

impl XrefBuilder {
    pub(crate) fn new() -> Self {
        Self {
            entries: Vec::new(),
            sorted: true,
        }
    }

    pub(crate) fn reserve(&mut self, additional: usize) {
        self.entries.reserve(additional);
    }

    pub(crate) fn insert(&mut self, number: u32, entry: XrefEntry) {
        if let Some(&(last, _)) = self.entries.last()
            && number <= last
        {
            self.sorted = false;
        }
        self.entries.push((number, entry));
    }

    pub(crate) fn finish(mut self) -> BTreeMap<u32, XrefEntry> {
        if !self.sorted {
            // Stable sort keeps equal numbers in reading order, so dedup drops
            // the later duplicates and the first stays, as `or_insert` did.
            self.entries.sort_by_key(|(number, _)| *number);
            self.entries.dedup_by_key(|(number, _)| *number);
        }
        self.entries.into_iter().collect()
    }
}

/// Read the `xref` table at `slice[..]`, starting just past the keyword at
/// `keyword_end`.
fn parse_table(
    data: &[u8],
    offset: usize,
    slice: &[u8],
    keyword_end: usize,
) -> Result<(BTreeMap<u32, XrefEntry>, Dictionary)> {
    let mut entries = XrefBuilder::new();
    let mut declared = 0usize;
    let mut pos = keyword_end;
    loop {
        pos = skip_trivia(slice, pos);
        let Some(&byte) = slice.get(pos) else {
            return Err(malformed("cross-reference table without a trailer", offset));
        };
        if byte.is_ascii_digit() {
            let Some((first_value, next)) = read_digits(slice, pos) else {
                return fallback(data, offset, slice, keyword_end);
            };
            pos = skip_trivia(slice, next);
            if !starts_digits(slice, pos) {
                return fallback(data, offset, slice, keyword_end);
            }
            let Some((count_value, next)) = read_digits(slice, pos) else {
                return fallback(data, offset, slice, keyword_end);
            };
            pos = next;
            let Ok(first) = u32::try_from(first_value) else {
                return Err(malformed("cross-reference subsection start", offset));
            };
            let count = usize::try_from(count_value)
                .ok()
                .filter(|count| *count <= data.len())
                .ok_or_else(|| malformed("cross-reference subsection count", offset))?;
            declared = declared
                .checked_add(count)
                .filter(|total| *total <= MAX_XREF_ENTRIES)
                .ok_or(Error::TooMany {
                    what: "cross-reference entries",
                    limit: MAX_XREF_ENTRIES,
                })?;
            entries.reserve(count);
            for index in 0..count {
                // The canonical table row is exactly 20 bytes: ten digits, a
                // separator, five digits, a separator, `n`/`f`, and a
                // two-character end-of-line. It consumes its own end-of-line,
                // so the next row starts at `pos`; trivia is skipped only
                // when the row does not parse directly.
                let mut canonical = parse_canonical_row(slice, pos);
                if canonical.is_none() {
                    let skipped = skip_trivia(slice, pos);
                    if skipped != pos {
                        pos = skipped;
                        canonical = parse_canonical_row(slice, pos);
                    }
                }
                let (entry_offset, generation_value, in_use) = match canonical {
                    Some((entry_offset, generation_value, in_use, next)) => {
                        pos = next;
                        (entry_offset, generation_value, in_use)
                    }
                    None => {
                        if !starts_digits(slice, pos) {
                            return fallback(data, offset, slice, keyword_end);
                        }
                        let Some((entry_offset, next)) = read_digits(slice, pos) else {
                            return fallback(data, offset, slice, keyword_end);
                        };
                        pos = skip_trivia(slice, next);
                        if !starts_digits(slice, pos) {
                            return fallback(data, offset, slice, keyword_end);
                        }
                        let Some((generation_value, next)) = read_digits(slice, pos) else {
                            return fallback(data, offset, slice, keyword_end);
                        };
                        pos = skip_trivia(slice, next);
                        let kind_start = pos;
                        while pos < slice.len() && is_regular(slice[pos]) {
                            pos += 1;
                        }
                        let kind = &slice[kind_start..pos];
                        match kind {
                            b"n" => (entry_offset, generation_value, true),
                            b"f" => (entry_offset, generation_value, false),
                            _ => return fallback(data, offset, slice, keyword_end),
                        }
                    }
                };
                let generation = u16::try_from(generation_value).unwrap_or(u16::MAX);
                let index = u32::try_from(index)
                    .map_err(|_| malformed("cross-reference subsection count", offset))?;
                let number = first
                    .checked_add(index)
                    .ok_or_else(|| malformed("cross-reference object number", offset))?;
                let entry = if in_use {
                    let offset_value = usize::try_from(entry_offset).map_err(|_| {
                        malformed("cross-reference offset must not be negative", offset)
                    })?;
                    XrefEntry::InUse {
                        offset: offset_value,
                        generation,
                    }
                } else {
                    XrefEntry::Free { generation }
                };
                entries.insert(number, entry);
            }
        } else if byte == b't' {
            let start = pos;
            while pos < slice.len() && is_regular(slice[pos]) {
                pos += 1;
            }
            if &slice[start..pos] != b"trailer" {
                return fallback(data, offset, slice, keyword_end);
            }
            let mut parser = Parser::new(slice);
            parser.seek(pos);
            return match parser.parse_object()? {
                Object::Dictionary(trailer) => Ok((entries.finish(), trailer)),
                _ => Err(malformed("trailer is not a dictionary", offset)),
            };
        } else {
            return fallback(data, offset, slice, keyword_end);
        }
    }
}

fn starts_digits(slice: &[u8], pos: usize) -> bool {
    slice.get(pos).is_some_and(u8::is_ascii_digit)
}

/// Parse one canonical 20-byte cross-reference row at `pos`, returning
/// `(offset, generation, in_use, next_pos)`.
///
/// Only the standard layout (`nnnnnnnnnn ggggg n eol`, where the separators
/// are whitespace and the row ends in two whitespace bytes) is accepted;
/// anything else returns `None` so the caller takes the generic token path.
fn parse_canonical_row(slice: &[u8], pos: usize) -> Option<(i64, i64, bool, usize)> {
    let row = slice.get(pos..pos + 20)?;
    let offset_head = eight_digits(u64::from_le_bytes([
        row[0], row[1], row[2], row[3], row[4], row[5], row[6], row[7],
    ]))?;
    let offset_tail = two_digits(row[8], row[9])?;
    let entry_offset = (offset_head * 100 + offset_tail) as i64;
    let generation_head = four_digits(u32::from_le_bytes([row[11], row[12], row[13], row[14]]))?;
    let generation_tail = u64::from(row[15].wrapping_sub(b'0'));
    if generation_tail > 9 {
        return None;
    }
    let generation = (generation_head * 10 + generation_tail) as i64;
    if !is_whitespace(row[10])
        || !is_whitespace(row[16])
        || !is_whitespace(row[18])
        || !is_whitespace(row[19])
    {
        return None;
    }
    let in_use = match row[17] {
        b'n' => true,
        b'f' => false,
        _ => return None,
    };
    Some((entry_offset, generation, in_use, pos + 20))
}

/// Read one token known to start with a digit: `Some((value, end))` when the
/// whole regular-character run is a decimal integer fitting in `i64`.
fn read_digits(slice: &[u8], pos: usize) -> Option<(i64, usize)> {
    let mut end = pos;
    while end < slice.len() && is_regular(slice[end]) {
        end += 1;
    }
    if end == pos {
        return None;
    }
    let mut value = 0_i64;
    for &byte in &slice[pos..end] {
        if !byte.is_ascii_digit() {
            return None;
        }
        value = value.checked_mul(10)?.checked_add(i64::from(byte - b'0'))?;
    }
    Some((value, end))
}

/// Re-read the table through the token parser from just past `xref`.
fn fallback(
    data: &[u8],
    offset: usize,
    slice: &[u8],
    keyword_end: usize,
) -> Result<(BTreeMap<u32, XrefEntry>, Dictionary)> {
    let mut parser = Parser::new(slice);
    parser.seek(keyword_end);
    parse_generic(data, offset, parser)
}

fn skip_trivia(input: &[u8], mut pos: usize) -> usize {
    loop {
        while pos < input.len() && is_whitespace(input[pos]) {
            pos += 1;
        }
        if input.get(pos) != Some(&b'%') {
            return pos;
        }
        while pos < input.len() && input[pos] != b'\n' && input[pos] != b'\r' {
            pos += 1;
        }
    }
}

/// Read a classic `xref` table; `parser` has already consumed the keyword.
fn parse_generic(
    data: &[u8],
    offset: usize,
    mut parser: Parser<'_>,
) -> Result<(BTreeMap<u32, XrefEntry>, Dictionary)> {
    let mut entries = XrefBuilder::new();
    let mut declared = 0usize;
    loop {
        match parser.peek_token()? {
            Token::Keyword(keyword) if keyword == b"trailer" => {
                parser.next_token()?;
                break;
            }
            Token::Integer(_) => {
                let first = as_integer(parser.next_token()?)?;
                let count = as_integer(parser.next_token()?)?;
                let first = u32::try_from(first)
                    .map_err(|_| malformed("cross-reference subsection start", offset))?;
                // Each entry needs at least three short tokens; refuse counts
                // that cannot possibly fit in the remaining bytes.
                let count = usize::try_from(count)
                    .ok()
                    .filter(|count| *count <= data.len())
                    .ok_or_else(|| malformed("cross-reference subsection count", offset))?;
                declared = declared
                    .checked_add(count)
                    .filter(|total| *total <= MAX_XREF_ENTRIES)
                    .ok_or(Error::TooMany {
                        what: "cross-reference entries",
                        limit: MAX_XREF_ENTRIES,
                    })?;
                entries.reserve(count);
                for index in 0..count {
                    let entry_offset = as_integer(parser.next_token()?)?;
                    let generation = as_integer(parser.next_token()?)?;
                    let kind = match parser.next_token()? {
                        Token::Keyword(kind) => kind,
                        _ => return Err(malformed("cross-reference entry kind", offset)),
                    };
                    if generation < 0 {
                        return Err(malformed("cross-reference generation", offset));
                    }
                    // A free entry's generation is the next one to hand out and
                    // is never used for a lookup, so a writer that says 65536
                    // for the free head (the standard says 65535) is clamped
                    // rather than refused; an in-use entry stays strict.
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let generation = u16::try_from(generation).unwrap_or(u16::MAX);
                    let index = u32::try_from(index)
                        .map_err(|_| malformed("cross-reference subsection count", offset))?;
                    let number = first
                        .checked_add(index)
                        .ok_or_else(|| malformed("cross-reference object number", offset))?;
                    let entry = match kind.as_slice() {
                        b"n" => XrefEntry::InUse {
                            offset: usize::try_from(entry_offset).map_err(|_| {
                                malformed("cross-reference offset must not be negative", offset)
                            })?,
                            generation,
                        },
                        b"f" => XrefEntry::Free { generation },
                        _ => {
                            return Err(malformed(
                                "cross-reference entry kind must be n or f",
                                offset,
                            ));
                        }
                    };
                    entries.insert(number, entry);
                }
            }
            Token::Eof => {
                return Err(malformed("cross-reference table without a trailer", offset));
            }
            _ => return Err(malformed("cross-reference subsection header", offset)),
        }
    }
    let trailer = match parser.parse_object()? {
        Object::Dictionary(trailer) => trailer,
        _ => return Err(malformed("trailer is not a dictionary", offset)),
    };
    Ok((entries.finish(), trailer))
}

fn as_integer(token: Token) -> Result<i64> {
    match token {
        Token::Integer(value) => Ok(value),
        _ => Err(Error::Malformed {
            what: "cross-reference entries must be integers",
            offset: None,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::XrefBuilder;
    use crate::document::XrefEntry;

    #[test]
    fn xref_builder_keeps_first_entry_for_duplicates_and_out_of_order_numbers() {
        let mut builder = XrefBuilder::new();
        builder.insert(
            5,
            XrefEntry::InUse {
                offset: 100,
                generation: 0,
            },
        );
        builder.insert(
            5,
            XrefEntry::InUse {
                offset: 200,
                generation: 0,
            },
        );
        builder.insert(3, XrefEntry::Free { generation: 1 });
        builder.insert(
            3,
            XrefEntry::InUse {
                offset: 300,
                generation: 0,
            },
        );
        let entries = builder.finish();
        assert_eq!(entries.len(), 2);
        assert_eq!(
            entries.get(&5),
            Some(&XrefEntry::InUse {
                offset: 100,
                generation: 0,
            })
        );
        assert_eq!(entries.get(&3), Some(&XrefEntry::Free { generation: 1 }));
    }

    #[test]
    fn xref_builder_builds_sorted_tables_in_order() {
        let mut builder = XrefBuilder::new();
        for number in 0..4 {
            builder.insert(
                number,
                XrefEntry::InUse {
                    offset: number as usize * 10,
                    generation: 0,
                },
            );
        }
        let entries = builder.finish();
        let numbers: Vec<u32> = entries.keys().copied().collect();
        assert_eq!(numbers, vec![0, 1, 2, 3]);
        assert_eq!(
            entries.get(&2),
            Some(&XrefEntry::InUse {
                offset: 20,
                generation: 0,
            })
        );
    }
}

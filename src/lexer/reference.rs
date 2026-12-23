//! Allocation-free lookahead for indirect reference tails and keywords.

use super::{Lexer, is_regular, is_whitespace};
use crate::error::Result;

/// What the leading scan of a content stream found without allocating a token.
///
/// A keyword borrows the input slice; anything else is left for the token
/// parser, which keeps errors and lookahead unchanged.
pub(crate) enum Leading<'a> {
    /// A regular-character run that does not start a number.
    Keyword(&'a [u8]),
    /// The input is exhausted.
    Eof,
    /// A delimiter, string, name or number-like run.
    Other,
}

/// One step of the content-stream interpreter's token loop.
pub(crate) enum ContentItem<'a> {
    /// An operator borrowed from the content stream.
    Operator(&'a [u8]),
    /// End of the content stream.
    Eof,
    /// An operand, which the caller parses as an object.
    Operand,
    /// Tokens were already buffered; fall back to the general token path.
    Buffered,
}

/// Skip whitespace and `%` comments from `pos`, returning the next token's
/// offset.
pub(super) fn skip_trivia_at(input: &[u8], mut pos: usize) -> usize {
    loop {
        while input.get(pos).is_some_and(|b| is_whitespace(*b)) {
            pos += 1;
        }
        if input.get(pos) != Some(&b'%') {
            return pos;
        }
        while input.get(pos).is_some_and(|b| *b != b'\n' && *b != b'\r') {
            pos += 1;
        }
    }
}

impl<'a> Lexer<'a> {
    /// Consume the next token when it is exactly `expected`, returning whether
    /// it matched. Anything else leaves the cursor unchanged for the general
    /// token path, so errors and lookahead stay exactly as before.
    pub(crate) fn take_keyword(&mut self, expected: &[u8]) -> bool {
        if self.peeked.is_some() {
            return false;
        }
        let start = skip_trivia_at(self.input, self.pos);
        let mut end = start;
        while self.input.get(end).is_some_and(|b| is_regular(*b)) {
            end += 1;
        }
        if &self.input[start..end] != expected {
            return false;
        }
        self.pos = end;
        true
    }

    /// Classify the next token as a borrowed keyword, EOF, or something else
    /// left for the token parser.
    pub(crate) fn leading(&mut self) -> Result<Leading<'a>> {
        if self.peeked.is_some() {
            return Ok(Leading::Other);
        }
        let start = skip_trivia_at(self.input, self.pos);
        let mut end = start;
        while self.input.get(end).is_some_and(|b| is_regular(*b)) {
            end += 1;
        }
        if start == end {
            return Ok(if start >= self.input.len() {
                Leading::Eof
            } else {
                Leading::Other
            });
        }
        let text = &self.input[start..end];
        if text
            .first()
            .is_some_and(|b| b.is_ascii_digit() || matches!(*b, b'+' | b'-' | b'.'))
        {
            return Ok(Leading::Other);
        }
        self.pos = end;
        Ok(Leading::Keyword(text))
    }

    /// Consume the `generation R` tail of a reference when it is written as
    /// two plain tokens, returning the generation. Anything the token parser
    /// would read differently (reals, comments, extra lookahead) leaves the
    /// cursor untouched for the caller's general path.
    pub(crate) fn try_reference_tail(&mut self) -> Option<i64> {
        if self.peeked.is_some() {
            return None;
        }
        let start = skip_trivia_at(self.input, self.pos);
        let mut end = start;
        while self.input.get(end).is_some_and(|b| is_regular(*b)) {
            end += 1;
        }
        let text = self.input.get(start..end)?;
        if !text
            .first()
            .is_some_and(|b| b.is_ascii_digit() || matches!(*b, b'+' | b'-'))
        {
            return None;
        }
        let generation = super::number::parse_plain_integer(text)?;
        let keyword_start = skip_trivia_at(self.input, end);
        let mut keyword_end = keyword_start;
        while self.input.get(keyword_end).is_some_and(|b| is_regular(*b)) {
            keyword_end += 1;
        }
        if self.input.get(keyword_start..keyword_end) != Some(b"R".as_slice()) {
            return None;
        }
        self.pos = keyword_end;
        Some(generation)
    }
}

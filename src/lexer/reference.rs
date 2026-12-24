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
#[inline]
pub(super) fn skip_trivia_at(input: &[u8], mut pos: usize) -> usize {
    let len = input.len();
    loop {
        while pos < len && is_whitespace(input[pos]) {
            pos += 1;
        }
        if pos >= len || input[pos] != b'%' {
            return pos;
        }
        pos += 1;
        while pos < len && input[pos] != b'\n' && input[pos] != b'\r' {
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
        match self.input.get(start) {
            None => return Ok(Leading::Eof),
            Some(&first) if first.is_ascii_digit() || matches!(first, b'+' | b'-' | b'.') => {
                // A number is an operand, left for the token parser; move past
                // the trivia now so it is not skipped a second time.
                self.pos = start;
                return Ok(Leading::Other);
            }
            Some(_) => {}
        }
        let mut end = start;
        while self.input.get(end).is_some_and(|b| is_regular(*b)) {
            end += 1;
        }
        if end == start {
            self.pos = start;
            return Ok(Leading::Other);
        }
        let text = &self.input[start..end];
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
        let first = *self.input.get(start)?;
        if !(first.is_ascii_digit() || matches!(first, b'+' | b'-')) {
            return None;
        }
        let mut end = start;
        while self.input.get(end).is_some_and(|b| is_regular(*b)) {
            end += 1;
        }
        // The tail's third token is the single keyword `R`. Test that byte
        // before parsing the generation or scanning the token that follows, so
        // an ordinary integer pays neither cost on the common non-reference
        // path.
        let keyword_start = skip_trivia_at(self.input, end);
        if self.input.get(keyword_start) != Some(&b'R')
            || self
                .input
                .get(keyword_start + 1)
                .is_some_and(|b| is_regular(*b))
        {
            return None;
        }
        let generation = super::number::parse_plain_integer(self.input.get(start..end)?)?;
        self.pos = keyword_start + 1;
        Some(generation)
    }
}

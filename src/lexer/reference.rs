//! Allocation-free lookahead for indirect reference tails.

use super::{Lexer, is_regular, is_whitespace};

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

//! Stream payload delimiters and the borrowed content-stream token step.

use crate::error::{Error, Result};
use crate::lexer::Token;
use crate::lexer::reference::{ContentItem, Leading};
use crate::object::{Dictionary, Object, ObjectId};

use super::Parser;

/// One step of a content-stream token loop.
///
/// A regular-character run that does not start a number is reported as a
/// borrowed operator instead of allocating a keyword token; anything else is
/// left for [`Parser::parse_object`]. When lookahead tokens are already
/// buffered the step is [`ContentToken::Buffered`], and the caller falls back
/// to [`Parser::peek_token`] and [`Parser::next_token`] exactly as the
/// content-stream reader does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentToken<'a> {
    /// An operator borrowed from the content stream.
    Operator(&'a [u8]),
    /// End of the content stream.
    Eof,
    /// An operand, which the caller parses as an object with [`Parser::parse_object`].
    Operand,
    /// Tokens were already buffered; fall back to [`Parser::peek_token`] and [`Parser::next_token`].
    Buffered,
}

impl<'a> Parser<'a> {
    /// Consume the next token when it is exactly `expected`, without
    /// allocating a keyword buffer.
    pub(crate) fn take_expected_keyword(&mut self, expected: &[u8]) -> bool {
        self.buffered_len == 0 && self.lexer.take_keyword(expected)
    }

    /// Consume the next token, which must be `expected`.
    pub(crate) fn expect_keyword(&mut self, keyword: &[u8]) -> Result<()> {
        if self.take_expected_keyword(keyword) {
            return Ok(());
        }
        match self.next_token()? {
            Token::Keyword(found) if found == keyword => Ok(()),
            _ => Err(Error::Malformed {
                what: "expected keyword",
                offset: Some(self.lexer.raw_position()),
            }),
        }
    }

    /// Advance one step through a content stream, borrowing operators from
    /// the input slice.
    ///
    /// [`ContentToken::Operator`] is a regular-character run that does not
    /// start a number; [`ContentToken::Operand`] leaves the cursor for
    /// [`Parser::parse_object`]. [`ContentToken::Buffered`] means tokens are
    /// already buffered, so the caller must consume them with
    /// [`Parser::peek_token`] and [`Parser::next_token`]. Errors and cursor
    /// positions match the token-based path.
    pub fn next_content_token(&mut self) -> Result<ContentToken<'a>> {
        if self.buffered_len > 0 {
            return Ok(ContentToken::Buffered);
        }
        Ok(match self.lexer.leading()? {
            Leading::Keyword(word) => ContentToken::Operator(word),
            Leading::Eof => ContentToken::Eof,
            Leading::Other => ContentToken::Operand,
        })
    }

    /// The next content-stream item: a borrowed operator, EOF, or an operand
    /// left for [`Parser::parse_object`].
    pub(crate) fn next_content_item(&mut self) -> Result<ContentItem<'a>> {
        Ok(match self.next_content_token()? {
            ContentToken::Operator(word) => ContentItem::Operator(word),
            ContentToken::Eof => ContentItem::Eof,
            ContentToken::Operand => ContentItem::Operand,
            ContentToken::Buffered => ContentItem::Buffered,
        })
    }
}

/// What a stream dictionary says about the payload length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StreamLength {
    /// A direct integer, usable immediately.
    Direct(usize),
    /// An indirect object that only [`crate::parser::LengthResolver`] can turn
    /// into a number.
    Indirect(ObjectId),
}

pub(super) fn stream_length(dict: &Dictionary) -> Result<StreamLength> {
    match dict.get(b"Length") {
        Some(Object::Integer(length)) => usize::try_from(*length)
            .map(StreamLength::Direct)
            .map_err(|_| Error::Malformed {
                what: "stream length must not be negative",
                offset: None,
            }),
        Some(Object::Reference(id)) => Ok(StreamLength::Indirect(*id)),
        Some(_) => Err(Error::Malformed {
            what: "stream length must be an integer",
            offset: None,
        }),
        None => Err(Error::Malformed {
            what: "stream without /Length",
            offset: None,
        }),
    }
}

/// The offset just past the end-of-line that follows the `stream` keyword.
pub(super) fn stream_data_start(after_keyword: usize, input: &[u8]) -> Result<usize> {
    let mut start = after_keyword;
    match input.get(start) {
        Some(b'\r') => {
            start += 1;
            if input.get(start) == Some(&b'\n') {
                start += 1;
            }
        }
        Some(b'\n') => start += 1,
        _ => {
            return Err(Error::Malformed {
                what: "stream keyword without an end-of-line",
                offset: Some(start),
            });
        }
    }
    Ok(start)
}

pub(super) fn checked_end(start: usize, length: usize) -> Result<usize> {
    start.checked_add(length).ok_or(Error::Malformed {
        what: "stream length overflow",
        offset: Some(start),
    })
}

const ENDSTREAM: &[u8] = b"endstream";

/// Verify that `end` is followed (after an optional end-of-line) by
/// `endstream`, and return the offset just past that keyword.
pub(super) fn endstream_after(input: &[u8], end: usize) -> Result<usize> {
    let mut after = end;
    match input.get(after) {
        Some(b'\r') => {
            after += 1;
            if input.get(after) == Some(&b'\n') {
                after += 1;
            }
        }
        Some(b'\n') => after += 1,
        _ => {}
    }
    if input
        .get(after..)
        .is_some_and(|rest| rest.starts_with(ENDSTREAM))
    {
        Ok(after + ENDSTREAM.len())
    } else {
        // A wrong length shows up here: the bytes after the payload must reach
        // `endstream`, otherwise the dictionary and the data disagree.
        Err(Error::Malformed {
            what: "stream length does not end at endstream",
            offset: Some(end),
        })
    }
}

/// Delimit the payload by its `endstream` marker, for streams whose `/Length`
/// cannot be resolved. Returns `(data_end, offset after endstream)`.
pub(super) fn scan_endstream(input: &[u8], start: usize) -> Result<(usize, usize)> {
    let found = input
        .get(start..)
        .and_then(|rest| {
            rest.windows(ENDSTREAM.len())
                .position(|window| window == ENDSTREAM)
        })
        .map(|position| start + position)
        .ok_or(Error::unexpected_eof("endstream"))?;
    let mut data_end = found;
    if data_end > start && input[data_end - 1] == b'\n' {
        data_end -= 1;
    }
    if data_end > start && input[data_end - 1] == b'\r' {
        data_end -= 1;
    }
    Ok((data_end, found + ENDSTREAM.len()))
}

#[cfg(test)]
mod tests {
    use super::{ContentToken, Parser};
    use crate::lexer::Token;
    use crate::object::Object;

    #[test]
    fn content_tokens_borrow_operators_and_report_buffered_lookahead() {
        let input = b"10 20 cm Q";
        let mut parser = Parser::new(input);
        for _ in 0..2 {
            assert_eq!(parser.next_content_token().unwrap(), ContentToken::Operand);
            assert!(matches!(parser.parse_object().unwrap(), Object::Integer(_)));
        }
        let ContentToken::Operator(operator) = parser.next_content_token().unwrap() else {
            panic!("expected a borrowed operator");
        };
        assert_eq!(operator, b"cm");
        assert!(input.as_ptr_range().contains(&operator.as_ptr()));
        assert_eq!(
            parser.next_content_token().unwrap(),
            ContentToken::Operator(b"Q")
        );
        assert_eq!(parser.next_content_token().unwrap(), ContentToken::Eof);

        let mut parser = Parser::new(b"cm");
        assert!(matches!(parser.peek_token().unwrap(), Token::Keyword(_)));
        assert_eq!(parser.next_content_token().unwrap(), ContentToken::Buffered);
        assert!(matches!(parser.next_token().unwrap(), Token::Keyword(_)));
    }
}

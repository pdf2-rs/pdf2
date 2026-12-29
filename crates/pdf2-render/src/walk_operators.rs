//! Borrowed operator dispatch for the renderer's content loop.
//!
//! The normal path borrows the operator from the content stream; only when the
//! parser already holds buffered lookahead does it fall back to the owned
//! keyword token, matching the content-stream interpreter's cursor and error
//! behavior.

use std::borrow::Cow;

use pdf2::{ContentToken, Error, Parser, Token};

/// One item of the renderer's content-stream loop.
pub(super) enum Step<'a> {
    /// An operator to execute, borrowed unless lookahead was buffered.
    Operator(Cow<'a, [u8]>),
    /// End of the content stream.
    Eof,
    /// An operand, left for the caller to parse as an object.
    Operand,
}

/// Advance one content-stream item, preserving the buffered-token fallback.
pub(super) fn next_step<'a>(parser: &mut Parser<'a>) -> crate::Result<Step<'a>> {
    match parser.next_content_token()? {
        ContentToken::Operator(operator) => Ok(Step::Operator(Cow::Borrowed(operator))),
        ContentToken::Eof => Ok(Step::Eof),
        ContentToken::Operand => Ok(Step::Operand),
        ContentToken::Buffered => match parser.peek_token()? {
            Token::Eof => Ok(Step::Eof),
            Token::Keyword(_) => match parser.next_token()? {
                Token::Keyword(operator) => Ok(Step::Operator(Cow::Owned(operator))),
                _ => Err(Error::malformed("content-stream operator")),
            },
            _ => Ok(Step::Operand),
        },
    }
}

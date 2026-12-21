//! Stream payload delimiters for the object parser.

use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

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

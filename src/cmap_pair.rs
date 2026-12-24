//! Fast path for the `<source> <destination>` pairs of a `bfchar` section.

use super::Lexer;
use super::is_space;

/// A source and destination hex token: digit slice and byte length each.
type Pair<'a> = ((&'a [u8], usize), (&'a [u8], usize));

/// One hex token at `position`, skipping spaces only: `<digits>` with an even
/// digit count. Returns the digit slice, its length in bytes and the offset
/// just past `>`.
fn hex_token(data: &[u8], mut position: usize) -> Option<(&[u8], usize, usize)> {
    while data.get(position).is_some_and(|&byte| is_space(byte)) {
        position += 1;
    }
    if data.get(position) != Some(&b'<') || data.get(position + 1) == Some(&b'<') {
        return None;
    }
    position += 1;
    let start = position;
    while data
        .get(position)
        .is_some_and(|byte| byte.is_ascii_hexdigit())
    {
        position += 1;
    }
    let digits = position - start;
    if data.get(position) != Some(&b'>') || !digits.is_multiple_of(2) {
        return None;
    }
    Some((&data[start..position], digits / 2, position + 1))
}

impl<'a> Lexer<'a> {
    /// Read a canonical `<hex> <hex>` pair without constructing tokens.
    ///
    /// Anything outside the common `bfchar` syntax — comments, odd digits,
    /// keywords, malformed bytes — leaves the cursor untouched and returns
    /// `None`, so the caller falls back to the general token path and its
    /// exact error reporting.
    pub(crate) fn try_hex_pair(&mut self) -> Option<Pair<'a>> {
        let data = self.data;
        let (source, source_len, after_source) = hex_token(data, self.position)?;
        let (destination, destination_len, after_destination) = hex_token(data, after_source)?;
        self.position = after_destination;
        Some(((source, source_len), (destination, destination_len)))
    }
}

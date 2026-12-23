//! Word-at-a-time scans for the long byte runs tokens and text decoding walk.
//!
//! Literal strings and printable text runs are usually far longer than a word,
//! and a byte-by-byte scan with several comparisons per byte is a measurable
//! share of decoding a large content stream. Both walks read eight bytes at a
//! time with broadword masks and check only the bytes of a word that can
//! contain a match.

/// High bit of each byte.
const HIGH: u64 = 0x8080_8080_8080_8080;
/// Low seven bits of each byte.
const LOW: u64 = 0x7f7f_7f7f_7f7f_7f7f;
/// One in each byte.
const ONES: u64 = 0x0101_0101_0101_0101;

/// Lanes whose byte is below `limit` and has no high bit.
///
/// Setting the high bit before subtracting keeps each lane's subtraction from
/// borrowing into its neighbour, so the resulting mask is exact.
#[inline]
fn less(word: u64, limit: u8) -> u64 {
    let low = word & LOW;
    let shifted = (low | HIGH).wrapping_sub(ONES * u64::from(limit));
    (!shifted & HIGH) & !(word & HIGH)
}

/// Bytes that end or escape a literal string: `( ) \ CR LF`.
#[inline]
fn is_literal_special(byte: u8) -> bool {
    matches!(byte, b'(' | b')' | b'\\' | b'\r' | b'\n')
}

/// Offset of the first literal-string special byte at or after `from`.
///
/// Control bytes below `0x20` are included in the candidate mask so the set
/// stays two range tests; only CR and LF are actual specials, and the word is
/// checked byte by byte only when a candidate is present.
pub(crate) fn literal_special(input: &[u8], from: usize) -> Option<usize> {
    let mut index = from;
    while index + 8 <= input.len() {
        let Ok(bytes) = <[u8; 8]>::try_from(&input[index..index + 8]) else {
            break;
        };
        let word = u64::from_le_bytes(bytes);
        let control = less(word, 0x20);
        let parentheses = less(word, 0x2a) & !less(word, 0x28);
        let backslash = less(word, 0x5d) & !less(word, 0x5c);
        if control | parentheses | backslash != 0 {
            let end = index + 8;
            while index < end {
                if is_literal_special(input[index]) {
                    return Some(index);
                }
                index += 1;
            }
        } else {
            index += 8;
        }
    }
    while index < input.len() {
        if is_literal_special(input[index]) {
            return Some(index);
        }
        index += 1;
    }
    None
}

/// Lanes whose byte is outside printable ASCII (`0x20..=0x7e`).
#[inline]
fn non_printable(word: u64) -> u64 {
    let high = word & HIGH;
    less(word, 0x20) | ((((word & LOW) | HIGH).wrapping_sub(0x7f * ONES) & HIGH) & !high) | high
}

/// End of the printable-ASCII run at `from`, and how many of its bytes are spaces.
pub(crate) fn printable_run(input: &[u8], from: usize) -> (usize, usize) {
    let mut index = from;
    let mut spaces = 0usize;
    while index + 8 <= input.len() {
        let Ok(bytes) = <[u8; 8]>::try_from(&input[index..index + 8]) else {
            break;
        };
        let word = u64::from_le_bytes(bytes);
        if non_printable(word) != 0 {
            let end = index + 8;
            while index < end && (0x20..=0x7e).contains(&input[index]) {
                spaces += usize::from(input[index] == b' ');
                index += 1;
            }
            return (index, spaces);
        }
        let space = less(word, 0x21) & !less(word, 0x20);
        spaces += space.count_ones() as usize;
        index += 8;
    }
    while index < input.len() && (0x20..=0x7e).contains(&input[index]) {
        spaces += usize::from(input[index] == b' ');
        index += 1;
    }
    (index, spaces)
}

#[cfg(test)]
mod tests {
    use super::{literal_special, printable_run};

    #[test]
    fn word_boundaries_do_not_hide_a_match() {
        for position in 0..24 {
            for special in [b'(', b')', b'\\', b'\r', b'\n'] {
                let mut bytes = [b'a'; 32];
                bytes[position] = special;
                assert_eq!(literal_special(&bytes, 0), Some(position));
            }
            let mut bytes = [b'a'; 32];
            bytes[position] = 0xc3;
            assert_eq!(literal_special(&bytes, 0), None, "high byte is not special");
            bytes[position] = 0x7f;
            assert_eq!(printable_run(&bytes, 0), (position, 0));
            bytes[position] = b' ';
            assert_eq!(printable_run(&bytes, 0), (32, 1));
        }
    }

    #[test]
    fn runs_count_spaces_and_stop_at_the_first_non_printable() {
        let text = b"one two  three\xc3\xa9";
        assert_eq!(printable_run(text, 0), (14, 3));
        assert_eq!(printable_run(b"all printable", 0), (13, 1));
        assert_eq!(printable_run(b"abc", 0), (3, 0));
    }
}

//! Search text folding shared by content-stream search paths.

use alloc::string::String;
use alloc::vec::Vec;

/// The lowercased text and, for each of its *bytes*, the character index it came
/// from in the original.
///
/// `to_lowercase` can change length (`İ` is two code points), so a byte found in
/// the folded string cannot be used as an offset into the original without a map.
pub(super) fn fold_with_origin(text: &str) -> (String, Vec<usize>) {
    // ASCII folds one byte to one byte at the same position, so both buffers
    // are built directly instead of walking char/lowercase iterators and
    // extending per byte.
    if text.is_ascii() {
        return (text.to_ascii_lowercase(), (0..text.len()).collect());
    }
    let mut folded = String::with_capacity(text.len());
    let mut origin = Vec::with_capacity(text.len());
    for (index, character) in text.chars().enumerate() {
        for lowered in character.to_lowercase() {
            let before = folded.len();
            folded.push(lowered);
            origin.extend(core::iter::repeat_n(index, folded.len() - before));
        }
    }
    (folded, origin)
}

/// Call `visit` for every occurrence of the non-empty lowercased `folded` in
/// `text`, with the matched characters' range in the original text and their
/// original-case slice.
///
/// ASCII characters are one byte each, so their range is already a byte range;
/// other text maps the folded bytes back through the origin table and walks the
/// characters.
pub(super) fn for_each_match(
    text: &str,
    folded: &str,
    mut visit: impl FnMut(usize, usize, String),
) {
    // Search runs over every line of every page. ASCII folds one byte to one
    // byte at the same position, so folded byte offsets already are the
    // original character offsets; skip the per-byte origin table. Comparing
    // lowercased bytes on the fly avoids allocating a folded copy per line.
    if text.is_ascii() {
        // A folded needle with a non-ASCII byte cannot occur in ASCII text.
        if !folded.is_ascii() {
            return;
        }
        let haystack = text.as_bytes();
        let needle = folded.as_bytes();
        let mut from = 0;
        while from + needle.len() <= haystack.len() {
            let matches = haystack[from..from + needle.len()]
                .iter()
                .zip(needle)
                .all(|(&byte, &expected)| byte.to_ascii_lowercase() == expected);
            if matches {
                let end = from + needle.len();
                visit(from, end, String::from(&text[from..end]));
                from = end;
            } else {
                from += 1;
            }
        }
        return;
    }
    let (haystack, origin) = fold_with_origin(text);
    let mut from = 0;
    while let Some(at) = haystack[from..].find(folded) {
        let start = from + at;
        let end = start + folded.len();
        let first = origin[start];
        let last = origin[end - 1] + 1;
        let matched = text.chars().skip(first).take(last - first).collect();
        visit(first, last, matched);
        from = end;
    }
}

/// The byte offset of a character position in `text`.
pub(super) fn char_to_byte(text: &str, characters: usize) -> usize {
    text.char_indices()
        .nth(characters)
        .map_or(text.len(), |(at, _)| at)
}

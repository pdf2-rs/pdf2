//! Search text folding shared by content-stream search paths.

use alloc::string::String;
use alloc::vec::Vec;

/// The lowercased text and, for each of its *bytes*, the character index it came
/// from in the original.
///
/// `to_lowercase` can change length (`İ` is two code points), so a byte found in
/// the folded string cannot be used as an offset into the original without a map.
pub(super) fn fold_with_origin(text: &str) -> (String, Vec<usize>) {
    // Search runs this over every line of every page. ASCII folds one byte
    // to one byte at the same position, so both buffers are built directly
    // instead of walking char/lowercase iterators and extending per byte.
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

/// The byte offset of a character position in `text`.
pub(super) fn char_to_byte(text: &str, characters: usize) -> usize {
    text.char_indices()
        .nth(characters)
        .map_or(text.len(), |(at, _)| at)
}

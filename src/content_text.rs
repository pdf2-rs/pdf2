//! Decode a font's shown bytes into text, pieces and advances under the page
//! text budget. Bounds are charged before output is reserved or pushed.

use super::Font;
use super::content_budget::{Piece, TextBudget};
use crate::error::Result;
use alloc::string::String;
use alloc::vec::Vec;

/// Append the text `bytes` stand for to `text`, returning each code's advance
/// in em, the number of characters it covers and whether word spacing applies.
impl Font {
    pub(super) fn pieces(
        &self,
        bytes: &[u8],
        budget: &mut TextBudget,
    ) -> Result<(String, Vec<Piece>)> {
        let mut text = String::new();
        let pieces = self.pieces_into(bytes, &mut text, budget)?;
        Ok((text, pieces))
    }

    pub(super) fn pieces_into(
        &self,
        bytes: &[u8],
        text: &mut String,
        budget: &mut TextBudget,
    ) -> Result<Vec<(usize, f64, bool)>> {
        match self {
            Self::Simple {
                encoding,
                widths,
                to_unicode,
            } => {
                // Every input byte produces one piece; refuse past the glyph
                // budget before reserving either the pieces vector or text.
                budget.charge_glyphs(bytes.len())?;
                if bytes.len() <= budget.bytes_room() {
                    text.reserve(bytes.len());
                }
                let mut pieces = Vec::with_capacity(bytes.len());
                for code in bytes {
                    let em = widths
                        .as_ref()
                        .and_then(|widths| widths.advance(*code))
                        .unwrap_or(0.0);
                    // A `/ToUnicode` map replaces what the encoding says (9.10.3),
                    // and may map one code to several characters.
                    if let Some(mapped) = to_unicode
                        .as_ref()
                        .and_then(|map| map.text(u32::from(*code), 1))
                    {
                        let characters = mapped.chars().count();
                        budget.charge_text(mapped.len(), characters)?;
                        text.push_str(mapped);
                        pieces.push((characters, em, *code == b' '));
                    } else if let Some(character) = encoding.character(*code) {
                        budget.charge_text(character.len_utf8(), 1)?;
                        text.push(character);
                        pieces.push((1, em, *code == b' '));
                    } else {
                        // An unmapped code draws `.notdef` and still advances.
                        pieces.push((0, em, *code == b' '));
                    }
                }
                Ok(pieces)
            }
            Self::Composite {
                map,
                widths,
                vertical,
            } => {
                let (run, pieces) = match vertical {
                    Some(vertical) => map.vertical_pieces(bytes, vertical, budget)?,
                    None => map.pieces(bytes, widths, budget)?,
                };
                text.push_str(&run);
                Ok(pieces)
            }
        }
    }

    pub(super) fn decode(
        &self,
        bytes: &[u8],
        budget: &mut TextBudget,
    ) -> Result<(String, f64, usize, usize)> {
        let mut text = String::new();
        let (advance, codes, spaces, _) = self.decode_into(bytes, &mut text, budget)?;
        Ok((text, advance, codes, spaces))
    }

    pub(super) fn decode_into(
        &self,
        bytes: &[u8],
        text: &mut String,
        budget: &mut TextBudget,
    ) -> Result<(f64, usize, usize, usize)> {
        match self {
            Self::Simple {
                encoding,
                widths,
                to_unicode,
            } => {
                if bytes.len() <= budget.bytes_room() {
                    text.reserve(bytes.len());
                }
                let table = encoding.table();
                let ascii_identity = encoding.ascii_printable_identity()
                    && to_unicode.as_ref().is_none_or(|map| map.ascii_identity());
                let (mut advance, mut codes, mut spaces, mut characters) = (0.0, 0, 0, 0);
                let mut index = 0;
                while index < bytes.len() {
                    let code = bytes[index];
                    // A contiguous run of printable ASCII codes the encoding
                    // maps to themselves is appended as one string slice
                    // instead of a `String::push` per byte: a large content
                    // string is otherwise dominated by per-character UTF-8
                    // encoding. StandardEncoding's two quote substitutions,
                    // `/Differences` tables and mapped high bytes still take
                    // the per-code path below.
                    if ascii_identity && (0x20..=0x7e).contains(&code) {
                        let start = index;
                        let (end, run_spaces) = crate::lexer::scan::printable_run(bytes, start);
                        index = end;
                        let run = &bytes[start..index];
                        // Only printable ASCII bytes reached here, so the
                        // slice is valid UTF-8.
                        let run = core::str::from_utf8(run).unwrap_or("");
                        budget.charge_text(run.len(), run.len())?;
                        text.push_str(run);
                        codes += run.len();
                        spaces += run_spaces;
                        characters += run.len();
                        if let Some(widths) = widths {
                            for &byte in run.as_bytes() {
                                if let Some(width) = widths.advance(byte) {
                                    advance += width;
                                }
                            }
                        }
                        continue;
                    }
                    if let Some(mapped) = to_unicode
                        .as_ref()
                        .and_then(|map| map.text(u32::from(code), 1))
                    {
                        let mapped_characters = mapped.chars().count();
                        budget.charge_text(mapped.len(), mapped_characters)?;
                        text.push_str(mapped);
                        characters += mapped_characters;
                    } else if let Some(character) = table[usize::from(code)] {
                        budget.charge_text(character.len_utf8(), 1)?;
                        text.push(character);
                        characters += 1;
                    }
                    codes += 1;
                    if code == b' ' {
                        spaces += 1;
                    }
                    if let Some(widths) = widths
                        && let Some(width) = widths.advance(code)
                    {
                        advance += width;
                    }
                    index += 1;
                }
                Ok((advance, codes, spaces, characters))
            }
            Self::Composite {
                map,
                widths,
                vertical,
            } => {
                let (run, advance, codes, spaces) = match vertical {
                    Some(vertical) => map.vertical_decode(bytes, vertical, budget)?,
                    None => map.decode(bytes, widths, budget)?,
                };
                let characters = run.chars().count();
                text.push_str(&run);
                Ok((advance, codes, spaces, characters))
            }
        }
    }
}

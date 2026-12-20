//! Composite-font code maps: splitting content bytes by a CMap code space and
//! producing text and advances for extraction.

use alloc::string::String;
use alloc::vec::Vec;

use super::Widths;
use crate::cmap::{Predefined, ToUnicode};
use crate::cmap_encoding::EncodingCMap;

/// How a composite font's codes become text.
#[derive(Debug, Clone)]
pub(super) enum CodeMap {
    /// The page's `/ToUnicode` CMap.
    ToUnicode(ToUnicode),
    /// A predefined CMap shipped as data (`/90ms-RKSJ-H` and friends).
    Predefined(Predefined),
    /// An embedded `/Encoding` CMap stream, with an optional `/ToUnicode` map
    /// for the text and the CMap's `usecmap` table as the fallback.
    Encoding {
        /// The parsed encoding CMap: code space and code -> CID (boxed so simple
        /// fonts do not pay its size in every cached Font).
        cmap: alloc::boxed::Box<EncodingCMap>,
        /// The `/ToUnicode` map, when the font carries one.
        to_unicode: Option<ToUnicode>,
    },
}

impl CodeMap {
    /// Append the text `code` maps to, returning whether it mapped at all.
    ///
    /// `ToUnicode::text` borrows its mapping and a predefined CMap yields one
    /// `char`, so the old `Option<String>` return allocated once per glyph;
    /// extraction pushes straight into the run's `String` instead.
    fn append_text(&self, code: u32, length: u8, out: &mut String) -> bool {
        match self {
            Self::ToUnicode(map) => {
                if let Some(text) = map.text(code, length) {
                    out.push_str(text);
                    true
                } else {
                    false
                }
            }
            Self::Predefined(map) => {
                if let Some(text) = map.text(code, length) {
                    out.push(text);
                    true
                } else {
                    false
                }
            }
            Self::Encoding { cmap, to_unicode } => {
                if let Some(map) = to_unicode
                    && let Some(text) = map.text(code, length)
                {
                    out.push_str(text);
                    return true;
                }
                if let Some(text) = cmap.text(code, length) {
                    out.push(text);
                    return true;
                }
                false
            }
        }
    }

    fn code_lengths(&self) -> &[u8] {
        match self {
            Self::ToUnicode(map) => map.code_lengths(),
            Self::Predefined(map) => map.code_lengths(),
            Self::Encoding { cmap, .. } => cmap.code_lengths(),
        }
    }

    fn narrowest(&self) -> usize {
        self.code_lengths()
            .first()
            .copied()
            .map_or(1, usize::from)
            .max(1)
    }

    /// Consume one code from `bytes[position..]`, returning the code, its width
    /// and the next position, or `None` when nothing at that position maps.
    fn next_code(&self, bytes: &[u8], position: usize) -> Option<(u32, u8, usize)> {
        match self {
            Self::ToUnicode(map) => legacy_next(
                bytes,
                position,
                map.code_lengths(),
                map.max_code_length(),
                |code, length| map.text(code, length).is_some(),
            ),
            Self::Predefined(map) => legacy_next(
                bytes,
                position,
                map.code_lengths(),
                map.max_code_length(),
                |code, length| map.text(code, length).is_some(),
            ),
            Self::Encoding { cmap, .. } => cmap.code_at(bytes, position),
        }
    }

    /// The code's advance in em: the CID's `/W` width for an encoding CMap, and
    /// the code's width for the Identity/predefined paths as before.
    fn advance_em(&self, code: u32, length: u8, widths: &Widths) -> f64 {
        match self {
            Self::ToUnicode(_) | Self::Predefined(_) => widths.width(code) / 1000.0,
            Self::Encoding { cmap, .. } => {
                let cid = cmap.cid(code, length).unwrap_or(0);
                widths.width(cid) / 1000.0
            }
        }
    }

    /// The text `bytes` stand for, with each piece's character count and advance.
    pub(super) fn pieces(
        &self,
        bytes: &[u8],
        widths: &Widths,
    ) -> (String, Vec<(usize, f64, bool)>) {
        let narrowest = self.narrowest();
        let estimated_codes = bytes.len() / narrowest + 1;
        let mut text = String::with_capacity(bytes.len());
        let mut pieces = Vec::with_capacity(estimated_codes);
        let mut position = 0;
        while position < bytes.len() {
            let Some((code, length, next)) = self.next_code(bytes, position) else {
                if position + narrowest > bytes.len() {
                    break;
                }
                position += narrowest;
                continue;
            };
            let before = text.len();
            self.append_text(code, length, &mut text);
            let characters = text[before..].chars().count();
            pieces.push((characters, self.advance_em(code, length, widths), false));
            position = next;
        }
        (text, pieces)
    }

    /// The text `bytes` stand for, the sum of its advances in em, and the code/space counts.
    pub(super) fn decode(&self, bytes: &[u8], widths: &Widths) -> (String, f64, usize, usize) {
        let narrowest = self.narrowest();
        let mut text = String::with_capacity(bytes.len());
        let (mut advance, mut codes) = (0.0, 0);
        let mut position = 0;
        while position < bytes.len() {
            let Some((code, length, next)) = self.next_code(bytes, position) else {
                if position + narrowest > bytes.len() {
                    break;
                }
                position += narrowest;
                continue;
            };
            self.append_text(code, length, &mut text);
            advance += self.advance_em(code, length, widths);
            codes += 1;
            position = next;
        }
        (text, advance, codes, 0)
    }
}

/// The original composite-font splitter: one declared width consumes directly,
/// a variable code space tries the widest code whose mapping exists.
fn legacy_next(
    bytes: &[u8],
    position: usize,
    lengths: &[u8],
    max_code_length: u8,
    maps: impl Fn(u32, u8) -> bool,
) -> Option<(u32, u8, usize)> {
    let narrowest = lengths.first().map_or(1, |length| usize::from(*length));
    let mut width = if lengths.len() == 1 {
        narrowest
    } else {
        usize::from(max_code_length)
    };
    while width >= narrowest {
        if position + width <= bytes.len() {
            let code = super::pack(&bytes[position..position + width]);
            let length = u8::try_from(width).unwrap_or(2);
            let matched = lengths.len() == 1 || maps(code, length);
            if matched {
                return Some((code, length, position + width));
            }
        }
        if width == narrowest {
            break;
        }
        width -= 1;
    }
    None
}

use super::super::content_budget::{Piece, TextBudget};
use super::super::content_cid::Widths;
use super::super::font_mapping::RecoveredMap;
use super::{CodeMap, VerticalMetrics, legacy_next};
use crate::cmap_encoding::EncodingCMap;
use crate::error::Result;
use alloc::string::String;
use alloc::vec::Vec;

/// Append `text` to `out` after charging the page budget for it.
fn push_text(out: &mut String, budget: &mut TextBudget, text: &str) -> Result<()> {
    budget.charge_text(text.len(), text.chars().count())?;
    out.push_str(text);
    Ok(())
}

/// Append `character` to `out` after charging the page budget for it.
fn push_char(out: &mut String, budget: &mut TextBudget, character: char) -> Result<()> {
    budget.charge_text(character.len_utf8(), 1)?;
    out.push(character);
    Ok(())
}

impl CodeMap {
    /// An Identity-H/V map whose two-byte codes are CIDs with recovered text.
    pub(in crate::content) fn recovered(map: RecoveredMap) -> Result<Self> {
        Ok(Self::Encoding {
            cmap: alloc::boxed::Box::new(EncodingCMap::parse(b"/Identity-H usecmap\nendcmap\n")?),
            to_unicode: None,
            recovered: Some(map),
        })
    }

    /// Append the text `code` maps to, returning whether it mapped at all.
    ///
    /// `ToUnicode::text` borrows its mapping and a predefined CMap yields one
    /// `char`, so the old `Option<String>` return allocated once per glyph;
    /// extraction pushes straight into the run's `String` instead.
    fn append_text(
        &self,
        code: u32,
        length: u8,
        out: &mut String,
        budget: &mut TextBudget,
    ) -> Result<bool> {
        match self {
            Self::ToUnicode(map) => {
                if let Some(text) = map.text(code, length) {
                    push_text(out, budget, text)?;
                    Ok(true)
                } else {
                    Ok(false)
                }
            }
            Self::Predefined(map) => {
                if let Some(text) = map.text(code, length) {
                    push_char(out, budget, text)?;
                    Ok(true)
                } else {
                    Ok(false)
                }
            }
            Self::Encoding {
                cmap,
                to_unicode,
                recovered,
            } => {
                if let Some(map) = to_unicode
                    && let Some(text) = map.text(code, length)
                {
                    push_text(out, budget, text)?;
                    return Ok(true);
                }
                if let Some(text) = cmap.text(code, length) {
                    push_char(out, budget, text)?;
                    return Ok(true);
                }
                if let Some(map) = recovered
                    && let Some(cid) = cmap.cid(code, length)
                    && let Some(text) = map.text(cid)
                {
                    push_char(out, budget, text)?;
                    return Ok(true);
                }
                Ok(false)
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

    fn text_capacity(bytes: &[u8], budget: &TextBudget) -> usize {
        if bytes.len() <= budget.bytes_room() {
            bytes.len()
        } else {
            0
        }
    }

    /// The text `bytes` stand for, with each piece's character count and advance.
    pub(in crate::content) fn pieces(
        &self,
        bytes: &[u8],
        widths: &Widths,
        budget: &mut TextBudget,
    ) -> Result<(String, Vec<Piece>)> {
        let narrowest = self.narrowest();
        let estimated_codes = bytes.len() / narrowest + 1;
        let mut text = String::with_capacity(Self::text_capacity(bytes, budget));
        let capacity = if estimated_codes <= budget.glyphs_room() {
            estimated_codes
        } else {
            0
        };
        let mut pieces = Vec::with_capacity(capacity);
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
            self.append_text(code, length, &mut text, budget)?;
            let characters = text[before..].chars().count();
            budget.charge_glyph()?;
            let word = length == 1 && code == 32;
            pieces.push((characters, self.advance_em(code, length, widths), word));
            position = next;
        }
        Ok((text, pieces))
    }

    /// The code's vertical displacement in em from `/W2`/`/DW2`, keyed by CID.
    fn vertical_advance_em(&self, code: u32, length: u8, vertical: &VerticalMetrics) -> f64 {
        let cid = match self {
            Self::ToUnicode(_) | Self::Predefined(_) => code,
            Self::Encoding { cmap, .. } => cmap.cid(code, length).unwrap_or(0),
        };
        vertical.displacement(cid) / 1000.0
    }

    /// The text `bytes` stand for in vertical writing, with each piece's
    /// character count, vertical displacement in em, and word-spacing flag.
    pub(in crate::content) fn vertical_pieces(
        &self,
        bytes: &[u8],
        vertical: &VerticalMetrics,
        budget: &mut TextBudget,
    ) -> Result<(String, Vec<Piece>)> {
        let narrowest = self.narrowest();
        let estimated_codes = bytes.len() / narrowest + 1;
        let mut text = String::with_capacity(Self::text_capacity(bytes, budget));
        let capacity = if estimated_codes <= budget.glyphs_room() {
            estimated_codes
        } else {
            0
        };
        let mut pieces = Vec::with_capacity(capacity);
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
            self.append_text(code, length, &mut text, budget)?;
            let characters = text[before..].chars().count();
            budget.charge_glyph()?;
            let word = length == 1 && code == 32;
            pieces.push((
                characters,
                self.vertical_advance_em(code, length, vertical),
                word,
            ));
            position = next;
        }
        Ok((text, pieces))
    }

    /// The text `bytes` stand for in vertical writing, the sum of its vertical
    /// displacements in em, and the code/word-space counts.
    pub(in crate::content) fn vertical_decode(
        &self,
        bytes: &[u8],
        vertical: &VerticalMetrics,
        budget: &mut TextBudget,
    ) -> Result<(String, f64, usize, usize)> {
        let narrowest = self.narrowest();
        let mut text = String::with_capacity(Self::text_capacity(bytes, budget));
        let (mut advance, mut codes, mut spaces) = (0.0, 0, 0);
        let mut position = 0;
        while position < bytes.len() {
            let Some((code, length, next)) = self.next_code(bytes, position) else {
                if position + narrowest > bytes.len() {
                    break;
                }
                position += narrowest;
                continue;
            };
            self.append_text(code, length, &mut text, budget)?;
            advance += self.vertical_advance_em(code, length, vertical);
            codes += 1;
            if length == 1 && code == 32 {
                spaces += 1;
            }
            position = next;
        }
        Ok((text, advance, codes, spaces))
    }

    /// The text `bytes` stand for, the sum of its advances in em, and the code/space counts.
    pub(in crate::content) fn decode(
        &self,
        bytes: &[u8],
        widths: &Widths,
        budget: &mut TextBudget,
    ) -> Result<(String, f64, usize, usize)> {
        let narrowest = self.narrowest();
        let mut text = String::with_capacity(Self::text_capacity(bytes, budget));
        let (mut advance, mut codes, mut spaces) = (0.0, 0, 0);
        let mut position = 0;
        while position < bytes.len() {
            let Some((code, length, next)) = self.next_code(bytes, position) else {
                if position + narrowest > bytes.len() {
                    break;
                }
                position += narrowest;
                continue;
            };
            self.append_text(code, length, &mut text, budget)?;
            advance += self.advance_em(code, length, widths);
            codes += 1;
            if length == 1 && code == 32 {
                spaces += 1;
            }
            position = next;
        }
        Ok((text, advance, codes, spaces))
    }
}

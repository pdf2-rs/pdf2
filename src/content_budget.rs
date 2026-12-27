//! Per-page budget for text extraction output and its working arrays.
//!
//! A compressed content stream within the decoded-stream budget can still
//! amplify: a `/ToUnicode` map expands one code to many characters, forms can
//! be painted repeatedly, and positioned search keeps one advance per
//! character. These ceilings bound the aggregate text bytes, characters,
//! glyph pieces and per-character advances one page's interpreter produces,
//! so a small stream cannot grow the output to hundreds of megabytes.
//!
//! 8 MiB is generous: a dense page holds orders of magnitude less text, the
//! whole column fixture set stays below it, and the benchmark's generated
//! 1 MiB content stream extracts 1 MiB and still fits. Refusal is
//! [`crate::Error::TooMany`] naming the ceiling exceeded.

use crate::error::{Error, Result};

/// Most UTF-8 bytes of extracted text one page may produce.
pub(super) const MAX_PAGE_TEXT_BYTES: usize = 8 << 20;
/// Most characters one page's extracted text may hold.
pub(super) const MAX_PAGE_TEXT_CHARS: usize = 8 << 20;
/// Most glyph pieces one page's runs may decode.
pub(super) const MAX_PAGE_TEXT_GLYPHS: usize = 8 << 20;
/// Most per-character advances one page may record.
pub(super) const MAX_PAGE_ADVANCES: usize = 8 << 20;

/// One decoded glyph piece: characters covered, advance in em, and whether
/// word spacing applies.
pub(super) type Piece = (usize, f64, bool);

/// Running totals for one page's text extraction.
#[derive(Debug, Default)]
pub(super) struct TextBudget {
    bytes: usize,
    characters: usize,
    glyphs: usize,
    advances: usize,
}

impl TextBudget {
    /// A fresh, empty page budget.
    pub(super) fn new() -> Self {
        Self::default()
    }

    /// Remaining UTF-8 text bytes before the page ceiling.
    pub(super) fn bytes_room(&self) -> usize {
        MAX_PAGE_TEXT_BYTES.saturating_sub(self.bytes)
    }

    /// Remaining glyph pieces before the page ceiling.
    pub(super) fn glyphs_room(&self) -> usize {
        MAX_PAGE_TEXT_GLYPHS.saturating_sub(self.glyphs)
    }

    /// Account for `bytes` of text and `characters` characters.
    ///
    /// Callers check this before appending to a line's `String`.
    pub(super) fn charge_text(&mut self, bytes: usize, characters: usize) -> Result<()> {
        let next_bytes = self
            .bytes
            .checked_add(bytes)
            .filter(|total| *total <= MAX_PAGE_TEXT_BYTES)
            .ok_or(Error::TooMany {
                what: "extracted text bytes on a page",
                limit: MAX_PAGE_TEXT_BYTES,
            })?;
        let next_characters = self
            .characters
            .checked_add(characters)
            .filter(|total| *total <= MAX_PAGE_TEXT_CHARS)
            .ok_or(Error::TooMany {
                what: "extracted text characters on a page",
                limit: MAX_PAGE_TEXT_CHARS,
            })?;
        self.bytes = next_bytes;
        self.characters = next_characters;
        Ok(())
    }

    /// Account for `count` decoded glyph pieces.
    ///
    /// Callers charge before reserving or pushing a pieces vector.
    pub(super) fn charge_glyphs(&mut self, count: usize) -> Result<()> {
        self.glyphs = self
            .glyphs
            .checked_add(count)
            .filter(|total| *total <= MAX_PAGE_TEXT_GLYPHS)
            .ok_or(Error::TooMany {
                what: "decoded text glyphs on a page",
                limit: MAX_PAGE_TEXT_GLYPHS,
            })?;
        Ok(())
    }

    /// Account for one decoded glyph piece.
    pub(super) fn charge_glyph(&mut self) -> Result<()> {
        self.charge_glyphs(1)
    }

    /// Account for `count` per-character advance entries.
    ///
    /// Callers check before pushing into a line's advance vector.
    pub(super) fn charge_advances(&mut self, count: usize) -> Result<()> {
        self.advances = self
            .advances
            .checked_add(count)
            .filter(|total| *total <= MAX_PAGE_ADVANCES)
            .ok_or(Error::TooMany {
                what: "extracted text advances on a page",
                limit: MAX_PAGE_ADVANCES,
            })?;
        Ok(())
    }
}

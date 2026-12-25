//! The bundled GNU Unifont BMP and supplementary-plane glyph table.
//!
//! Entries are sorted by code point: a little-endian `u32` (bit 31 set for a
//! 16-pixel-wide glyph) followed by 32 bitmap bytes, rows top to bottom and
//! high bit leftmost. 8-pixel glyphs use the first 16 bytes.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// One bitmap glyph from the bundled table.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Glyph {
    /// Width in pixels, 8 or 16.
    pub(crate) width: u8,
    /// 32 bitmap bytes: two per row for 16-pixel glyphs, one for 8-pixel.
    pub(crate) bits: &'static [u8],
}

/// The 36-byte entry stride of `unifont.bin`.
#[cfg(feature = "std")]
const ENTRY: usize = 36;
/// PDF Type 3 font units per bitmap pixel (16 pixels = one em).
pub(crate) const UNITS_PER_PIXEL: i64 = 64;
/// Font units in one em.
pub(crate) const EM_UNITS: i64 = 16 * UNITS_PER_PIXEL;
/// The bitmap row that sits on the text baseline (rows are top to bottom).
pub(crate) const BASELINE_ROW: i64 = 14;

#[cfg(feature = "std")]
const DATA: &[u8] = include_bytes!("unifont.bin");

/// The replacement glyph when a code point is outside the bundled table.
pub(crate) const REPLACEMENT: char = '\u{FFFD}';

/// The bundled glyph for `character`, if the table carries one.
pub(crate) fn glyph(character: char) -> Option<Glyph> {
    #[cfg(not(feature = "std"))]
    {
        let _ = character;
        None
    }
    #[cfg(feature = "std")]
    {
        let code = u32::from(character);
        if DATA.len() < ENTRY {
            return None;
        }
        let count = DATA.len() / ENTRY;
        let mut low = 0_usize;
        let mut high = count;
        while low < high {
            let middle = low + (high - low) / 2;
            let at = middle * ENTRY;
            let tag = u32::from_le_bytes([DATA[at], DATA[at + 1], DATA[at + 2], DATA[at + 3]]);
            let entry = tag & 0x7FFF_FFFF;
            if entry == code {
                let width = if tag & 0x8000_0000 != 0 { 16 } else { 8 };
                return Some(Glyph {
                    width,
                    bits: &DATA[at + 4..at + ENTRY],
                });
            }
            if entry < code {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        None
    }
}

/// The glyph to draw for `character`: its own, the replacement glyph, or `?`.
pub(crate) fn glyph_or_replacement(character: char) -> Option<Glyph> {
    glyph(character)
        .or_else(|| glyph(REPLACEMENT))
        .or_else(|| glyph('?'))
}

/// A glyph's advance in PDF font units (half an em for an 8-pixel cell).
pub(crate) fn advance_units(glyph: Glyph) -> i64 {
    i64::from(glyph.width) * UNITS_PER_PIXEL
}

/// Whether a bitmap pixel is set.
pub(crate) fn pixel(glyph: Glyph, row: usize, column: usize) -> bool {
    if glyph.width == 8 {
        glyph
            .bits
            .get(row)
            .is_some_and(|byte| byte & (0x80 >> column) != 0)
    } else {
        let high = glyph.bits.get(row * 2).copied().unwrap_or(0);
        let low = glyph.bits.get(row * 2 + 1).copied().unwrap_or(0);
        let bit = 15 - column;
        let value = (u16::from(high) << 8) | u16::from(low);
        value & (1_u16 << bit) != 0
    }
}

/// Append the glyph's filled bitmap runs as PDF path operators in font units.
///
/// `out` receives `re` subpaths and one final `f`; the caller controls colour.
pub(crate) fn draw_glyph(glyph: Glyph, out: &mut Vec<u8>) {
    let width = usize::from(glyph.width);
    let mut path = String::new();
    for row in 0..16_usize {
        let mut column = 0_usize;
        while column < width {
            if !pixel(glyph, row, column) {
                column += 1;
                continue;
            }
            let start = column;
            while column < width && pixel(glyph, row, column) {
                column += 1;
            }
            let run = column - start;
            let x = start as i64 * UNITS_PER_PIXEL;
            let y = (BASELINE_ROW - row as i64) * UNITS_PER_PIXEL;
            let w = run as i64 * UNITS_PER_PIXEL;
            path.push_str(&format!("{x} {y} {w} {UNITS_PER_PIXEL} re\n"));
        }
    }
    if !path.is_empty() {
        path.push_str("f\n");
        out.extend_from_slice(path.as_bytes());
    }
}

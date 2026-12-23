//! Soft-mask coverage multiplication (`11.6.5.2`).
//!
//! A soft mask's `/G` group is poured into the clip mask's coverage byte by
//! byte. Kept beside the canvas methods so the legacy canvas file stays under
//! its frozen line ceiling.

use std::rc::Rc;

use super::{Canvas, ClipMask, luminosity_byte};

impl ClipMask {
    /// Multiply coverage by a rendered group's alpha (11.6.5.2).
    pub fn multiply_alpha(&mut self, group: &Canvas) {
        self.multiply_mapped(group, |pixel| pixel[3]);
    }

    /// [`multiply_alpha`](Self::multiply_alpha) with a transfer function
    /// applied to each alpha byte (`/SMask /TR`, 11.6.5.2).
    pub(crate) fn multiply_alpha_mapped(&mut self, group: &Canvas, mut map: impl FnMut(u8) -> u8) {
        self.multiply_mapped(group, move |pixel| map(pixel[3]));
    }

    /// Multiply this mask's coverage by a rendered group's luminosity (11.6.5.2).
    pub fn multiply_luminosity(&mut self, group: &Canvas) {
        self.multiply_luminosity_by(group, |luminance| luminance);
    }

    /// [`multiply_luminosity`](Self::multiply_luminosity) with a transfer
    /// function applied to each luminance byte (`/SMask /TR`, 11.6.5.2).
    pub(crate) fn multiply_luminosity_mapped(&mut self, group: &Canvas, map: impl FnMut(u8) -> u8) {
        self.multiply_luminosity_by(group, map);
    }

    /// Soft-mask groups are filled with solid shapes, so consecutive pixels
    /// usually share one colour; computing the luminosity once per unchanged
    /// pixel pair removes the per-pixel float work over those runs. The
    /// cached value is only reused for the exact same four bytes.
    fn multiply_luminosity_by(&mut self, group: &Canvas, mut map: impl FnMut(u8) -> u8) {
        let mut last = [0_u8; 4];
        let mut cached = 0_u8;
        let mut seen = false;
        self.multiply_rows(group, move |pixel| {
            if !seen || pixel != last {
                last = pixel;
                cached = map(luminosity_byte(pixel));
                seen = true;
            }
            cached
        });
    }

    fn multiply_mapped(&mut self, group: &Canvas, scale: impl FnMut([u8; 4]) -> u8) {
        self.multiply_rows(group, scale);
    }

    fn multiply_rows(&mut self, group: &Canvas, mut scale: impl FnMut([u8; 4]) -> u8) {
        if group.width != self.width || group.height != self.height {
            return;
        }
        self.full = false;
        let coverage = Rc::make_mut(&mut self.coverage);
        let width = self.width as usize;
        // Rows the group never touched hold its background colour; scale them
        // once per row instead of visiting every pixel.
        let first = group.dirty_first.min(group.height) as usize;
        let past = group.dirty_past.min(group.height) as usize;
        let background = scale(group.background);
        for y in 0..self.height as usize {
            let start = y * width;
            let coverage_row = &mut coverage[start..start + width];
            if y < first || y >= past {
                scale_row(coverage_row, background);
                continue;
            }
            let pixels = &group.pixels[start * 4..(start + width) * 4];
            for (coverage, pixel) in coverage_row.iter_mut().zip(pixels.as_chunks::<4>().0) {
                scale_coverage(coverage, scale(*pixel));
            }
        }
    }
}

/// Multiply one row of coverage by a constant scale byte.
fn scale_row(row: &mut [u8], scale: u8) {
    match scale {
        0 => row.fill(0),
        255 => {}
        _ => {
            for coverage in row {
                scale_coverage(coverage, scale);
            }
        }
    }
}

/// Multiply one coverage byte by a scale byte, keeping the exact integer
/// arithmetic `coverage * scale / 255` for the non-trivial endpoints.
#[inline]
fn scale_coverage(coverage: &mut u8, scale: u8) {
    match scale {
        0 => *coverage = 0,
        255 => {}
        _ => {
            #[allow(clippy::cast_possible_truncation)]
            let scaled = (u16::from(*coverage) * u16::from(scale) / 255) as u8;
            *coverage = scaled;
        }
    }
}

//! Row-wise blends for a solid fill over an opaque, non-group canvas.
//!
//! [`super::Canvas::blend_rgb_untouched`] repeats the bounds check, uniform
//! clear, alpha clamp and source conversion for every pixel. A full-coverage
//! rectangle interior shares all of those, so this loop hoists them and keeps
//! the exact arithmetic and operation order of the per-pixel blend.

use super::{BYTE_VALUE, NormalByteLut, separable_rgb};
use crate::canvas::{BlendMode, Canvas, component_to_byte};

impl Canvas {
    /// Paint one row's coverage over a canvas the mask covers completely, in
    /// normal mode at `alpha`. Fully opaque pixels take the direct write; a
    /// translucent full-coverage run converts each channel through a 256-entry
    /// table of the same arithmetic instead of per-pixel math, and anti-aliased
    /// edges go through the normal source-over blend.
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn paint_coverage_normal(
        &mut self,
        y: u32,
        low_x: usize,
        coverage: &[f64],
        [r, g, b]: [u8; 3],
        source: [f64; 3],
        alpha: f64,
        subrows: f64,
        lut: &mut Option<NormalByteLut>,
    ) {
        self.uniform = None;
        let row_base = y as usize * self.width as usize * 4;
        let mut index = 0;
        while index < coverage.len() {
            let covered = coverage[index];
            if covered <= 0.0 {
                index += 1;
                continue;
            }
            // An opaque row writes every fully covered pixel as `[r, g, b, 255]`,
            // so take the whole run in one pass instead of per-pixel division
            // and writes. The pixels have exactly the same bytes as the direct
            // write below.
            if alpha >= 1.0 && covered >= subrows {
                let start = index;
                index += 1;
                while index < coverage.len() && coverage[index] >= subrows {
                    index += 1;
                }
                let run_base = row_base + (low_x + start) * 4;
                let run = &mut self.pixels[run_base..run_base + (index - start) * 4];
                for pixel in run.as_chunks_mut::<4>().0 {
                    *pixel = [r, g, b, 255];
                }
                continue;
            }
            let fraction = (covered / subrows).min(1.0);
            let pixel_alpha = alpha * fraction;
            let offset = row_base + (low_x + index) * 4;
            if pixel_alpha >= 1.0 {
                self.write_opaque_untouched(offset, [r, g, b]);
                index += 1;
                continue;
            }
            if fraction < 1.0 || pixel_alpha <= 0.0 {
                if pixel_alpha > 0.0 {
                    self.blend_normal_untouched(offset, [r, g, b], source, pixel_alpha);
                }
                index += 1;
                continue;
            }
            let start = index;
            index += 1;
            while index < coverage.len() && coverage[index] >= subrows {
                index += 1;
            }
            let count = index - start;
            let ready = lut
                .as_ref()
                .is_some_and(|table| table.matches(source, pixel_alpha));
            if ready || count >= 64 {
                let table = if ready {
                    lut.as_ref().expect("checked above")
                } else {
                    lut.insert(NormalByteLut::build(source, pixel_alpha))
                };
                let run_base = row_base + (low_x + start) * 4;
                let run = &mut self.pixels[run_base..run_base + count * 4];
                table.apply(run);
            } else {
                for slot in start..index {
                    let offset = row_base + (low_x + slot) * 4;
                    self.blend_normal_untouched(offset, [r, g, b], source, pixel_alpha);
                }
            }
        }
    }
}

/// Blend `pixels` (RGBA chunks) in place with `[r, g, b]` at `alpha` and
/// `mode` on an opaque non-group canvas.
pub(super) fn blend_run(pixels: &mut [u8], [r, g, b]: [u8; 3], alpha: f64, mode: BlendMode) {
    let chunks = pixels.as_chunks_mut::<4>().0;
    if mode == BlendMode::Normal {
        if alpha >= 1.0 {
            for pixel in chunks {
                *pixel = [r, g, b, 255];
            }
            return;
        }
        let inverse = 1.0 - alpha;
        let source = [
            BYTE_VALUE[usize::from(r)],
            BYTE_VALUE[usize::from(g)],
            BYTE_VALUE[usize::from(b)],
        ];
        for pixel in chunks {
            let backdrop = [
                BYTE_VALUE[usize::from(pixel[0])],
                BYTE_VALUE[usize::from(pixel[1])],
                BYTE_VALUE[usize::from(pixel[2])],
            ];
            for channel in 0..3 {
                pixel[channel] =
                    component_to_byte(source[channel] * alpha + backdrop[channel] * inverse);
            }
            pixel[3] = 255;
        }
        return;
    }
    let source = [
        BYTE_VALUE[usize::from(r)],
        BYTE_VALUE[usize::from(g)],
        BYTE_VALUE[usize::from(b)],
    ];
    let non_separable = matches!(
        mode,
        BlendMode::Hue | BlendMode::Saturation | BlendMode::Color | BlendMode::Luminosity
    );
    if alpha >= 1.0 {
        for pixel in chunks {
            let backdrop = [
                BYTE_VALUE[usize::from(pixel[0])],
                BYTE_VALUE[usize::from(pixel[1])],
                BYTE_VALUE[usize::from(pixel[2])],
            ];
            let blended = if non_separable {
                super::non_separable(mode, backdrop, source)
            } else {
                separable_rgb(mode, backdrop, source)
            };
            for channel in 0..3 {
                pixel[channel] = component_to_byte(blended[channel]);
            }
            pixel[3] = 255;
        }
        return;
    }
    let inverse = 1.0 - alpha;
    for pixel in chunks {
        let backdrop = [
            BYTE_VALUE[usize::from(pixel[0])],
            BYTE_VALUE[usize::from(pixel[1])],
            BYTE_VALUE[usize::from(pixel[2])],
        ];
        let blended = if non_separable {
            super::non_separable(mode, backdrop, source)
        } else {
            separable_rgb(mode, backdrop, source)
        };
        for channel in 0..3 {
            pixel[channel] =
                component_to_byte(blended[channel] * alpha + backdrop[channel] * inverse);
        }
        pixel[3] = 255;
    }
}

//! Row-wise blends for a solid fill over an opaque, non-group canvas.
//!
//! [`super::Canvas::blend_rgb_untouched`] repeats the bounds check, uniform
//! clear, alpha clamp and source conversion for every pixel. A full-coverage
//! rectangle interior shares all of those, so this loop hoists them and keeps
//! the exact arithmetic and operation order of the per-pixel blend.

use super::{BYTE_VALUE, separable_rgb};
use crate::canvas::{BlendMode, component_to_byte};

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
                super::super::non_separable(mode, backdrop, source)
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
            super::super::non_separable(mode, backdrop, source)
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

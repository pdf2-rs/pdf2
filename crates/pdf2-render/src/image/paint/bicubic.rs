//! Separable four-tap Catmull-Rom painting for magnified images.
//!
//! Catmull-Rom's negative lobes ring at sharp edges. The raw 4×1 step at 40
//! destination positions reaches −18.8540625 and 273.8540625 (continuous
//! extrema approximately −18.8888889 and 273.8888889); the paint path clamps
//! the reconstructed sample to [−8, 263], keeping the overshoot within the
//! 8-level review bound before conversion to bytes.

use super::super::Image;
use crate::canvas::{BYTE_VALUE, BlendMode, Canvas, ClipMask, component_to_byte};
use crate::geom::{Matrix, Point};

/// Image sampling policy for a page render.
///
/// `Bilinear` preserves existing behavior: streaming `/Interpolate false` images
/// use nearest sampling and `/Interpolate true` images use bilinear sampling.
/// A cached grid with a different resolution may blend even when `/Interpolate`
/// is false, avoiding aliases; bicubic never overrides that stream flag.
/// `Bicubic` uses four-tap Catmull-Rom for natively magnified `/Interpolate
/// true` images. A colour key or `/SMask` is a per-source-sample property, so
/// it is applied at the nearest sample while the colour is filtered; the
/// axis-aligned fast path stays for opaque, unmasked images.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ImageInterpolation {
    /// Existing nearest/bilinear image sampling.
    #[default]
    Bilinear,
    /// Opt-in Catmull-Rom magnification; all other cases keep `Bilinear` behavior.
    ///
    /// Negative lobes can ring at sharp edges: the raw sample-grid extrema are
    /// −18.8540625/273.8540625 before the paint path bounds the reconstructed
    /// sample to [−8, 263], keeping the halo within the 8-level review bound.
    Bicubic,
}

/// Whether the native image is magnified on both device axes.
pub(super) fn is_magnified(image: &Image, native: Option<(u32, u32)>, ctm: Matrix) -> bool {
    let (width, height) = native.unwrap_or((image.width, image.height));
    width > 0
        && height > 0
        && ctm.a.hypot(ctm.b) > f64::from(width)
        && ctm.c.hypot(ctm.d) > f64::from(height)
}

/// Source indices and weights for one interpolated axis.
#[derive(Debug, Clone, Copy)]
struct Axis {
    indices: [usize; 4],
    weights: [f64; 4],
}

/// Bound the reconstructed sample before byte conversion. Catmull-Rom's
/// analytic step extremum is ~18.89 levels out; an opt-in filter meeting the
/// 8-level ringing bound must limit the halo before the final 0…255 clamp.
fn bounded(value: f64) -> f64 {
    value.clamp(-8.0, 263.0)
}

/// Catmull-Rom weights (`a = -0.5`) at `t` between the middle two taps.
fn weights(t: f64) -> [f64; 4] {
    let t2 = t * t;
    let t3 = t2 * t;
    [
        -0.5 * t3 + t2 - 0.5 * t,
        1.5 * t3 - 2.5 * t2 + 1.0,
        -1.5 * t3 + 2.0 * t2 + 0.5 * t,
        0.5 * t3 - 0.5 * t2,
    ]
}

/// Locate four taps, clamping both the sample coordinate and every tap.
fn axis(value: f64, size: u32) -> Axis {
    let last = size as usize - 1;
    let scaled = (value.clamp(0.0, 1.0) * f64::from(size) - 0.5).clamp(0.0, f64::from(size - 1));
    let base = scaled.floor() as usize;
    let fraction = scaled - base as f64;
    Axis {
        indices: [
            base.saturating_sub(1),
            base,
            (base + 1).min(last),
            (base + 2).min(last),
        ],
        weights: weights(fraction),
    }
}

/// Sample precomputed axes. Both paint paths use this exact operation order so
/// their final rounded bytes are identical.
fn sample_taps(image: &Image, x: &Axis, y: &Axis) -> [u8; 3] {
    let width = image.width as usize;
    let mut horizontal = [[0.0_f64; 3]; 4];
    for row in 0..4 {
        let source = y.indices[row] * width;
        for channel in 0..3 {
            horizontal[row][channel] = BYTE_VALUE
                [usize::from(image.pixels[source + x.indices[0]][channel])]
                * x.weights[0]
                + BYTE_VALUE[usize::from(image.pixels[source + x.indices[1]][channel])]
                    * x.weights[1]
                + BYTE_VALUE[usize::from(image.pixels[source + x.indices[2]][channel])]
                    * x.weights[2]
                + BYTE_VALUE[usize::from(image.pixels[source + x.indices[3]][channel])]
                    * x.weights[3];
        }
    }
    let mut out = [0_u8; 3];
    for channel in 0..3 {
        out[channel] = component_to_byte(bounded(
            horizontal[0][channel] * y.weights[0]
                + horizontal[1][channel] * y.weights[1]
                + horizontal[2][channel] * y.weights[2]
                + horizontal[3][channel] * y.weights[3],
        ));
    }
    out
}

/// Sample one point through the generic separable kernel.
pub(super) fn sample(image: &Image, u: f64, v: f64) -> [u8; 3] {
    sample_taps(image, &axis(u, image.width), &axis(v, image.height))
}

/// Paint through any affine transform, opacity, blend mode, clip mask, colour
/// key and soft mask.
///
/// The colour is the separable Catmull-Rom sample; a colour key or `/SMask` is
/// a per-source-sample property, so it is tested at the nearest sample exactly
/// as the bilinear path does — a masked sample is skipped (the backdrop shows
/// through) and a soft-mask sample multiplies the coverage.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_generic(
    image: &Image,
    canvas: &mut Canvas,
    mask: &ClipMask,
    inverse: Matrix,
    alpha: f64,
    mode: BlendMode,
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
) {
    let full_mask = mask.covers_all(canvas.width(), canvas.height());
    for y in min_y as u32..max_y as u32 {
        canvas.touch_row(y);
        for x in min_x as u32..max_x as u32 {
            let coverage = if full_mask { 1.0 } else { mask.alpha(x, y) };
            if coverage <= 0.0 {
                continue;
            }
            let device = Point::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            let user = inverse.apply(device);
            if !(0.0..=1.0).contains(&user.x) || !(0.0..=1.0).contains(&user.y) {
                continue;
            }
            let v = 1.0 - user.y;
            // "Samples in the image that fall within this range shall not be
            // painted, allowing the existing background to show through"
            // (8.9.6.4): skipped, not blended.
            if image.is_masked(user.x, v) {
                continue;
            }
            // An `/SMask` scales how much of the sample paints (8.9.5.3).
            let coverage = coverage * crate::image::mask_alpha::mask_alpha(image, user.x, v);
            if coverage <= 0.0 {
                continue;
            }
            let colour = sample(image, user.x, v);
            canvas.blend_rgb_untouched(x, y, colour, alpha * coverage, mode);
        }
    }
}

/// Paint an axis-aligned image with source axes prepared once per device row
/// and column, without per-pixel inverse transforms, mask lookups or blends.
/// The horizontal pass is cached per source row: each output row reuses the
/// four horizontally interpolated rows it needs instead of repeating four
/// four-tap evaluations per channel for every destination pixel.
pub(super) fn paint(
    image: &Image,
    canvas: &mut Canvas,
    inverse: Matrix,
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
) {
    let columns: Vec<Option<Axis>> = (min_x as u32..max_x as u32)
        .map(|x| {
            let u = inverse.a * (f64::from(x) + 0.5) + inverse.e;
            (0.0..=1.0).contains(&u).then(|| axis(u, image.width))
        })
        .collect();
    let rows: Vec<Option<Axis>> = (min_y as u32..max_y as u32)
        .map(|y| {
            let user_y = inverse.d * (f64::from(y) + 0.5) + inverse.f;
            (0.0..=1.0)
                .contains(&user_y)
                .then(|| axis(1.0 - user_y, image.height))
        })
        .collect();
    if columns.is_empty() || rows.is_empty() {
        return;
    }
    let width = image.width as usize;
    let mut horizontal_rows: [Vec<[f64; 3]>; 4] =
        std::array::from_fn(|_| vec![[0.0_f64; 3]; columns.len()]);
    let mut held_sources = [usize::MAX; 4];
    for (y, row) in (min_y as u32..max_y as u32).zip(&rows) {
        canvas.touch_row(y);
        let Some(y_axis) = row else {
            continue;
        };
        for tap in 0..4 {
            let source_index = y_axis.indices[tap];
            if held_sources[tap] == source_index {
                continue;
            }
            held_sources[tap] = source_index;
            let source = source_index * width;
            let values = &image.pixels[source..source + width];
            let cached = &mut horizontal_rows[tap];
            for (slot, column) in cached.iter_mut().zip(&columns) {
                let Some(x_axis) = column else {
                    continue;
                };
                for channel in 0..3 {
                    slot[channel] = BYTE_VALUE[usize::from(values[x_axis.indices[0]][channel])]
                        * x_axis.weights[0]
                        + BYTE_VALUE[usize::from(values[x_axis.indices[1]][channel])]
                            * x_axis.weights[1]
                        + BYTE_VALUE[usize::from(values[x_axis.indices[2]][channel])]
                            * x_axis.weights[2]
                        + BYTE_VALUE[usize::from(values[x_axis.indices[3]][channel])]
                            * x_axis.weights[3];
                }
            }
        }
        let start = min_x as u32 as usize * 4;
        let end = start + columns.len() * 4;
        let destination = canvas.row_mut(y)[start..end].as_chunks_mut::<4>().0;
        for (index, pixel) in destination.iter_mut().enumerate() {
            if columns[index].is_none() {
                continue;
            }
            let mut out = [0_u8; 3];
            for channel in 0..3 {
                out[channel] = component_to_byte(bounded(
                    horizontal_rows[0][index][channel] * y_axis.weights[0]
                        + horizontal_rows[1][index][channel] * y_axis.weights[1]
                        + horizontal_rows[2][index][channel] * y_axis.weights[2]
                        + horizontal_rows[3][index][channel] * y_axis.weights[3],
                ));
            }
            *pixel = [out[0], out[1], out[2], 255];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::Color;

    fn image(width: u32, height: u32, pixels: Vec<[u8; 3]>) -> Image {
        Image {
            width,
            height,
            pixels,
            interpolate: true,
            masked: None,
            alpha: None,
        }
    }

    fn grey(values: &[u8]) -> Image {
        image(
            values.len() as u32,
            1,
            values.iter().map(|&value| [value; 3]).collect(),
        )
    }

    fn close(actual: f64, expected: f64) {
        assert!((actual - expected).abs() < 1e-12, "{actual} != {expected}");
    }

    #[test]
    fn weights_are_symmetric_and_partition_unity() {
        for t in [0.0, 0.1, 0.25, 0.5, 0.75, 0.9, 1.0] {
            let forward = weights(t);
            let reverse = weights(1.0 - t);
            close(forward.iter().sum(), 1.0);
            for tap in 0..4 {
                close(forward[tap], reverse[3 - tap]);
            }
        }
        assert_eq!(weights(0.5), [-0.0625, 0.5625, 0.5625, -0.0625]);
    }

    #[test]
    fn constants_and_degenerate_grids_are_exact() {
        for (width, height) in [(1, 1), (1, 5), (5, 1)] {
            let image = image(
                width,
                height,
                vec![[17, 129, 254]; (width * height) as usize],
            );
            for u in [0.0, 0.13, 0.5, 0.87, 1.0] {
                for v in [0.0, 0.13, 0.5, 0.87, 1.0] {
                    assert_eq!(sample(&image, u, v), [17, 129, 254]);
                }
            }
        }
        let column = image(1, 4, vec![[0; 3], [255; 3], [255; 3], [255; 3]]);
        let row = grey(&[0, 255, 255, 255]);
        assert_eq!(sample(&column, 0.5, 0.6875), sample(&row, 0.6875, 0.5));
    }

    #[test]
    fn integer_aligned_samples_are_identity_and_edges_clamp() {
        let image = image(
            3,
            2,
            vec![
                [1, 2, 3],
                [4, 5, 6],
                [7, 8, 9],
                [10, 11, 12],
                [13, 14, 15],
                [16, 17, 18],
            ],
        );
        for y in 0..2 {
            for x in 0..3 {
                let u = (f64::from(x) + 0.5) / 3.0;
                let v = (f64::from(y) + 0.5) / 2.0;
                assert_eq!(sample(&image, u, v), image.pixels[(y * 3 + x) as usize]);
            }
        }
        assert_eq!(sample(&image, 0.0, 0.0), [1, 2, 3]);
        assert_eq!(sample(&image, 1.0, 1.0), [16, 17, 18]);
        assert_eq!(sample(&image, -10.0, 10.0), [10, 11, 12]);
        assert_eq!(sample(&image, 10.0, -10.0), [7, 8, 9]);
    }

    #[test]
    fn step_and_impulse_values_match_the_analytic_kernel() {
        let step = grey(&[0, 0, 255, 255]);
        // At t=1/4, w2+w3 = 0.203125.
        assert_eq!(sample(&step, 0.4375, 0.5), [52; 3]);
        let impulse = grey(&[0, 255, 0, 0]);
        // At t=1/4, w1 = 0.8671875; 255 times that is 221.1328125.
        assert_eq!(sample(&impulse, 0.4375, 0.5), [221; 3]);
        assert_eq!(sample(&impulse, 0.5, 0.5), [143; 3]);
    }

    #[test]
    fn negative_lobes_clamp_the_final_bytes() {
        let high = grey(&[0, 255, 255, 255]);
        let low = grey(&[255, 255, 0, 0]);
        // Both sample taps [1, 2, 3, 3] at t=1/4. The analytic unclamped
        // values are 272.9296875 and -17.9296875 respectively.
        assert_eq!(sample(&high, 0.6875, 0.5), [255; 3]);
        assert_eq!(sample(&low, 0.6875, 0.5), [0; 3]);
    }

    fn raw_grey_sample(image: &Image, u: f64) -> f64 {
        let x = axis(u, image.width);
        (0..4)
            .map(|tap| f64::from(image.pixels[x.indices[tap]][0]) * x.weights[tap])
            .sum()
    }

    #[test]
    fn step_ringing_tradeoff_is_pinned() {
        let step = grey(&[0, 0, 255, 255]);
        let mut low_clamps = 0;
        let mut high_clamps = 0;
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        for x in 0..40 {
            let u = (f64::from(x) + 0.5) / 40.0;
            let raw = raw_grey_sample(&step, u);
            min = min.min(raw);
            max = max.max(raw);
            let painted = sample(&step, u, 0.5)[0];
            if raw < 0.0 {
                low_clamps += 1;
                assert_eq!(painted, 0);
            } else if raw > 255.0 {
                high_clamps += 1;
                assert_eq!(painted, 255);
            }
        }
        // The raw Catmull-Rom kernel is steeper than the 8-level review bound;
        // the paint path bounds the halo to [-8, 263] before byte conversion.
        assert!((min + 18.8540625).abs() < 0.000000001, "min {min}");
        assert!((max - 273.8540625).abs() < 0.000000001, "max {max}");
        assert_eq!(bounded(min), -8.0);
        assert_eq!(bounded(max), 263.0);
        assert!(low_clamps > 0 && high_clamps > 0);

        // Independent continuous-kernel extrema at t=1/3: w0=-2/27 and
        // w1+w2+w3=29/27. These do not use the sample-grid constants above.
        let u = (2.0 + 1.0 / 3.0 + 0.5) / 4.0;
        let high = raw_grey_sample(&grey(&[0, 0, 255, 255]), u);
        let low = raw_grey_sample(&grey(&[255, 255, 0, 0]), u);
        assert!((high - 255.0 * 29.0 / 27.0).abs() < 0.000000001);
        assert!((low + 255.0 * 2.0 / 27.0).abs() < 0.000000001);
    }

    #[test]
    fn axis_aligned_fast_path_matches_generic_byte_for_byte() {
        let image = image(
            4,
            3,
            (0..12)
                .map(|index| {
                    let value = index as u8;
                    [value * 17, 255 - value * 11, value * 23]
                })
                .collect(),
        );
        for matrix in [
            Matrix::new(11.3, 0.0, 0.0, -9.7, 0.0, 9.7),
            Matrix::new(9.0, 0.0, 0.0, -8.0, 2.3, 10.1),
            Matrix::new(-10.0, 0.0, 0.0, -8.0, 12.0, 8.0),
            Matrix::new(12.0, 0.0, 0.0, 9.0, -3.2, -2.7),
        ] {
            let mut fast = Canvas::new(13, 11, Color::WHITE);
            let mut generic = Canvas::new(13, 11, Color::WHITE);
            let mask = ClipMask::all(13, 11);
            let mut generic_mask = mask.clone();
            // Keep every coverage byte at 255 but clear the `full` flag, which
            // selects the generic dispatcher without changing the clip.
            generic_mask.set(0, 0, true);
            image.paint_with_interpolation(
                &mut fast,
                &mask,
                matrix,
                1.0,
                BlendMode::Normal,
                None,
                ImageInterpolation::Bicubic,
                None,
            );
            image.paint_with_interpolation(
                &mut generic,
                &generic_mask,
                matrix,
                1.0,
                BlendMode::Normal,
                None,
                ImageInterpolation::Bicubic,
                None,
            );
            assert_eq!(fast.pixels(), generic.pixels(), "matrix {matrix:?}");
        }
    }

    #[test]
    fn generic_path_honours_clipping_and_rotation() {
        let image = grey(&[0, 64, 128, 255]);
        let matrix = Matrix::new(8.0, 3.0, -2.0, -7.0, 5.0, 12.0);
        let inverse = matrix.invert().expect("invertible");
        let mut actual = Canvas::new(16, 16, Color::WHITE);
        let mut mask = ClipMask::all(16, 16);
        mask.set(4, 4, false);
        image.paint_with_interpolation(
            &mut actual,
            &mask,
            matrix,
            1.0,
            BlendMode::Normal,
            None,
            ImageInterpolation::Bicubic,
            None,
        );
        for y in 0..16 {
            for x in 0..16 {
                let user = inverse.apply(Point::new(f64::from(x) + 0.5, f64::from(y) + 0.5));
                let expected = if (x == 4 && y == 4)
                    || !(0.0..=1.0).contains(&user.x)
                    || !(0.0..=1.0).contains(&user.y)
                {
                    [255; 4]
                } else {
                    let [r, g, b] = sample(&image, user.x, 1.0 - user.y);
                    [r, g, b, 255]
                };
                assert_eq!(actual.pixel(x, y), Some(expected), "pixel {x},{y}");
            }
        }
    }
}

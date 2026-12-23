//! Row-wise Normal nearest-image painting through a partial clip mask.

use super::super::Image;
use crate::canvas::{BYTE_VALUE, Canvas, ClipMask, component_to_byte};
use crate::geom::Matrix;

/// Paint an axis-aligned normal-blend nearest-sampled image through a partial
/// clip mask on a non-group canvas.
///
/// The per-pixel fallback calls [`ClipMask::alpha`] and
/// [`Canvas::blend_rgb_untouched`] for every covered pixel, repeating the
/// mask lookup, bounds checks, source conversion and blend dispatch. This
/// borrows each destination row once, reads the mask coverage bytes directly
/// and keeps the same sample indices, colour-key/`/SMask` tests, coverage
/// arithmetic and blend order.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint(
    image: &Image,
    canvas: &mut Canvas,
    mask: &ClipMask,
    inverse: Matrix,
    alpha: f64,
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
    columns: &[Option<(usize, usize)>],
) {
    let width = image.width as usize;
    let sample_height = f64::from(image.height);
    let alpha_mask = image.alpha.as_deref();
    let masked = image.masked.as_deref();
    let x_start = min_x as u32 as usize;
    let x_end = max_x as u32 as usize;
    if x_start >= x_end {
        return;
    }
    for y in min_y as u32..max_y as u32 {
        canvas.touch_row(y);
        let user_y = inverse.d * (f64::from(y) + 0.5) + inverse.f;
        if !(0.0..=1.0).contains(&user_y) {
            continue;
        }
        let v = 1.0 - user_y;
        let sample_y = (v.clamp(0.0, 1.0) * sample_height - 0.5).max(0.0).round() as u32;
        let row = sample_y.min(image.height - 1) as usize * width;
        let vv = v.clamp(0.0, 1.0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let mask_y = ((vv * sample_height) as u32).min(image.height - 1) as usize;
        let source_mask_row = mask_y * width;
        let coverage_row = mask.row(y);
        let destination = canvas.row_mut(y);
        let pixels = destination[x_start * 4..x_end * 4].as_chunks_mut::<4>().0;
        for (offset, (pixel, &column)) in pixels.iter_mut().zip(columns).enumerate() {
            let coverage = coverage_row
                .get(x_start + offset)
                .copied()
                .map_or(0.0, |byte| BYTE_VALUE[usize::from(byte)]);
            if coverage <= 0.0 {
                continue;
            }
            let Some((sample_x, mask_x)) = column else {
                continue;
            };
            if masked.is_some_and(|m| m.get(source_mask_row + mask_x).copied().unwrap_or(false)) {
                continue;
            }
            let mask_alpha = match alpha_mask {
                Some(alpha_mask) => BYTE_VALUE[usize::from(alpha_mask[source_mask_row + mask_x])],
                None => 1.0,
            };
            let coverage = coverage * mask_alpha;
            if coverage <= 0.0 {
                continue;
            }
            let opacity = alpha * coverage;
            if opacity <= 0.0 {
                continue;
            }
            let opacity = opacity.clamp(0.0, 1.0);
            let [r, g, b] = image.pixels[row + sample_x];
            if opacity >= 1.0 {
                *pixel = [r, g, b, 255];
            } else {
                let inverse = 1.0 - opacity;
                let backdrop = [
                    BYTE_VALUE[usize::from(pixel[0])],
                    BYTE_VALUE[usize::from(pixel[1])],
                    BYTE_VALUE[usize::from(pixel[2])],
                ];
                let source = [
                    BYTE_VALUE[usize::from(r)],
                    BYTE_VALUE[usize::from(g)],
                    BYTE_VALUE[usize::from(b)],
                ];
                for channel in 0..3 {
                    pixel[channel] =
                        component_to_byte(source[channel] * opacity + backdrop[channel] * inverse);
                }
                pixel[3] = 255;
            }
        }
    }
}

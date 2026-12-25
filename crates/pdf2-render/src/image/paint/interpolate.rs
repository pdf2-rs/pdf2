//! Axis-aligned bilinear painting for opaque, unmasked images.

use super::super::Image;
use crate::canvas::{BYTE_VALUE, Canvas, component_to_byte};
use crate::geom::Matrix;

/// Find a source row's table slot in monotonic device-row order. The cursor
/// makes repeated rows and adjacent runs constant-time in either direction;
/// a new row is beyond the last run and is appended in first-use order.
fn source_slot(source_rows: &mut Vec<u32>, cursor: &mut usize, source_y: u32) -> usize {
    if source_rows.get(*cursor) == Some(&source_y) {
        return *cursor;
    }
    if *cursor > 0 && source_rows[*cursor - 1] == source_y {
        *cursor -= 1;
        return *cursor;
    }
    if source_rows.get(*cursor + 1) == Some(&source_y) {
        *cursor += 1;
        return *cursor;
    }
    source_rows.push(source_y);
    *cursor = source_rows.len() - 1;
    *cursor
}

/// Paint an axis-aligned, opaque, bilinear-sampled image without the
/// per-pixel inverse transform, mask lookup or blend checks.
///
/// With `b` and `c` zero each device column samples the same source
/// columns and each device row the same source rows, so both axis samples
/// (indices and weights) are prepared once. The per-pixel arithmetic is
/// the same as [`Image::sample_with`] and [`Color::to_bytes`] at
/// [`BlendMode::Normal`] with full alpha; the guards in [`Image::paint_with`]
/// make every covered pixel write one opaque pixel.
pub(super) fn paint(
    image: &Image,
    canvas: &mut Canvas,
    inverse: Matrix,
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
) {
    let axes = |value: f64, size: u32| -> (u32, u32, f64, f64) {
        let scaled = (value.clamp(0.0, 1.0) * f64::from(size) - 0.5).max(0.0);
        let low = scaled.floor() as u32;
        let high = (low + 1).min(size - 1);
        let fraction = scaled - f64::from(low);
        (low, high, 1.0 - fraction, fraction)
    };
    let columns: Vec<(u32, u32, f64, f64)> = (min_x as u32..max_x as u32)
        .map(|x| {
            let u = inverse.a * (f64::from(x) + 0.5) + inverse.e;
            if (0.0..=1.0).contains(&u) {
                axes(u, image.width)
            } else {
                (u32::MAX, u32::MAX, 0.0, 0.0)
            }
        })
        .collect();
    let rows: Vec<(u32, u32, f64, f64)> = (min_y as u32..max_y as u32)
        .map(|y| {
            let user_y = inverse.d * (f64::from(y) + 0.5) + inverse.f;
            if (0.0..=1.0).contains(&user_y) {
                axes(1.0 - user_y, image.height)
            } else {
                (u32::MAX, u32::MAX, 0.0, 0.0)
            }
        })
        .collect();
    let width = image.width as usize;
    let column_count = columns.len();
    // Horizontal interpolation depends only on the source row and the device
    // column. Vertical magnification reuses each horizontal pair across many
    // device rows; minification does not, so it keeps the per-pixel path and
    // allocates neither a row map nor a dense f64 table. The table remains
    // bounded for unusually large magnified images.
    const MAX_HORIZONTAL_ENTRIES: usize = 1 << 18;
    let tabulate = column_count > 0 && rows.len() > image.height as usize;
    let mut source_rows: Vec<u32> = Vec::new();
    let mut row_refs: Vec<Option<(usize, usize)>> = Vec::new();
    if tabulate {
        row_refs = Vec::with_capacity(rows.len());
        let mut cursor = 0;
        for &(y0, y1, _, _) in &rows {
            if y0 == u32::MAX {
                row_refs.push(None);
                continue;
            }
            let low = source_slot(&mut source_rows, &mut cursor, y0);
            let high = source_slot(&mut source_rows, &mut cursor, y1);
            row_refs.push(Some((low, high)));
        }
    }
    let horizontal = (tabulate
        && source_rows
            .len()
            .checked_mul(column_count)
            .is_some_and(|entries| entries <= MAX_HORIZONTAL_ENTRIES))
    .then(|| {
        let mut table = vec![[0.0_f64; 3]; source_rows.len() * column_count];
        for (row_slot, &source_y) in source_rows.iter().enumerate() {
            let base = row_slot * column_count;
            let source = source_y as usize * width;
            for (slot, &(x0, x1, wx0, wx1)) in columns.iter().enumerate() {
                if x0 == u32::MAX {
                    continue;
                }
                let c0 = image.pixels[source + x0 as usize];
                let c1 = image.pixels[source + x1 as usize];
                let mut out = [0.0_f64; 3];
                for channel in 0..3 {
                    // `BYTE_VALUE[b]` is `f64::from(b) / 255.0`, computed
                    // once; the products and sums are unchanged, so the
                    // bytes match.
                    out[channel] = BYTE_VALUE[usize::from(c0[channel])] * wx0
                        + BYTE_VALUE[usize::from(c1[channel])] * wx1;
                }
                table[base + slot] = out;
            }
        }
        table
    });
    for (index, (y, &(y0, y1, wy0, wy1))) in (min_y as u32..max_y as u32).zip(&rows).enumerate() {
        canvas.touch_row(y);
        if y0 == u32::MAX || columns.is_empty() {
            continue;
        }
        let start = min_x as u32 as usize * 4;
        let end = start + columns.len() * 4;
        let row = canvas.row_mut(y);
        let destination = row[start..end].as_chunks_mut::<4>().0;
        let row_ref = row_refs.get(index).copied().flatten();
        if let (Some(table), Some((low_slot, high_slot))) = (&horizontal, row_ref) {
            let low_base = low_slot * column_count;
            let high_base = high_slot * column_count;
            for ((pixel, &(x0, _, _, _)), slot) in destination.iter_mut().zip(&columns).zip(0..) {
                if x0 == u32::MAX {
                    continue;
                }
                let top = &table[low_base + slot];
                let bottom = &table[high_base + slot];
                let mut out = [0_u8; 3];
                for channel in 0..3 {
                    out[channel] = component_to_byte(top[channel] * wy0 + bottom[channel] * wy1);
                }
                *pixel = [out[0], out[1], out[2], 255];
            }
            continue;
        }
        let row0 = y0 as usize * width;
        let row1 = y1 as usize * width;
        for (pixel, &(x0, x1, wx0, wx1)) in destination.iter_mut().zip(&columns) {
            if x0 == u32::MAX {
                continue;
            }
            let c00 = image.pixels[row0 + x0 as usize];
            let c10 = image.pixels[row0 + x1 as usize];
            let c01 = image.pixels[row1 + x0 as usize];
            let c11 = image.pixels[row1 + x1 as usize];
            let mut out = [0_u8; 3];
            for channel in 0..3 {
                let top = BYTE_VALUE[usize::from(c00[channel])] * wx0
                    + BYTE_VALUE[usize::from(c10[channel])] * wx1;
                let bottom = BYTE_VALUE[usize::from(c01[channel])] * wx0
                    + BYTE_VALUE[usize::from(c11[channel])] * wx1;
                out[channel] = component_to_byte(top * wy0 + bottom * wy1);
            }
            *pixel = [out[0], out[1], out[2], 255];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::{BlendMode, ClipMask, Color};

    fn image() -> Image {
        let pixels = (0..4 * 4)
            .map(|index| {
                let index = index as u8;
                [
                    index.wrapping_mul(17),
                    255 - index.wrapping_mul(13),
                    index.wrapping_mul(29),
                ]
            })
            .collect();
        Image {
            width: 4,
            height: 4,
            pixels,
            interpolate: true,
            masked: None,
            alpha: None,
        }
    }

    #[test]
    fn scaled_paints_match_the_generic_sampler_exactly() {
        let image = image();
        for matrix in [
            Matrix::new(2.0, 0.0, 0.0, -2.0, 3.0, 5.0),
            Matrix::new(8.0, 0.0, 0.0, -8.0, 0.0, 8.0),
            Matrix::new(8.0, 0.0, 0.0, 8.0, 0.0, 0.0),
            Matrix::new(8.0, 0.0, 0.0, -8.0, -2.0, 6.0),
            Matrix::new(7.3, 0.0, 0.0, -7.3, -1.2, 6.4),
            Matrix::new(7.3, 0.0, 0.0, 7.3, -1.2, -0.4),
            Matrix::new(3.7, 0.0, 0.0, -3.7, 1.1, 5.2),
            Matrix::new(1.3, 0.0, 0.0, 1.3, 2.2, -0.3),
        ] {
            let mut fast = Canvas::new(8, 8, Color::WHITE);
            let mut generic = Canvas::new(8, 8, Color::WHITE);
            let mask = ClipMask::all(8, 8);
            image.paint_with(&mut fast, &mask, matrix, 1.0, BlendMode::Normal, None);
            let mut uncached = image.clone();
            uncached.masked = Some(vec![false; 16]);
            uncached.paint_with(&mut generic, &mask, matrix, 1.0, BlendMode::Normal, None);
            assert_eq!(fast.pixels(), generic.pixels(), "matrix {matrix:?}");
        }
    }
}

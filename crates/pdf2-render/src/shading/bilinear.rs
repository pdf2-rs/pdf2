//! Direct painting for 2×2 sampled functions whose axes align with the page:
//! each table row is interpolated along the first axis once per column, then
//! the two rows are combined along the second axis per pixel.

use super::fast::{DirectSpace, all_full, byte_in_unit};
use crate::canvas::{BlendMode, Canvas, ClipMask};
use crate::function_sample::Sampled2;
use crate::geom::Matrix;

#[inline(always)]
fn bytes_in_unit<const SPACE: u8>(values: &[f64; 4]) -> [u8; 3] {
    match SPACE {
        0 => DirectSpace::Gray.bytes_in_unit(values),
        1 => DirectSpace::Rgb.bytes_in_unit(values),
        _ => DirectSpace::Cmyk.bytes_in_unit(values),
    }
}

#[inline(always)]
fn space_of<const SPACE: u8>() -> DirectSpace {
    match SPACE {
        0 => DirectSpace::Gray,
        1 => DirectSpace::Rgb,
        _ => DirectSpace::Cmyk,
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint<const N: usize, const SPACE: u8>(
    domain: &[f64; 4],
    sampled: &Sampled2<'_>,
    canvas: &mut Canvas,
    mask: &ClipMask,
    alpha: f64,
    mode: BlendMode,
    inverse: Matrix,
    bounds: (u32, u32, u32, u32),
) {
    let (min_x, max_x, min_y, max_y) = bounds;
    let opaque = mode == BlendMode::Normal && alpha >= 1.0;
    let in_unit = sampled.range_in_unit();
    let skip_clamp = sampled.skip_clamp();
    let space = space_of::<SPACE>();
    let mut values = [0.0; 4];
    let width = usize::try_from(max_x.saturating_sub(min_x)).unwrap_or(0);
    let mut columns: Vec<[[f64; 4]; 2]> = Vec::with_capacity(width);
    let mut column_start = usize::try_from(min_x).unwrap_or(0);
    let mut column_end = column_start;
    let mut started = false;
    for pixel_x in min_x..max_x {
        let local_x = inverse.a * (f64::from(pixel_x) + 0.5) + inverse.e;
        if local_x < domain[0] || local_x > domain[1] {
            if started {
                break;
            }
            continue;
        }
        if !started {
            column_start = pixel_x as usize;
            started = true;
        }
        let x_axis = sampled.sample_x(local_x);
        columns.push(sampled.sample_x_rows::<N>(x_axis));
        column_end = pixel_x as usize + 1;
    }
    if columns.is_empty() {
        return;
    }
    // The opaque, range-clamped rows are the scan-heavy case: transposing the
    // two interpolated table rows into component-major columns removes the
    // per-pixel strided loads from the inner loop, so the same arithmetic can
    // run over contiguous slices and vectorise.
    let soa = (opaque && skip_clamp).then(|| {
        let mut soa: [Vec<f64>; 8] = core::array::from_fn(|_| Vec::with_capacity(columns.len()));
        for rows in &columns {
            for (row, slots) in rows.iter().enumerate() {
                for (component, &value) in slots.iter().enumerate() {
                    soa[row * 4 + component].push(value);
                }
            }
        }
        soa
    });
    for y in min_y..max_y {
        let row = mask.row(y);
        let start = usize::try_from(min_x).unwrap_or(0).min(row.len());
        let end = usize::try_from(max_x).unwrap_or(0).min(row.len());
        if start >= end {
            continue;
        }
        let local_y = inverse.d * (f64::from(y) + 0.5) + inverse.f;
        if local_y < domain[2] || local_y > domain[3] {
            continue;
        }
        let y_axis = sampled.sample_y(local_y);
        let row = &row[start..end];
        let Some(first) = row.iter().position(|&coverage| coverage > 0) else {
            continue;
        };
        let last = row
            .iter()
            .rposition(|&coverage| coverage > 0)
            .unwrap_or(first);
        let left = (start + first).max(column_start);
        let right = (start + last + 1).min(column_end);
        if left >= right {
            continue;
        }
        canvas.touch_row(y);
        let covered = &row[left - start..right - start];
        let cols = &columns[left - column_start..right - column_start];
        if opaque && all_full(covered) && right <= canvas.width() as usize {
            let bytes = canvas.row_bytes_mut(y);
            let dst = &mut bytes[left * 4..right * 4];
            if skip_clamp {
                let (l1, h1, f1) = y_axis;
                let low_row = usize::from(l1 != 0);
                let high_row = usize::from(h1 != 0);
                let (w0, w1) = (1.0 - f1, f1);
                let offset = left - column_start;
                let length = right - left;
                if let Some(soa) = &soa
                    && N == 4
                    && SPACE == 2
                {
                    let low = &soa[low_row * 4..low_row * 4 + 4];
                    let high = &soa[high_row * 4..high_row * 4 + 4];
                    let (l0, l1, l2, l3) = (
                        &low[0][offset..offset + length],
                        &low[1][offset..offset + length],
                        &low[2][offset..offset + length],
                        &low[3][offset..offset + length],
                    );
                    let (h0, h1, h2, h3) = (
                        &high[0][offset..offset + length],
                        &high[1][offset..offset + length],
                        &high[2][offset..offset + length],
                        &high[3][offset..offset + length],
                    );
                    for (index, pixel) in dst.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                        let c = w0 * l0[index] + w1 * h0[index];
                        let m = w0 * l1[index] + w1 * h1[index];
                        let y = w0 * l2[index] + w1 * h2[index];
                        let k = w0 * l3[index] + w1 * h3[index];
                        let one_minus_k = 1.0 - k;
                        *pixel = [
                            byte_in_unit((1.0 - c) * one_minus_k),
                            byte_in_unit((1.0 - m) * one_minus_k),
                            byte_in_unit((1.0 - y) * one_minus_k),
                            255,
                        ];
                    }
                } else if let Some(soa) = &soa
                    && N == 3
                    && SPACE == 1
                {
                    let low = &soa[low_row * 4..low_row * 4 + 3];
                    let high = &soa[high_row * 4..high_row * 4 + 3];
                    let (l0, l1, l2) = (
                        &low[0][offset..offset + length],
                        &low[1][offset..offset + length],
                        &low[2][offset..offset + length],
                    );
                    let (h0, h1, h2) = (
                        &high[0][offset..offset + length],
                        &high[1][offset..offset + length],
                        &high[2][offset..offset + length],
                    );
                    for (index, pixel) in dst.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                        *pixel = [
                            byte_in_unit(w0 * l0[index] + w1 * h0[index]),
                            byte_in_unit(w0 * l1[index] + w1 * h1[index]),
                            byte_in_unit(w0 * l2[index] + w1 * h2[index]),
                            255,
                        ];
                    }
                } else {
                    for (pixel, rows) in dst.as_chunks_mut::<4>().0.iter_mut().zip(cols) {
                        let low = &rows[low_row];
                        let high = &rows[high_row];
                        let mut out = [0.0; 4];
                        for index in 0..N {
                            out[index] = w0 * low[index] + w1 * high[index];
                        }
                        let [r, g, b] = bytes_in_unit::<SPACE>(&out);
                        pixel.copy_from_slice(&[r, g, b, 255]);
                    }
                }
            } else {
                for (pixel, rows) in dst.as_chunks_mut::<4>().0.iter_mut().zip(cols) {
                    sampled.eval_rows::<N>(rows, y_axis, &mut values);
                    let [r, g, b] = if in_unit {
                        bytes_in_unit::<SPACE>(&values)
                    } else {
                        space.bytes(&values)
                    };
                    pixel.copy_from_slice(&[r, g, b, 255]);
                }
            }
            continue;
        }
        for (offset, (&coverage_byte, rows)) in covered.iter().zip(cols).enumerate() {
            if coverage_byte == 0 {
                continue;
            }
            let pixel_x = u32::try_from(left + offset).unwrap_or(0);
            sampled.eval_rows::<N>(rows, y_axis, &mut values);
            let bytes = if in_unit {
                bytes_in_unit::<SPACE>(&values)
            } else {
                space.bytes(&values)
            };
            if opaque && coverage_byte == 255 {
                canvas.write_rgb_untouched(pixel_x, y, bytes);
            } else {
                let coverage = f64::from(coverage_byte) / 255.0;
                canvas.blend_rgb_untouched(pixel_x, y, bytes, alpha * coverage, mode);
            }
        }
    }
}

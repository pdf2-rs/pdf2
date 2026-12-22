//! Direct byte painting for shading functions, with whole-row fast paths for
//! opaque full-coverage spans.

use super::{DirectSpace, all_full};
use crate::canvas::{BlendMode, Canvas, ClipMask};
use crate::function::{EvalScratch, Function};
use crate::geom::{Matrix, Point};

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_function_generic(
    domain: &[f64; 4],
    function: &Function,
    space: DirectSpace,
    canvas: &mut Canvas,
    mask: &ClipMask,
    alpha: f64,
    mode: BlendMode,
    inverse: Matrix,
    bounds: (u32, u32, u32, u32),
) {
    let (min_x, max_x, min_y, max_y) = bounds;
    let opaque = mode == BlendMode::Normal && alpha >= 1.0;
    let axis_aligned = inverse.b == 0.0 && inverse.c == 0.0;
    let in_unit = function.range_in_unit(space.components());
    if axis_aligned && function.depends_on_first_input_only() {
        paint_columns(
            domain, function, space, in_unit, canvas, mask, alpha, mode, inverse, bounds,
        );
        return;
    }
    let mut colours = Vec::new();
    let mut scratch = EvalScratch::default();
    let components = space.components();
    let calc = if in_unit {
        function.calculator_fast()
    } else {
        None
    };
    let mut fixed = [0.0; 4];
    let mut eval_bytes = |local_x: f64, local_y: f64| -> [u8; 3] {
        if let Some(calc) = &calc
            && calc
                .eval_pair(local_x, local_y, components, &mut fixed, &mut scratch)
                .is_some()
        {
            return space.bytes_in_unit(&fixed);
        }
        function.eval_into_scratch(&[local_x, local_y], &mut colours, &mut scratch);
        if in_unit {
            space.bytes_in_unit_slice(&colours)
        } else {
            space.bytes(&colours)
        }
    };
    let canvas_w = canvas.width() as usize;
    let canvas_h = canvas.height();
    let min_x_usize = usize::try_from(min_x).unwrap_or(0);
    let max_x_usize = usize::try_from(max_x).unwrap_or(0);
    if axis_aligned {
        let width = usize::try_from(max_x.saturating_sub(min_x)).unwrap_or(0);
        let mut columns: Vec<f64> = Vec::with_capacity(width);
        let mut valid_start = 0usize;
        let mut valid_end = 0usize;
        let mut started = false;
        for pixel_x in min_x..max_x {
            let point_x = f64::from(pixel_x) + 0.5;
            let local_x = inverse.a * point_x + inverse.e;
            if local_x < domain[0] || local_x > domain[1] {
                if started {
                    break;
                }
                continue;
            }
            if !started {
                valid_start = pixel_x as usize;
                started = true;
            }
            columns.push(local_x);
            valid_end = pixel_x as usize + 1;
        }
        if columns.is_empty() {
            return;
        }
        for y in min_y..max_y {
            let row = mask.row(y);
            let start = min_x_usize.min(row.len());
            let end = max_x_usize.min(row.len());
            if start >= end {
                continue;
            }
            let row = &row[start..end];
            let Some(first) = row.iter().position(|&coverage| coverage > 0) else {
                continue;
            };
            let last = row
                .iter()
                .rposition(|&coverage| coverage > 0)
                .unwrap_or(first);
            let point_y = f64::from(y) + 0.5;
            let row_y = inverse.d * point_y + inverse.f;
            if row_y < domain[2] || row_y > domain[3] {
                continue;
            }
            let left = (start + first).max(valid_start);
            let right = (start + last + 1).min(valid_end);
            if left >= right {
                continue;
            }
            canvas.touch_row(y);
            let covered = &row[left - start..right - start];
            let cols = &columns[left - valid_start..right - valid_start];
            if opaque && all_full(covered) && right <= canvas_w && y < canvas_h {
                let dst = &mut canvas.row_bytes_mut(y)[left * 4..right * 4];
                for (chunk, &local_x) in dst.as_chunks_mut::<4>().0.iter_mut().zip(cols) {
                    let [r, g, b] = eval_bytes(local_x, row_y);
                    *chunk = [r, g, b, 255];
                }
                continue;
            }
            for (offset, (&coverage_byte, &local_x)) in covered.iter().zip(cols).enumerate() {
                if coverage_byte == 0 {
                    continue;
                }
                let pixel_x = u32::try_from(left + offset).unwrap_or(0);
                let bytes = eval_bytes(local_x, row_y);
                if opaque && coverage_byte == 255 {
                    canvas.write_rgb_untouched(pixel_x, y, bytes);
                } else {
                    let coverage = f64::from(coverage_byte) / 255.0;
                    canvas.blend_rgb_untouched(pixel_x, y, bytes, alpha * coverage, mode);
                }
            }
        }
        return;
    }
    for y in min_y..max_y {
        let row = mask.row(y);
        let start = min_x_usize.min(row.len());
        let end = max_x_usize.min(row.len());
        if start >= end {
            continue;
        }
        let row = &row[start..end];
        let Some(first) = row.iter().position(|&coverage| coverage > 0) else {
            continue;
        };
        let last = row
            .iter()
            .rposition(|&coverage| coverage > 0)
            .unwrap_or(first);
        let point_y = f64::from(y) + 0.5;
        canvas.touch_row(y);
        let left = start + first;
        let right = start + last + 1;
        let covered = &row[first..last + 1];
        if opaque && all_full(covered) && right <= canvas_w && y < canvas_h {
            let dst = &mut canvas.row_bytes_mut(y)[left * 4..right * 4];
            for (chunk, offset) in dst.as_chunks_mut::<4>().0.iter_mut().zip(first..last + 1) {
                let point_x = f64::from(u32::try_from(start + offset).unwrap_or(0)) + 0.5;
                let local = inverse.apply(Point::new(point_x, point_y));
                if local.x < domain[0]
                    || local.x > domain[1]
                    || local.y < domain[2]
                    || local.y > domain[3]
                {
                    continue;
                }
                let [r, g, b] = eval_bytes(local.x, local.y);
                *chunk = [r, g, b, 255];
            }
            continue;
        }
        for (offset, &coverage_byte) in row.iter().enumerate().take(last + 1).skip(first) {
            if coverage_byte == 0 {
                continue;
            }
            let pixel_x = u32::try_from(start + offset).unwrap_or(0);
            let point_x = f64::from(pixel_x) + 0.5;
            let local = inverse.apply(Point::new(point_x, point_y));
            if local.x < domain[0]
                || local.x > domain[1]
                || local.y < domain[2]
                || local.y > domain[3]
            {
                continue;
            }
            let bytes = eval_bytes(local.x, local.y);
            if opaque && coverage_byte == 255 {
                canvas.write_rgb_untouched(pixel_x, y, bytes);
            } else {
                let coverage = f64::from(coverage_byte) / 255.0;
                canvas.blend_rgb_untouched(pixel_x, y, bytes, alpha * coverage, mode);
            }
        }
    }
}

/// Paint a shading function that depends only on `x` on an axis-aligned
/// transform: the output colour is constant down every column, so evaluate it
/// once per column and copy the whole RGBA row where coverage is opaque.
#[allow(clippy::too_many_arguments)]
fn paint_columns(
    domain: &[f64; 4],
    function: &Function,
    space: DirectSpace,
    in_unit: bool,
    canvas: &mut Canvas,
    mask: &ClipMask,
    alpha: f64,
    mode: BlendMode,
    inverse: Matrix,
    bounds: (u32, u32, u32, u32),
) {
    let (min_x, max_x, min_y, max_y) = bounds;
    let opaque = mode == BlendMode::Normal && alpha >= 1.0;
    let width = usize::try_from(max_x.saturating_sub(min_x)).unwrap_or(0);
    let mut columns: Vec<Option<[u8; 3]>> = Vec::with_capacity(width);
    let mut colours = Vec::new();
    let mut scratch = EvalScratch::default();
    let mut valid_start = 0usize;
    let mut valid_end = 0usize;
    let mut started = false;
    for pixel_x in min_x..max_x {
        let point_x = f64::from(pixel_x) + 0.5;
        let local_x = inverse.a * point_x + inverse.e;
        let entry = if local_x < domain[0] || local_x > domain[1] {
            None
        } else {
            function.eval_into_scratch(&[local_x], &mut colours, &mut scratch);
            Some(if in_unit {
                space.bytes_in_unit_slice(&colours)
            } else {
                space.bytes(&colours)
            })
        };
        if entry.is_some() {
            if !started {
                valid_start = pixel_x as usize;
                started = true;
            }
            valid_end = pixel_x as usize + 1;
        }
        columns.push(entry);
    }
    if !started {
        return;
    }
    let mut row_rgba = Vec::new();
    if columns[valid_start - min_x as usize..valid_end - min_x as usize]
        .iter()
        .all(Option::is_some)
    {
        row_rgba.reserve((valid_end - valid_start) * 4);
        for column in &columns[valid_start - min_x as usize..valid_end - min_x as usize] {
            let [r, g, b] = column.unwrap_or([0; 3]);
            row_rgba.extend_from_slice(&[r, g, b, 255]);
        }
    }
    let canvas_w = canvas.width() as usize;
    let canvas_h = canvas.height();
    for y in min_y..max_y {
        let row = mask.row(y);
        let start = usize::try_from(min_x).unwrap_or(0).min(row.len());
        let end = usize::try_from(max_x).unwrap_or(0).min(row.len());
        if start >= end {
            continue;
        }
        let row = &row[start..end];
        let Some(first) = row.iter().position(|&coverage| coverage > 0) else {
            continue;
        };
        let last = row
            .iter()
            .rposition(|&coverage| coverage > 0)
            .unwrap_or(first);
        let point_y = f64::from(y) + 0.5;
        let row_y = inverse.d * point_y + inverse.f;
        if row_y < domain[2] || row_y > domain[3] {
            continue;
        }
        let left = (start + first).max(valid_start);
        let right = (start + last + 1).min(valid_end);
        if left >= right {
            continue;
        }
        canvas.touch_row(y);
        let covered = &row[left - start..right - start];
        if opaque && !row_rgba.is_empty() && all_full(covered) && right <= canvas_w && y < canvas_h
        {
            let dst = &mut canvas.row_bytes_mut(y)[left * 4..right * 4];
            let from = (left - valid_start) * 4;
            dst.copy_from_slice(&row_rgba[from..from + (right - left) * 4]);
            continue;
        }
        for (offset, &coverage_byte) in row.iter().enumerate().take(last + 1).skip(first) {
            if coverage_byte == 0 {
                continue;
            }
            let Some(bytes) = columns[offset] else {
                continue;
            };
            let pixel_x = u32::try_from(start + offset).unwrap_or(0);
            if opaque && coverage_byte == 255 {
                canvas.write_rgb_untouched(pixel_x, y, bytes);
            } else {
                let coverage = f64::from(coverage_byte) / 255.0;
                canvas.blend_rgb_untouched(pixel_x, y, bytes, alpha * coverage, mode);
            }
        }
    }
}

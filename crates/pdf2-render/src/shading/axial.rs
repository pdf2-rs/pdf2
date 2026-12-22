//! Row and column fast paths for horizontal and vertical axial shadings.

use super::{Kind, Shading};
use crate::canvas::{BlendMode, Canvas, ClipMask};
use crate::function::EvalScratch;
use crate::geom::{Matrix, Point};

/// Paint a horizontal or vertical axial shading on an axis-aligned transform:
/// its position along the axis depends only on `x` or `y`, so its colour is
/// constant down each column or across each row. Returns `false` when the
/// shading does not meet those conditions.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint(
    shading: &Shading,
    canvas: &mut Canvas,
    mask: &ClipMask,
    alpha: f64,
    mode: BlendMode,
    inverse: Matrix,
    bounds: (u32, u32, u32, u32),
) -> bool {
    let Kind::Axial { coords, .. } = &shading.kind else {
        return false;
    };
    if inverse.b != 0.0 || inverse.c != 0.0 {
        return false;
    }
    if coords[2] == coords[0] && coords[3] != coords[1] {
        paint_vertical(shading, canvas, mask, alpha, mode, inverse, bounds);
        return true;
    }
    if coords[3] != coords[1] {
        return false;
    }
    let (min_x, max_x, min_y, max_y) = bounds;
    let width = usize::try_from(max_x.saturating_sub(min_x)).unwrap_or(0);
    let mut columns: Vec<Option<[u8; 3]>> = Vec::with_capacity(width);
    let mut colours = Vec::new();
    let mut scratch = EvalScratch::default();
    let mut color_scratch = super::ColorScratch::default();
    let sample_y = f64::from(min_y) + 0.5;
    for pixel_x in min_x..max_x {
        let point_x = f64::from(pixel_x) + 0.5;
        let local = inverse.apply(Point::new(point_x, sample_y));
        columns.push(
            shading
                .colour_at(
                    local.x,
                    local.y,
                    &mut colours,
                    &mut scratch,
                    &mut color_scratch,
                )
                .map(|colour| colour.to_bytes()),
        );
    }
    let mut valid_start = 0usize;
    let mut valid_end = 0usize;
    let mut started = false;
    for (index, column) in columns.iter().enumerate() {
        if column.is_some() {
            if !started {
                valid_start = index;
                started = true;
            }
            valid_end = index + 1;
        }
    }
    if !started {
        return true;
    }
    let min_x_usize = usize::try_from(min_x).unwrap_or(0);
    let mut row_rgba = Vec::new();
    let mut row_cols = Vec::new();
    if columns[valid_start..valid_end].iter().all(Option::is_some) {
        row_rgba.reserve((valid_end - valid_start) * 4);
        row_cols.reserve(valid_end - valid_start);
        for column in &columns[valid_start..valid_end] {
            let rgb = column.unwrap_or([0; 3]);
            row_rgba.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
            row_cols.push(rgb);
        }
    }
    let opaque = mode == BlendMode::Normal && alpha >= 1.0;
    let normal_plain = mode == BlendMode::Normal && !canvas.is_group();
    let canvas_w = canvas.width() as usize;
    let canvas_h = canvas.height();
    for y in min_y..max_y {
        let row = mask.row(y);
        let start = min_x_usize.min(row.len());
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
        let left = (start + first).max(min_x_usize + valid_start);
        let right = (start + last + 1).min(min_x_usize + valid_end);
        if left >= right {
            continue;
        }
        canvas.touch_row(y);
        let covered = &row[left - start..right - start];
        if opaque
            && !row_rgba.is_empty()
            && super::fast::all_full(covered)
            && right <= canvas_w
            && y < canvas_h
        {
            let dst = &mut canvas.row_bytes_mut(y)[left * 4..right * 4];
            let from = (left - min_x_usize - valid_start) * 4;
            dst.copy_from_slice(&row_rgba[from..from + (right - left) * 4]);
            continue;
        }
        if normal_plain && !row_cols.is_empty() && right <= canvas_w && y < canvas_h {
            let base = left - min_x_usize - valid_start;
            let mut index = 0;
            while index < covered.len() {
                if covered[index] == 0 {
                    index += 1;
                    continue;
                }
                if covered[index] != 255 {
                    let pixel_x = u32::try_from(left + index).unwrap_or(0);
                    let coverage = f64::from(covered[index]) / 255.0;
                    canvas.blend_rgb_untouched(
                        pixel_x,
                        y,
                        row_cols[base + index],
                        alpha * coverage,
                        mode,
                    );
                    index += 1;
                    continue;
                }
                let start = index;
                index += 1;
                while index < covered.len() && covered[index] == 255 {
                    index += 1;
                }
                canvas.blend_normal_run(
                    y,
                    left + start,
                    &row_cols[base + start..base + index],
                    alpha,
                );
            }
            continue;
        }
        for (offset, &coverage_byte) in row.iter().enumerate().take(last + 1).skip(first) {
            if coverage_byte == 0 {
                continue;
            }
            let pixel_x_usize = start + offset;
            let Some(bytes) = columns[pixel_x_usize - min_x_usize] else {
                continue;
            };
            let pixel_x = u32::try_from(pixel_x_usize).unwrap_or(0);
            if opaque && coverage_byte == 255 {
                canvas.write_rgb_untouched(pixel_x, y, bytes);
            } else {
                let coverage = f64::from(coverage_byte) / 255.0;
                canvas.blend_rgb_untouched(pixel_x, y, bytes, alpha * coverage, mode);
            }
        }
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn paint_vertical(
    shading: &Shading,
    canvas: &mut Canvas,
    mask: &ClipMask,
    alpha: f64,
    mode: BlendMode,
    inverse: Matrix,
    bounds: (u32, u32, u32, u32),
) {
    let (min_x, max_x, min_y, max_y) = bounds;
    let opaque = mode == BlendMode::Normal && alpha >= 1.0;
    let min_x_usize = usize::try_from(min_x).unwrap_or(0);
    let max_x_usize = usize::try_from(max_x).unwrap_or(0);
    let sample_x = f64::from(min_x) + 0.5;
    let mut colours = Vec::new();
    let mut scratch = EvalScratch::default();
    let mut color_scratch = super::ColorScratch::default();
    let canvas_w = canvas.width() as usize;
    let canvas_h = canvas.height();
    for y in min_y..max_y {
        let point_y = f64::from(y) + 0.5;
        let local = inverse.apply(Point::new(sample_x, point_y));
        let Some(colour) = shading.colour_at(
            local.x,
            local.y,
            &mut colours,
            &mut scratch,
            &mut color_scratch,
        ) else {
            continue;
        };
        let bytes = colour.to_bytes();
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
        let left = start + first;
        let right = start + last + 1;
        canvas.touch_row(y);
        let covered = &row[first..last + 1];
        if opaque && super::fast::all_full(covered) && right <= canvas_w && y < canvas_h {
            let dst = &mut canvas.row_bytes_mut(y)[left * 4..right * 4];
            for chunk in dst.as_chunks_mut::<4>().0 {
                *chunk = [bytes[0], bytes[1], bytes[2], 255];
            }
            continue;
        }
        for (offset, &coverage_byte) in covered.iter().enumerate() {
            if coverage_byte == 0 {
                continue;
            }
            let pixel_x = u32::try_from(left + offset).unwrap_or(0);
            if opaque && coverage_byte == 255 {
                canvas.write_rgb_untouched(pixel_x, y, bytes);
            } else {
                let coverage = f64::from(coverage_byte) / 255.0;
                canvas.blend_rgb_untouched(pixel_x, y, bytes, alpha * coverage, mode);
            }
        }
    }
}

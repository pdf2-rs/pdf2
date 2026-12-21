//! Column fast path for horizontal axial gradients.

use super::fast::all_full;
use super::{ColorScratch, Kind, Shading};
use crate::canvas::{BlendMode, Canvas, ClipMask};
use crate::function::EvalScratch;
use crate::geom::Point;

/// Paint a horizontal axial gradient on an axis-aligned transform by
/// evaluating its colour once per column and reusing it down every row.
///
/// Returns `false` when the shading is not a horizontal axial gradient or the
/// transform is not axis-aligned, leaving the general path to handle it.
pub(super) fn paint(
    shading: &Shading,
    canvas: &mut Canvas,
    mask: &ClipMask,
    alpha: f64,
    mode: BlendMode,
) -> bool {
    let Kind::Axial { coords, .. } = &shading.kind else {
        return false;
    };
    let (x0, y0, x1, y1) = (coords[0], coords[1], coords[2], coords[3]);
    let (dx, dy) = (x1 - x0, y1 - y0);
    if dy != 0.0 || dx == 0.0 {
        return false;
    }
    let Some(inverse) = shading.matrix().invert() else {
        return false;
    };
    if inverse.b != 0.0 || inverse.c != 0.0 {
        return false;
    }
    let width = canvas.width();
    let height = canvas.height();
    if width == 0 || height == 0 {
        return false;
    }
    let width_usize = width as usize;
    let mut columns: Vec<Option<[u8; 3]>> = Vec::with_capacity(width_usize);
    let mut colours = Vec::new();
    let mut scratch = EvalScratch::default();
    let mut color_scratch = ColorScratch::default();
    // `inverse` is axis-aligned, so the source column is fixed for every row
    // and `local_y` only contributes a signed zero (`dy == 0`). A column whose
    // horizontal term is zero could carry that sign into the parameter, so it
    // falls back to the general per-pixel path for exactness.
    let local_y = inverse.apply(Point::new(0.5, 0.5)).y;
    if !local_y.is_finite() {
        return false;
    }
    for pixel_x in 0..width {
        let local_x = inverse.apply(Point::new(f64::from(pixel_x) + 0.5, 0.5)).x;
        let first = (local_x - x0) * dx;
        if first == 0.0 || !first.is_finite() {
            return false;
        }
        let colour = shading.colour_at(
            local_x,
            local_y,
            &mut colours,
            &mut scratch,
            &mut color_scratch,
        );
        columns.push(colour.map(|colour| colour.to_bytes()));
    }
    let all_painted = columns.iter().all(Option::is_some);
    let mut row_rgba = Vec::new();
    if all_painted {
        row_rgba.reserve(width_usize * 4);
        for column in &columns {
            let [r, g, b] = column.unwrap_or([0; 3]);
            row_rgba.extend_from_slice(&[r, g, b, 255]);
        }
    }
    let opaque = mode == BlendMode::Normal && alpha >= 1.0;
    for y in 0..height {
        let row = mask.row(y);
        let end = width_usize.min(row.len());
        if end == 0 {
            continue;
        }
        let row = &row[..end];
        let Some(first) = row.iter().position(|&coverage| coverage > 0) else {
            continue;
        };
        let last = row
            .iter()
            .rposition(|&coverage| coverage > 0)
            .unwrap_or(first);
        canvas.touch_row(y);
        let covered = &row[first..last + 1];
        if opaque && all_painted && all_full(covered) && last < width_usize {
            let dst = &mut canvas.row_bytes_mut(y)[first * 4..(last + 1) * 4];
            dst.copy_from_slice(&row_rgba[first * 4..(last + 1) * 4]);
            continue;
        }
        for (offset, &coverage_byte) in row.iter().enumerate().take(last + 1).skip(first) {
            if coverage_byte == 0 {
                continue;
            }
            let Some(bytes) = columns[offset] else {
                continue;
            };
            let coverage = f64::from(coverage_byte) / 255.0;
            #[allow(clippy::cast_possible_truncation)]
            canvas.blend_rgb_untouched(offset as u32, y, bytes, alpha * coverage, mode);
        }
    }
    true
}

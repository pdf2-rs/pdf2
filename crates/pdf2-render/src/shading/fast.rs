//! Direct byte painting for the RGB-convertible shading spaces.

use super::{Kind, Shading, Space};
use crate::canvas::{BlendMode, Canvas, ClipMask, component_to_byte};
use crate::geom::{Matrix, Point};

/// A colour space whose components convert straight to RGB bytes.
#[derive(Clone, Copy)]
pub(super) enum DirectSpace {
    Gray,
    Rgb,
    Cmyk,
}

impl DirectSpace {
    fn of(space: &Space) -> Option<Self> {
        match space {
            Space::Gray => Some(Self::Gray),
            Space::Rgb => Some(Self::Rgb),
            Space::Cmyk => Some(Self::Cmyk),
            _ => None,
        }
    }

    fn components(self) -> usize {
        match self {
            Self::Gray => 1,
            Self::Rgb => 3,
            Self::Cmyk => 4,
        }
    }

    #[inline]
    pub(super) fn bytes(self, values: &[f64]) -> [u8; 3] {
        match self {
            Self::Gray => {
                let byte = component_to_byte(clamp01(at(values, 0)));
                [byte; 3]
            }
            Self::Rgb => [
                component_to_byte(clamp01(at(values, 0))),
                component_to_byte(clamp01(at(values, 1))),
                component_to_byte(clamp01(at(values, 2))),
            ],
            Self::Cmyk => {
                let c = clamp01(at(values, 0));
                let m = clamp01(at(values, 1));
                let y = clamp01(at(values, 2));
                let one_minus_k = 1.0 - clamp01(at(values, 3));
                [
                    component_to_byte((1.0 - c) * one_minus_k),
                    component_to_byte((1.0 - m) * one_minus_k),
                    component_to_byte((1.0 - y) * one_minus_k),
                ]
            }
        }
    }

    #[inline]
    fn bytes_in_unit_slice(self, values: &[f64]) -> [u8; 3] {
        match self {
            Self::Gray => [byte_in_unit(at(values, 0)); 3],
            Self::Rgb => [
                byte_in_unit(at(values, 0)),
                byte_in_unit(at(values, 1)),
                byte_in_unit(at(values, 2)),
            ],
            Self::Cmyk => {
                let one_minus_k = 1.0 - at(values, 3);
                [
                    byte_in_unit((1.0 - at(values, 0)) * one_minus_k),
                    byte_in_unit((1.0 - at(values, 1)) * one_minus_k),
                    byte_in_unit((1.0 - at(values, 2)) * one_minus_k),
                ]
            }
        }
    }

    /// [`DirectSpace::bytes`] for values the shading's function already clamped
    /// into `[0, 1]` (or NaN, which still converts to zero): the clamps in
    /// [`clamp01`] and [`component_to_byte`] are then exact no-ops.
    #[inline]
    pub(super) fn bytes_in_unit(self, values: &[f64; 4]) -> [u8; 3] {
        match self {
            Self::Gray => [byte_in_unit(values[0]); 3],
            Self::Rgb => [
                byte_in_unit(values[0]),
                byte_in_unit(values[1]),
                byte_in_unit(values[2]),
            ],
            Self::Cmyk => {
                let one_minus_k = 1.0 - values[3];
                [
                    byte_in_unit((1.0 - values[0]) * one_minus_k),
                    byte_in_unit((1.0 - values[1]) * one_minus_k),
                    byte_in_unit((1.0 - values[2]) * one_minus_k),
                ]
            }
        }
    }
}

#[inline]
fn at(values: &[f64], index: usize) -> f64 {
    values.get(index).copied().unwrap_or(0.0)
}

#[inline]
fn byte_in_unit(value: f64) -> u8 {
    // On wasm32 `f64::round` is an out-of-line libcall (the instruction
    // rounds ties to even). For the `[0, 1]` (or NaN) values this conversion
    // receives, adding the largest `f64` below `0.5` and truncating is
    // bit-identical to `(value * 255.0).round()`. Converting through `u32`
    // keeps the saturating cast to one float-to-int instruction: the result is
    // at most 255 for these inputs (and NaN becomes zero), so the final `u8`
    // truncation cannot lose a value that needed clamping.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let byte = (((value * 255.0) + 0.499_999_999_999_999_94) as u32) as u8;
    byte
}

#[inline]
fn clamp01(value: f64) -> f64 {
    value.clamp(0.0, 1.0)
}

pub(super) fn clamped(values: &[f64], index: usize) -> f64 {
    clamp01(values.get(index).copied().unwrap_or(0.0))
}

/// Whether every coverage byte is fully opaque, compared eight at a time.
#[inline]
pub(super) fn all_full(coverage: &[u8]) -> bool {
    let (chunks, tail) = coverage.as_chunks::<8>();
    chunks.iter().all(|chunk| *chunk == [255; 8]) && tail.iter().all(|&byte| byte == 255)
}

/// Paint a shading whose space converts directly to RGB bytes; returns whether it did.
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
    let Some(space) = DirectSpace::of(&shading.space) else {
        return false;
    };
    if let Kind::Function { domain, function } = &shading.kind
        && let Some(sampled) = function.sampled2()
    {
        match sampled.outputs() {
            1 => paint_sampled::<1>(
                domain, &sampled, space, canvas, mask, alpha, mode, inverse, bounds,
            ),
            2 => paint_sampled::<2>(
                domain, &sampled, space, canvas, mask, alpha, mode, inverse, bounds,
            ),
            3 => paint_sampled::<3>(
                domain, &sampled, space, canvas, mask, alpha, mode, inverse, bounds,
            ),
            _ => paint_sampled::<4>(
                domain, &sampled, space, canvas, mask, alpha, mode, inverse, bounds,
            ),
        }
        return true;
    }
    if let Kind::Function { domain, function } = &shading.kind {
        paint_function_generic(
            domain, function, space, canvas, mask, alpha, mode, inverse, bounds,
        );
    } else {
        paint_generic(shading, space, canvas, mask, alpha, mode, inverse, bounds);
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn paint_sampled<const N: usize>(
    domain: &[f64; 4],
    sampled: &crate::function_sample::Sampled2<'_>,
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
    if axis_aligned && sampled.is_bilinear() {
        match space {
            DirectSpace::Gray => super::bilinear::paint::<N, 0>(
                domain, sampled, canvas, mask, alpha, mode, inverse, bounds,
            ),
            DirectSpace::Rgb => super::bilinear::paint::<N, 1>(
                domain, sampled, canvas, mask, alpha, mode, inverse, bounds,
            ),
            DirectSpace::Cmyk => super::bilinear::paint::<N, 2>(
                domain, sampled, canvas, mask, alpha, mode, inverse, bounds,
            ),
        }
        return;
    }
    let in_unit = sampled.range_in_unit();
    let mut values = [0.0; 4];
    if axis_aligned {
        let width = usize::try_from(max_x.saturating_sub(min_x)).unwrap_or(0);
        let mut columns = Vec::with_capacity(width);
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
            columns.push(x_axis);
            column_end = pixel_x as usize + 1;
        }
        if columns.is_empty() {
            return;
        }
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
                for (pixel, x_axis) in dst.as_chunks_mut::<4>().0.iter_mut().zip(cols) {
                    sampled.eval_prepared::<N>(*x_axis, y_axis, &mut values);
                    let [r, g, b] = if in_unit {
                        space.bytes_in_unit(&values)
                    } else {
                        space.bytes(&values)
                    };
                    pixel.copy_from_slice(&[r, g, b, 255]);
                }
                continue;
            }
            for (offset, (&coverage_byte, x_axis)) in covered.iter().zip(cols).enumerate() {
                if coverage_byte == 0 {
                    continue;
                }
                let pixel_x = u32::try_from(left + offset).unwrap_or(0);
                sampled.eval_prepared::<N>(*x_axis, y_axis, &mut values);
                let bytes = if in_unit {
                    space.bytes_in_unit(&values)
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
        return;
    }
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
        canvas.touch_row(y);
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
            sampled.eval::<N>(local.x, local.y, &mut values);
            let bytes = if in_unit {
                space.bytes_in_unit(&values)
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

#[allow(clippy::too_many_arguments)]
fn paint_function_generic(
    domain: &[f64; 4],
    function: &crate::function::Function,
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
    let mut colours = Vec::new();
    let mut scratch = crate::function::EvalScratch::default();
    let width = usize::try_from(max_x.saturating_sub(min_x)).unwrap_or(0);
    let mut columns = Vec::with_capacity(if axis_aligned { width } else { 0 });
    if axis_aligned {
        for pixel_x in min_x..max_x {
            let point_x = f64::from(pixel_x) + 0.5;
            let local_x = inverse.a * point_x + inverse.e;
            columns.push(if local_x < domain[0] || local_x > domain[1] {
                None
            } else {
                Some(local_x)
            });
        }
    }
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
        if axis_aligned && (row_y < domain[2] || row_y > domain[3]) {
            continue;
        }
        canvas.touch_row(y);
        for (offset, &coverage_byte) in row.iter().enumerate().take(last + 1).skip(first) {
            if coverage_byte == 0 {
                continue;
            }
            let (local_x, local_y) = if axis_aligned {
                let Some(local_x) = columns[offset] else {
                    continue;
                };
                (local_x, row_y)
            } else {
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
                (local.x, local.y)
            };
            let pixel_x = u32::try_from(start + offset).unwrap_or(0);
            function.eval_into_scratch(&[local_x, local_y], &mut colours, &mut scratch);
            let bytes = if in_unit {
                space.bytes_in_unit_slice(&colours)
            } else {
                space.bytes(&colours)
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

#[allow(clippy::too_many_arguments)]
fn paint_generic(
    shading: &Shading,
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
    let mut colours = Vec::new();
    let mut scratch = crate::function::EvalScratch::default();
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
        canvas.touch_row(y);
        for (offset, &coverage_byte) in row.iter().enumerate().take(last + 1).skip(first) {
            if coverage_byte == 0 {
                continue;
            }
            let pixel_x = u32::try_from(start + offset).unwrap_or(0);
            let point_x = f64::from(pixel_x) + 0.5;
            let local = if axis_aligned {
                Point::new(inverse.a * point_x + inverse.e, row_y)
            } else {
                inverse.apply(Point::new(point_x, point_y))
            };
            if !shading.values_at(local.x, local.y, &mut colours, &mut scratch) {
                continue;
            }
            let bytes = space.bytes(&colours);
            if opaque && coverage_byte == 255 {
                canvas.write_rgb_untouched(pixel_x, y, bytes);
            } else {
                let coverage = f64::from(coverage_byte) / 255.0;
                canvas.blend_rgb_untouched(pixel_x, y, bytes, alpha * coverage, mode);
            }
        }
    }
}

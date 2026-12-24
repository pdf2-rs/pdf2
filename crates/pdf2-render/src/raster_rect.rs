//! Exact fast path for filling one axis-aligned device rectangle.
//!
//! The general polygon rasteriser buckets edges, sorts crossings and merges
//! four sub-scanlines per row. A rectangle's two vertical edges put the same
//! span in every active sub-scanline, so the coverage of each pixel is simply
//! that sub-scanline count times the horizontal overlap; this module repeats
//! the same `accumulate_span` arithmetic for each active sub-scanline so the
//! painted bytes stay bit-for-bit identical.

use crate::canvas::{BlendMode, Canvas, ClipMask, Color, NormalByteLut};
use crate::geom::Matrix;
use crate::path::{Path, Segment};

/// The device-space rectangle `[x0, y0, x1, y1]` when `path` is exactly one
/// closed four-line axis-aligned rectangle.
pub(crate) fn axis_aligned_rect(path: &Path, ctm: Matrix) -> Option<(f64, f64, f64, f64)> {
    if path.subpaths.len() != 1 {
        return None;
    }
    let subpath = &path.subpaths[0];
    if subpath.segments.len() != 3 {
        return None;
    }
    let mut points = [ctm.apply(subpath.start); 4];
    for (slot, segment) in points.iter_mut().skip(1).zip(&subpath.segments) {
        let Segment::Line(point) = segment else {
            return None;
        };
        *slot = ctm.apply(*point);
    }
    let (mut x0, mut x1) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut y0, mut y1) = (f64::INFINITY, f64::NEG_INFINITY);
    for point in &points {
        if !point.x.is_finite() || !point.y.is_finite() {
            return None;
        }
        x0 = x0.min(point.x);
        x1 = x1.max(point.x);
        y0 = y0.min(point.y);
        y1 = y1.max(point.y);
    }
    if x0 >= x1 || y0 >= y1 || (y1 - y0).abs() < f64::EPSILON {
        return None;
    }
    let mut corners = [[false; 2]; 2];
    for (index, point) in points.iter().enumerate() {
        let column = if point.x == x0 {
            0
        } else if point.x == x1 {
            1
        } else {
            return None;
        };
        let row = if point.y == y0 {
            0
        } else if point.y == y1 {
            1
        } else {
            return None;
        };
        if corners[row][column] {
            return None;
        }
        corners[row][column] = true;
        let next = points[(index + 1) % 4];
        if point.x != next.x && point.y != next.y {
            return None;
        }
    }
    if corners.iter().flatten().all(|seen| *seen) {
        Some((x0, y0, x1, y1))
    } else {
        None
    }
}

/// Add one vertical-edge span's horizontal coverage to `coverage`, matching
/// [`crate::raster::fill_polygons_with`]'s `accumulate_span` arithmetic.
#[inline]
fn accumulate_span(start: f64, end: f64, low_x: i64, high_x: i64, coverage: &mut [f64]) {
    #[allow(clippy::cast_possible_truncation)]
    let first = (start.floor() as i64).max(low_x);
    #[allow(clippy::cast_possible_truncation)]
    let past = (end.ceil() as i64).min(high_x);
    if first >= past {
        return;
    }
    #[allow(clippy::cast_possible_truncation)]
    let full_from = (start.ceil() as i64).max(first);
    #[allow(clippy::cast_possible_truncation)]
    let full_past = (end.floor() as i64).min(past);
    let (full_lo, full_hi) = if full_from < full_past {
        (full_from, full_past)
    } else {
        (first, first)
    };
    for x in (first..full_lo).chain(full_hi..past) {
        #[allow(clippy::cast_precision_loss)]
        let left = (x as f64).max(start);
        #[allow(clippy::cast_precision_loss)]
        let right = ((x + 1) as f64).min(end);
        if right > left {
            let index = usize::try_from(x - low_x).unwrap_or(0);
            coverage[index] += (right - left).min(1.0);
        }
    }
    let from = usize::try_from(full_lo - low_x).unwrap_or(0);
    let to = usize::try_from(full_hi - low_x).unwrap_or(0);
    for value in &mut coverage[from..to] {
        *value += 1.0;
    }
}

/// Fill the device rectangle `(x0, y0, x1, y1)` with the same coverage and
/// blending arithmetic as the general polygon rasteriser.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fill_rect(
    canvas: &mut Canvas,
    mask: &ClipMask,
    (x0, y0, x1, y1): (f64, f64, f64, f64),
    color: Color,
    alpha: f64,
    mode: BlendMode,
    coverage: &mut Vec<f64>,
) {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let first_row = ((y0 - 0.5).ceil().max(0.0) as u32).min(canvas.height());
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let past_last = ((y1 - 0.5).ceil().max(0.0) as u32).min(canvas.height());
    let canvas_width = i64::from(canvas.width());
    #[allow(clippy::cast_possible_truncation)]
    let span_low = (x0.floor() as i64).clamp(0, canvas_width);
    #[allow(clippy::cast_possible_truncation)]
    let span_high = (x1.ceil() as i64).clamp(0, canvas_width);
    let low_x = span_low;
    let high_x = span_high;
    if low_x >= high_x {
        return;
    }
    let width = usize::try_from(high_x - low_x).unwrap_or(0);
    let [r, g, b] = color.to_bytes();
    let source = [
        f64::from(r) / 255.0,
        f64::from(g) / 255.0,
        f64::from(b) / 255.0,
    ];
    let opaque_normal = mode == BlendMode::Normal && !canvas.is_group();
    let full_mask = mask.covers_all(canvas.width(), canvas.height());
    let full_from = {
        #[allow(clippy::cast_possible_truncation)]
        let value = x0.ceil() as i64;
        value.max(low_x)
    };
    let full_past = {
        #[allow(clippy::cast_possible_truncation)]
        let value = x1.floor() as i64;
        value.min(high_x)
    };
    let (full_lo, full_hi) = if full_from < full_past {
        (full_from, full_past)
    } else {
        (low_x, low_x)
    };
    let edge_fraction = |x: i64, active: usize| -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let left = (x as f64).max(x0);
        #[allow(clippy::cast_precision_loss)]
        let right = ((x + 1) as f64).min(x1);
        if right <= left {
            return 0.0;
        }
        let overlap = (right - left).min(1.0);
        let mut covered = 0.0;
        for _ in 0..active {
            covered += overlap;
        }
        (covered / 4.0).min(1.0)
    };
    // The coverage of a row depends only on how many of the four sub-scanlines
    // cross the rectangle, and the x span is constant, so a rectangle's interior
    // rows all share one coverage vector; rebuild it only when `active` changes.
    let mut cached_active = 0usize;
    let mut normal_lut: Option<NormalByteLut> = None;
    for y in first_row..past_last {
        let mut active = 0usize;
        #[allow(clippy::cast_precision_loss)]
        let row = f64::from(y);
        for offset in [0.125, 0.375, 0.625, 0.875] {
            let sample = row + offset;
            if sample >= y0 && sample < y1 {
                active += 1;
            }
        }
        if active == 0 {
            continue;
        }
        canvas.touch_row(y);
        let row_base = y as usize * canvas.width() as usize * 4;
        // An opaque normal rectangle writes `[r, g, b, 255]` on its fully
        // covered interior: `blend_rgb_untouched`'s own Normal alpha-one path
        // does the same on a transparency-group canvas as on an opaque one, so
        // the row can be written whole and only the two fractional edge
        // columns need the group's per-pixel blend.
        if full_mask && mode == BlendMode::Normal && alpha >= 1.0 && active == 4 {
            if full_hi > full_lo {
                canvas.write_opaque_pixels(
                    row_base + usize::try_from(full_lo).unwrap_or(0) * 4,
                    usize::try_from(full_hi - full_lo).unwrap_or(0),
                    [r, g, b],
                );
            }
            for x in (low_x..full_lo).chain(full_hi..high_x) {
                let fraction = edge_fraction(x, 4);
                if fraction > 0.0 {
                    let pixel_offset = usize::try_from(x).unwrap_or(0);
                    let pixel_alpha = alpha * fraction;
                    if opaque_normal {
                        canvas.blend_normal_untouched(
                            row_base + pixel_offset * 4,
                            [r, g, b],
                            source,
                            pixel_alpha,
                        );
                    } else {
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        let pixel_x = pixel_offset as u32;
                        canvas.blend_rgb_untouched(pixel_x, y, [r, g, b], pixel_alpha, mode);
                    }
                }
            }
            continue;
        }
        // A solid rectangle in any other blend mode has the same full-coverage
        // interior: blend its pixels as one row run and leave only the two
        // fractional edge columns to the per-pixel path.
        if full_mask && !canvas.is_group() && active == 4 {
            if full_hi > full_lo {
                let low = usize::try_from(full_lo).unwrap_or(0);
                let count = usize::try_from(full_hi - full_lo).unwrap_or(0);
                if opaque_normal && alpha > 0.0 && alpha < 1.0 && count >= 64 {
                    let alpha = alpha.clamp(0.0, 1.0);
                    let ready = normal_lut
                        .as_ref()
                        .is_some_and(|table| table.matches(source, alpha));
                    if !ready {
                        normal_lut = Some(NormalByteLut::build(source, alpha));
                    }
                    let row = canvas.row_bytes_mut(y);
                    let run = &mut row[low * 4..(low + count) * 4];
                    if let Some(table) = normal_lut.as_ref() {
                        table.apply(run);
                    }
                } else {
                    canvas.blend_opaque_run(y, low, count, [r, g, b], alpha, mode);
                }
            }
            for x in (low_x..full_lo).chain(full_hi..high_x) {
                let fraction = edge_fraction(x, 4);
                if fraction > 0.0 {
                    let pixel_offset = usize::try_from(x).unwrap_or(0);
                    let pixel_alpha = alpha * fraction;
                    if opaque_normal {
                        canvas.blend_normal_untouched(
                            row_base + pixel_offset * 4,
                            [r, g, b],
                            source,
                            pixel_alpha,
                        );
                    } else {
                        #[allow(clippy::cast_possible_truncation)]
                        let pixel_x = pixel_offset as u32;
                        canvas.blend_rgb_untouched(pixel_x, y, [r, g, b], pixel_alpha, mode);
                    }
                }
            }
            continue;
        }
        if active != cached_active {
            coverage.clear();
            coverage.resize(width, 0.0);
            for _ in 0..active {
                accumulate_span(x0, x1, low_x, high_x, coverage);
            }
            cached_active = active;
        }
        let mask_row = mask.row(y);
        let low_x = usize::try_from(low_x).unwrap_or(0);
        let mut index = 0;
        while index < coverage.len() {
            let covered = coverage[index];
            if covered <= 0.0 {
                index += 1;
                continue;
            }
            let pixel_offset = low_x + index;
            let mask_coverage_byte = if full_mask {
                255
            } else {
                mask_row.get(pixel_offset).copied().unwrap_or(0)
            };
            if mask_coverage_byte == 0 {
                index += 1;
                continue;
            }
            let fraction = (covered / 4.0).min(1.0);
            // An opaque normal fill whose pixel is fully covered by both the
            // rectangle and the clip mask is exactly `[r, g, b, 255]`, what
            // `blend_normal_untouched` writes at alpha one: write the whole
            // covered run at once instead of calling the blend per pixel.
            if opaque_normal && alpha >= 1.0 && fraction >= 1.0 && mask_coverage_byte == 255 {
                let start = index;
                index += 1;
                while index < coverage.len() {
                    if coverage[index] < 4.0 {
                        break;
                    }
                    let offset = low_x + index;
                    let covered_mask = if full_mask {
                        255
                    } else {
                        mask_row.get(offset).copied().unwrap_or(0)
                    };
                    if covered_mask != 255 {
                        break;
                    }
                    index += 1;
                }
                canvas.write_opaque_pixels(
                    row_base + (low_x + start) * 4,
                    index - start,
                    [r, g, b],
                );
                continue;
            }
            let pixel_alpha = if full_mask {
                alpha * fraction
            } else {
                alpha * (f64::from(mask_coverage_byte) / 255.0) * fraction
            };
            if opaque_normal {
                canvas.blend_normal_untouched(
                    row_base + pixel_offset * 4,
                    [r, g, b],
                    source,
                    pixel_alpha,
                );
            } else {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let pixel_x = pixel_offset as u32;
                canvas.blend_rgb_untouched(pixel_x, y, [r, g, b], pixel_alpha, mode);
            }
            index += 1;
        }
    }
}

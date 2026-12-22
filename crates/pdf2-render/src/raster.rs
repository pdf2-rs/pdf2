//! Scanline rasterisation: filling polygons into the canvas through a clip mask,
//! and turning polygons into a clip mask.

use crate::canvas::{BlendMode, Canvas, ClipMask, Color, NormalByteLut};
use crate::geom::Point;

mod scratch;

/// One polygon edge, with the winding direction it contributes.
///
/// `dx_dy` is the horizontal step per device row, so a scanline advances an
/// active edge's x by one multiplication instead of recomputing the line
/// equation (and its division) for every sub-row of every glyph.
#[derive(Clone, Copy)]
pub(super) struct Edge {
    pub(super) x0: f64,
    pub(super) y0: f64,
    pub(super) low: f64,
    pub(super) high: f64,
    pub(super) dx_dy: f64,
    pub(super) winding: i32,
}
pub(super) fn edges_of(polygons: &[Vec<Point>]) -> Vec<Edge> {
    let mut edges = Vec::new();
    edges_of_into(polygons, &mut edges);
    edges
}
fn edges_of_into(polygons: &[Vec<Point>], edges: &mut Vec<Edge>) {
    edges.clear();
    for polygon in polygons {
        for index in 0..polygon.len() {
            let start = polygon[index];
            let end = polygon[(index + 1) % polygon.len()];
            if (start.y - end.y).abs() < f64::EPSILON {
                continue;
            }
            let winding = if end.y > start.y { 1 } else { -1 };
            edges.push(Edge {
                x0: start.x,
                y0: start.y,
                low: start.y.min(end.y),
                high: start.y.max(end.y),
                dx_dy: (end.x - start.x) / (end.y - start.y),
                winding,
            });
        }
    }
}
/// Horizontal spans of a scanline in device x, fractional at the ends.
///
/// Anti-aliasing needs the *fraction* of a pixel a span covers, so this returns
/// the exact crossing positions rather than rounding them; [`pixel_range`] does
/// the rounding for the clip mask, which is a boolean by nature.
#[cfg(test)]
fn spans_of(edges: &[Edge], row: f64, even_odd: bool) -> Vec<(f64, f64)> {
    let mut crossings = Vec::new();
    let mut spans = Vec::new();
    spans_into(edges, row, even_odd, &mut crossings, &mut spans);
    spans
}
/// [`spans_of`] with the caller's scratch buffers, so a page of glyphs does not
/// allocate two vectors per sub-scanline.
///
/// Called four times per device row per glyph, tens of millions of times for a
/// page of prose, so the sort is a hand-written insertion sort over the two to
/// six crossings that fit (the generic sort's setup costs more than the
/// comparisons) and the function is inlined into the row loop.
///
/// Native builds left these small row-loop helpers out of line, paying a call
/// per glyph row and active edge; forcing them inline is ~16% faster on
/// `book.pdf`. On wasm32 the forced inlining regressed the same page ~4.5%,
/// so wasm keeps the plain hint.
#[cfg_attr(not(target_arch = "wasm32"), inline(always))]
#[cfg_attr(target_arch = "wasm32", inline)]
pub(super) fn spans_into(
    edges: &[Edge],
    row: f64,
    even_odd: bool,
    crossings: &mut Vec<(f64, i32)>,
    result: &mut Vec<(f64, f64)>,
) {
    crossings.clear();
    result.clear();
    for edge in edges {
        if row < edge.low || row >= edge.high {
            continue;
        }
        crossings.push((edge.x0 + (row - edge.y0) * edge.dx_dy, edge.winding));
    }
    spans_from_crossings(crossings, even_odd, result);
}
/// Sort one sub-scanline's crossings and turn them into spans.
fn spans_from_crossings(
    crossings: &mut [(f64, i32)],
    even_odd: bool,
    result: &mut Vec<(f64, f64)>,
) {
    let count = crossings.len();
    if count <= 1 {
        return;
    }
    if count == 2 {
        let (first, second) = (crossings[0], crossings[1]);
        let (lo, hi) = if first.0.total_cmp(&second.0).is_gt() {
            (second, first)
        } else {
            (first, second)
        };
        if (even_odd || lo.1 != hi.1) && hi.0 > lo.0 {
            result.push((lo.0, hi.0));
        }
        return;
    }
    if count > 16 {
        // A dense self-overlapping outline (handwriting strokes, mesh edges)
        // can put hundreds of crossings on one scanline; insertion sort is
        // quadratic there, while the small fixed-cost path stays for glyphs.
        crossings.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    } else {
        for index in 1..count {
            let crossing = crossings[index];
            let mut slot = index;
            while slot > 0 && crossings[slot - 1].0.total_cmp(&crossing.0).is_gt() {
                crossings[slot] = crossings[slot - 1];
                slot -= 1;
            }
            crossings[slot] = crossing;
        }
    }
    let mut winding = 0;
    let mut start_x: Option<f64> = None;
    for &(x, direction) in crossings.iter() {
        let was_inside = if even_odd {
            winding & 1 != 0
        } else {
            winding != 0
        };
        if even_odd {
            winding += 1;
        } else {
            winding += direction;
        }
        let is_inside = if even_odd {
            winding & 1 != 0
        } else {
            winding != 0
        };
        match (was_inside, is_inside) {
            (false, true) => start_x = Some(x),
            (true, false) => {
                if let Some(start) = start_x.take()
                    && x > start
                {
                    result.push((start, x));
                }
            }
            _ => {}
        }
    }
    if let Some(start) = start_x {
        result.push((start, start));
    }
}
/// The four sub-scanlines of one device row, built in one pass over the edges:
/// each edge is tested once for the row and then pushed into only the subrows
/// whose y it crosses. On a page of prose this replaces four edge scans per
/// row with one while keeping every crossing value bit-for-bit the same.
#[cfg_attr(not(target_arch = "wasm32"), inline(always))]
#[cfg_attr(target_arch = "wasm32", inline)]
fn push_row_crossings(
    edge: Edge,
    sub_rows: &[f64; AA_SUBROWS],
    crossings: &mut [Vec<(f64, i32)>; AA_SUBROWS],
) {
    for (sub, row) in sub_rows.iter().enumerate() {
        let row = *row;
        if row < edge.low || row >= edge.high {
            continue;
        }
        crossings[sub].push((edge.x0 + (row - edge.y0) * edge.dx_dy, edge.winding));
    }
}
#[cfg_attr(not(target_arch = "wasm32"), inline(always))]
#[cfg_attr(target_arch = "wasm32", inline)]
fn spans_row_into(
    edges: &[Edge],
    row_indices: Option<&[u32]>,
    y: f64,
    even_odd: bool,
    crossings: &mut [Vec<(f64, i32)>; AA_SUBROWS],
    results: &mut [Vec<(f64, f64)>; AA_SUBROWS],
) {
    for (crossings, result) in crossings.iter_mut().zip(results.iter_mut()) {
        crossings.clear();
        result.clear();
    }
    let sub_rows = [y + 0.125, y + 0.375, y + 0.625, y + 0.875];
    if let Some(indices) = row_indices {
        for &index in indices {
            push_row_crossings(
                edges[usize::try_from(index).unwrap_or(0)],
                &sub_rows,
                crossings,
            );
        }
    } else {
        for edge in edges {
            push_row_crossings(*edge, &sub_rows, crossings);
        }
    }
    for (crossings, result) in crossings.iter_mut().zip(results.iter_mut()) {
        spans_from_crossings(crossings, even_odd, result);
    }
}
/// Device x range a fractional span touches, as `[first, past)`.
pub(super) fn span_pixels(start: f64, end: f64) -> (i64, i64) {
    #[allow(clippy::cast_possible_truncation)]
    let first = start.floor() as i64;
    #[allow(clippy::cast_possible_truncation)]
    let past = end.ceil() as i64;
    (first, past.max(first))
}

/// Sub-scanlines per device row: 1 would be no anti-aliasing, 4 is enough to
/// take the staircase off a glyph edge at normal sizes, and the horizontal
/// coverage is exact, so the error is vertical only.
const AA_SUBROWS: usize = 4;
/// Scratch buffers reused across fills.
///
/// A page of prose fills a few thousand glyph outlines, and each fill wants an
/// edge list, a row bucket per device row, crossing and span scratch and a
/// coverage row. Allocating those per glyph was tens of thousands of
/// allocations a page; keeping one set beside the walker makes a fill allocate
/// nothing once the buffers have grown.
pub(crate) struct FillScratch {
    edges: Vec<Edge>,
    active: Vec<Vec<u32>>,
    row_crossings: [Vec<(f64, i32)>; AA_SUBROWS],
    sub_spans: [Vec<(f64, f64)>; AA_SUBROWS],
    coverage: Vec<f64>,
    normal_lut: Option<NormalByteLut>,
}
/// Add one span's horizontal coverage to `coverage` (indexed from `low_x`).
///
/// Pixels wholly inside the span contribute exactly `1.0`; only the two end
/// pixels need the fractional arithmetic, and the interior becomes one SIMD
/// addition over the coverage slice.
#[cfg_attr(not(target_arch = "wasm32"), inline(always))]
#[cfg_attr(target_arch = "wasm32", inline)]
fn accumulate_span(start: f64, end: f64, low_x: i64, high_x: i64, coverage: &mut [f64]) {
    let (first, past) = span_pixels(start, end);
    let first = first.max(low_x);
    let past = past.min(high_x);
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

/// Fill polygons with `color`, restricted to `mask`.
///
/// `even_odd` selects the even-odd rule; otherwise the non-zero winding rule
/// applies. The scanline is sampled at pixel centres, so results are crisp and
/// deterministic — no anti-aliasing yet.
pub fn fill_polygons(
    canvas: &mut Canvas,
    mask: &ClipMask,
    polygons: &[Vec<Point>],
    color: Color,
    even_odd: bool,
    alpha: f64,
    mode: BlendMode,
) {
    let mut scratch = FillScratch::default();
    fill_polygons_with(
        canvas,
        mask,
        polygons,
        color,
        even_odd,
        alpha,
        mode,
        &mut scratch,
    );
}

/// [`fill_polygons`] with the caller's scratch buffers.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fill_polygons_with(
    canvas: &mut Canvas,
    mask: &ClipMask,
    polygons: &[Vec<Point>],
    color: Color,
    even_odd: bool,
    alpha: f64,
    mode: BlendMode,
    scratch: &mut FillScratch,
) {
    if polygons.is_empty() {
        return;
    }
    let FillScratch {
        edges,
        active,
        row_crossings,
        sub_spans,
        coverage,
        normal_lut,
    } = scratch;
    edges_of_into(polygons, edges);
    if edges.is_empty() {
        return;
    }
    // Only the rows the outline touches: a glyph is a dozen rows tall, and
    // scanning the whole canvas for each of the two thousand glyphs on a page of
    // prose was most of that page's render time.
    let (low, high) = edges
        .iter()
        .fold((f64::MAX, f64::MIN), |(low, high), edge| {
            (low.min(edge.low), high.max(edge.high))
        });
    if high <= low {
        return;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let first_row = ((low - 0.5).ceil().max(0.0) as u32).min(canvas.height());
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let past_last = ((high - 0.5).ceil().max(0.0) as u32).min(canvas.height());
    let row_count = usize::try_from(past_last - first_row).unwrap_or(0);
    if row_count == 0 {
        return;
    }
    // Active-edge table: bucket each edge into the device rows its y-range
    // covers, so a row scans only the edges that cross it. A glyph is a dozen
    // rows tall and most of its edges live in one or two of them, so this turns
    // the per-row "scan every edge" into "scan the few that are here" — the
    // difference between O(rows × edges) and O(edges + rows × active). A simple
    // shape over many rows (a page-sized rectangle is four edges over hundreds
    // of rows) is cheaper scanned directly than bucketed into a vector per row.
    let use_table = edges.len() > 4;
    if use_table {
        if active.len() < row_count {
            active.resize_with(row_count, Vec::new);
        }
        for slot in &mut active[..row_count] {
            slot.clear();
        }
        for (index, edge) in edges.iter().enumerate() {
            let edge_low = edge.low;
            let edge_high = edge.high;
            // A row's four sub-scanlines are `y + 1/8, 3/8, 5/8, 7/8`, and
            // `spans_into` keeps an edge on a sub-scanline `s` when
            // `edge_low <= s < edge_high`. So the edge reaches row `R` exactly when
            // some sub-scanline of `R` lies in `[edge_low, edge_high)`: the first
            // such row is `ceil(edge_low - 7/8)` and the last is `ceil(edge_high -
            // 1/8) - 1`. That is the tightest bucketing that misses no edge;
            // `spans_into` still filters each sub-scanline exactly. Rows are indexed
            // from `first_row`; an edge outside the scanned band is clamped away.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let from = ((edge_low - 0.875).ceil().max(f64::from(first_row)) as usize)
                .saturating_sub(first_row as usize)
                .clamp(0, row_count);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let to = ((edge_high - 0.125).ceil().max(f64::from(first_row)) as usize)
                .saturating_sub(first_row as usize)
                .clamp(from, row_count);
            let edge_index = u32::try_from(index).unwrap_or(u32::MAX);
            for slot in &mut active[from..to] {
                slot.push(edge_index);
            }
        }
    }
    let [r, g, b] = color.to_bytes();
    let source = [
        f64::from(r) / 255.0,
        f64::from(g) / 255.0,
        f64::from(b) / 255.0,
    ];
    let opaque_normal = mode == BlendMode::Normal && !canvas.is_group();
    let full_mask = mask.covers_all(canvas.width(), canvas.height());
    for offset in 0..row_count {
        let row_indices: Option<&[u32]> = if use_table {
            active.get(offset).map(Vec::as_slice)
        } else {
            None
        };
        #[allow(clippy::cast_precision_loss)]
        let y = first_row + offset as u32;
        // Four sub-scanlines per device row, each contributing an exact
        // horizontal fraction, summed and blended **once** per pixel: blending
        // four times at a quarter alpha is not the same thing — it lands on
        // `1-(1-a/4)^4`, about 68 % instead of 100 %.
        let mut low_x = i64::MAX;
        let mut high_x = i64::MIN;
        spans_row_into(
            edges.as_slice(),
            row_indices,
            f64::from(y),
            even_odd,
            row_crossings,
            sub_spans,
        );
        for spans in sub_spans.iter() {
            for (start, end) in spans.iter() {
                let (first, past) = span_pixels(*start, *end);
                low_x = low_x.min(first);
                high_x = high_x.max(past);
            }
        }
        // A path coordinate can be enormous (`0 0 1e18 10 re f`), and the span
        // endpoints follow it. Nothing outside the canvas is ever painted, so
        // clamp to it before sizing `coverage`: an unclamped `high_x - low_x`
        // would otherwise ask `resize` for exabytes from a few operands. The
        // clamp is what `clip_mask` already does for clipping.
        let canvas_width = i64::from(canvas.width());
        let low_x = low_x.clamp(0, canvas_width);
        let high_x = high_x.clamp(0, canvas_width);
        if low_x >= high_x {
            continue;
        }
        canvas.touch_row(y);
        let width = usize::try_from(high_x - low_x).unwrap_or(0);
        coverage.clear();
        coverage.resize(width, 0.0);
        for spans in sub_spans.iter() {
            for (start, end) in spans {
                accumulate_span(*start, *end, low_x, high_x, coverage);
            }
        }
        let low_x = usize::try_from(low_x).unwrap_or(0);
        // `low_x` is clamped to the canvas and `coverage` has exactly
        // `high_x - low_x` entries, so every pixel here is in bounds.
        if opaque_normal && full_mask {
            canvas.paint_coverage_normal(
                y,
                low_x,
                coverage,
                [r, g, b],
                source,
                alpha,
                AA_SUBROWS as f64,
                normal_lut,
            );
            continue;
        }
        let mask_row = mask.row(y);
        let row_base = y as usize * canvas.width() as usize * 4;
        for (index, covered) in coverage.iter().enumerate() {
            if *covered <= 0.0 {
                continue;
            }
            let pixel_offset = low_x + index;
            let mask_coverage_byte = if full_mask {
                255
            } else {
                mask_row.get(pixel_offset).copied().unwrap_or(0)
            };
            if mask_coverage_byte == 0 {
                continue;
            }
            let fraction = (covered / AA_SUBROWS as f64).min(1.0);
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
        }
    }
}

pub(crate) use crate::raster_clip::clip_covers_canvas;
pub use crate::raster_clip::clip_mask;

#[cfg(test)]
mod tests {
    use super::{clip_mask, edges_of, fill_polygons, spans_of};
    use crate::canvas::{BlendMode, Canvas, ClipMask, Color};
    use crate::geom::Point;
    use crate::raster_clip::clip_covers_canvas;

    fn rect(x: f64, y: f64, width: f64, height: f64) -> Vec<Point> {
        vec![
            Point::new(x, y),
            Point::new(x + width, y),
            Point::new(x + width, y + height),
            Point::new(x, y + height),
        ]
    }

    #[test]
    fn a_full_page_rectangle_clip_covers_the_canvas() {
        let full = vec![
            Point::new(0.000_009_12, 0.0),
            Point::new(612.0, 0.0),
            Point::new(612.0, 792.0),
            Point::new(0.000_009_12, 792.0),
        ];
        assert!(clip_covers_canvas(&[full], 612, 792));
        let partial = rect(10.0, 10.0, 50.0, 50.0);
        assert!(!clip_covers_canvas(&[partial], 612, 792));
        let diamond = vec![
            Point::new(306.0, 0.0),
            Point::new(612.0, 396.0),
            Point::new(306.0, 792.0),
            Point::new(0.0, 396.0),
        ];
        assert!(!clip_covers_canvas(&[diamond], 612, 792));
        let left = rect(0.0, 0.0, 306.0, 792.0);
        let right = rect(306.0, 0.0, 306.0, 792.0);
        assert!(!clip_covers_canvas(&[left, right], 612, 792));
    }

    #[test]
    fn a_tall_polygon_paints_every_row_it_spans() {
        // The active-edge table buckets each edge into the rows its sub-scanlines
        // reach; a row whose bucket is missed paints nothing. A tall shape with
        // diagonal edges exercises every row between its top and bottom, so a
        // dropped edge shows as a blank band.
        let tall = vec![
            Point::new(2.0, 1.0),
            Point::new(8.0, 1.0),
            Point::new(6.0, 9.0),
            Point::new(4.0, 9.0),
        ];
        let mut canvas = Canvas::new(10, 11, Color::WHITE);
        fill_polygons(
            &mut canvas,
            &ClipMask::all(10, 11),
            &[tall],
            Color::BLACK,
            false,
            1.0,
            BlendMode::Normal,
        );
        // Every row the shape spans (1..9) has a fully covered pixel; the row
        // above (0) and below (10) are untouched.
        for y in 1..9 {
            assert!(
                canvas.pixel(5, y).is_some_and(|p| p[0] == 0),
                "row {y} should be painted"
            );
        }
        assert_eq!(canvas.pixel(5, 0), Some([255, 255, 255, 255]));
        assert_eq!(canvas.pixel(5, 10), Some([255, 255, 255, 255]));
    }

    #[test]
    fn a_rectangle_covers_its_centre_pixels() {
        let mut canvas = Canvas::new(10, 10, Color::WHITE);
        let mask = ClipMask::all(10, 10);
        fill_polygons(
            &mut canvas,
            &mask,
            &[rect(2.0, 3.0, 4.0, 2.0)],
            Color::BLACK,
            false,
            1.0,
            BlendMode::Normal,
        );
        assert_eq!(canvas.pixel(3, 4), Some([0, 0, 0, 255]));
        assert_eq!(canvas.pixel(1, 4), Some([255, 255, 255, 255]));
        assert_eq!(canvas.pixel(3, 2), Some([255, 255, 255, 255]));
        assert_eq!(canvas.pixel(6, 4), Some([255, 255, 255, 255]));
    }

    #[test]
    fn the_even_odd_rule_cuts_the_overlap() {
        let polygons = [rect(0.0, 0.0, 6.0, 6.0), rect(2.0, 2.0, 6.0, 6.0)];
        let mut nonzero = Canvas::new(10, 10, Color::WHITE);
        fill_polygons(
            &mut nonzero,
            &ClipMask::all(10, 10),
            &polygons,
            Color::BLACK,
            false,
            1.0,
            BlendMode::Normal,
        );
        assert_eq!(nonzero.pixel(3, 3), Some([0, 0, 0, 255]));

        let mut even_odd = Canvas::new(10, 10, Color::WHITE);
        fill_polygons(
            &mut even_odd,
            &ClipMask::all(10, 10),
            &polygons,
            Color::BLACK,
            true,
            1.0,
            BlendMode::Normal,
        );
        assert_eq!(even_odd.pixel(3, 3), Some([255, 255, 255, 255]));
        assert_eq!(even_odd.pixel(1, 1), Some([0, 0, 0, 255]));
    }

    #[test]
    fn the_mask_restricts_painting() {
        let mut mask = ClipMask::all(10, 10);
        for x in 0..5 {
            mask.set(x, 0, false);
        }
        let mut canvas = Canvas::new(10, 10, Color::WHITE);
        fill_polygons(
            &mut canvas,
            &mask,
            &[rect(0.0, 0.0, 10.0, 1.0)],
            Color::BLACK,
            false,
            1.0,
            BlendMode::Normal,
        );
        assert_eq!(canvas.pixel(0, 0), Some([255, 255, 255, 255]));
        assert_eq!(canvas.pixel(6, 0), Some([0, 0, 0, 255]));
    }

    #[test]
    fn a_clip_mask_covers_exactly_the_clip_path() {
        let mask = clip_mask(10, 10, &[rect(2.0, 2.0, 3.0, 3.0)], false);
        assert!(mask.contains(3, 3));
        assert!(!mask.contains(1, 1));
        assert!(!mask.contains(6, 6));
        assert_eq!(mask.count(), 9);
    }

    #[test]
    fn spans_handle_shared_edges() {
        let edges = edges_of(&[rect(0.0, 0.0, 4.0, 4.0)]);
        let row = spans_of(&edges, 2.5, false);
        assert_eq!(row, vec![(0.0, 4.0)]);
        assert!(spans_of(&edges, 5.5, false).is_empty());
    }

    #[test]
    fn an_edge_through_a_pixel_paints_half_of_it() {
        // A rectangle whose right edge is at x = 3.5 covers half of pixel 3: with
        // four sub-scanlines the blend composes to about 50 % grey.
        let mut canvas = Canvas::new(8, 4, Color::WHITE);
        fill_polygons(
            &mut canvas,
            &ClipMask::all(8, 4),
            &[rect(1.0, 1.0, 2.5, 2.0)],
            Color::BLACK,
            false,
            1.0,
            BlendMode::Normal,
        );
        let partial = canvas.pixel(3, 2).expect("inside");
        assert!(
            (120..=135).contains(&u16::from(partial[0])),
            "half coverage is about 128, got {partial:?}"
        );
        assert_eq!(canvas.pixel(2, 2), Some([0, 0, 0, 255]), "fully inside");
        assert_eq!(canvas.pixel(4, 2), Some([255, 255, 255, 255]), "outside");
    }

    #[test]
    fn an_edge_on_a_pixel_boundary_leaves_no_half_pixels() {
        let mut canvas = Canvas::new(8, 4, Color::WHITE);
        fill_polygons(
            &mut canvas,
            &ClipMask::all(8, 4),
            &[rect(1.0, 1.0, 3.0, 2.0)],
            Color::BLACK,
            false,
            1.0,
            BlendMode::Normal,
        );
        for x in 1..4 {
            assert_eq!(canvas.pixel(x, 2), Some([0, 0, 0, 255]), "pixel {x}");
        }
        assert_eq!(canvas.pixel(0, 2), Some([255, 255, 255, 255]));
        assert_eq!(canvas.pixel(4, 2), Some([255, 255, 255, 255]));
    }

    /// A path coordinate can be enormous (`0 0 1e18 10 re f`), and the span
    /// endpoints follow it. `fill_polygons` clamps to the canvas before sizing
    /// its coverage buffer, so a huge coordinate paints the visible part rather
    /// than asking `resize` for exabytes (or hanging).
    #[test]
    fn a_huge_path_coordinate_is_clamped_not_allocated() {
        // A rectangle whose right edge is at 1e18: the visible columns (0..10)
        // still paint, and the buffer is sized to the canvas, not the coordinate.
        let huge = vec![
            Point::new(0.0, 2.0),
            Point::new(1e18, 2.0),
            Point::new(1e18, 4.0),
            Point::new(0.0, 4.0),
        ];
        let mut canvas = Canvas::new(10, 10, Color::WHITE);
        fill_polygons(
            &mut canvas,
            &ClipMask::all(10, 10),
            &[huge],
            Color::BLACK,
            false,
            1.0,
            BlendMode::Normal,
        );
        // The visible columns inside the rectangle are painted.
        for x in 0..10 {
            assert_eq!(canvas.pixel(x, 3), Some([0, 0, 0, 255]), "pixel {x}");
        }
    }
}

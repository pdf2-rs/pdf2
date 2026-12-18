//! Clip masks derived from polygons, bounded to the polygon's rows.

use crate::canvas::ClipMask;
use crate::geom::Point;

use super::raster::{edges_of, spans_into};

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn centre_span(start: f64, end: f64, width: u32) -> (usize, usize) {
    let limit = i64::from(width);
    let first = ((start - 0.5).ceil().max(0.0) as i64).min(limit);
    let past = ((end - 0.5).ceil().max(0.0) as i64).clamp(first, limit);
    (first as usize, past as usize)
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn rows(edges: &[super::raster::Edge], height: u32) -> (u32, u32) {
    let (low, high) = edges
        .iter()
        .fold((f64::MAX, f64::MIN), |(low, high), edge| {
            (low.min(edge.low), high.max(edge.high))
        });
    let first = ((low - 0.5).ceil().max(0.0) as u32).min(height);
    let past = ((high - 0.5).ceil().max(0.0) as u32).min(height);
    (first, past)
}

/// Rasterise polygons into a clip mask: inside where the fill rule says
/// painted, outside everywhere else.
pub fn clip_mask(width: u32, height: u32, polygons: &[Vec<Point>], even_odd: bool) -> ClipMask {
    let mut mask = ClipMask::none(width, height);
    let edges = edges_of(polygons);
    if edges.is_empty() {
        return mask;
    }
    let (first_row, past_last) = rows(&edges, height);
    let coverage = mask.coverage_mut();
    let row_width = width as usize;
    let mut crossings = Vec::new();
    let mut spans = Vec::new();
    for y in first_row..past_last {
        spans_into(
            &edges,
            f64::from(y) + 0.5,
            even_odd,
            &mut crossings,
            &mut spans,
        );
        let base = (y as usize) * row_width;
        for &(start, end) in &spans {
            let (first, past) = centre_span(start, end, width);
            if past > first {
                coverage[base + first..base + past].fill(255);
            }
        }
    }
    mask
}

/// Intersect `mask` in place with the polygon clip.
///
/// Rows outside the polygon range are zeroed with a slice fill; inside rows
/// keep the parent coverage where a pixel centre falls in a span and zero the
/// rest, matching `mask.intersect(&clip_mask(...))` without allocating a second
/// full-page mask.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
pub(crate) fn clip_mask_in_place(
    mask: &mut ClipMask,
    width: u32,
    height: u32,
    polygons: &[Vec<Point>],
    even_odd: bool,
) {
    let edges = edges_of(polygons);
    let coverage = mask.coverage_mut();
    if edges.is_empty() {
        coverage.fill(0);
        return;
    }
    let (first_row, past_last) = rows(&edges, height);
    let row_width = width as usize;
    if first_row > 0 {
        coverage[..(first_row as usize) * row_width].fill(0);
    }
    if past_last < height {
        coverage[(past_last as usize) * row_width..].fill(0);
    }
    let mut crossings = Vec::new();
    let mut spans = Vec::new();
    for y in first_row..past_last {
        spans_into(
            &edges,
            f64::from(y) + 0.5,
            even_odd,
            &mut crossings,
            &mut spans,
        );
        let base = (y as usize) * row_width;
        let mut cursor = 0;
        for &(start, end) in &spans {
            let (first, past) = centre_span(start, end, width);
            if first > cursor {
                coverage[base + cursor..base + first].fill(0);
            }
            cursor = cursor.max(past);
        }
        if cursor < row_width {
            coverage[base + cursor..base + row_width].fill(0);
        }
    }
}

/// Replace `out` with `parent` intersected with the polygon clip, returning
/// how many pixels remain non-zero.
///
/// Only the polygon's rows are visited and the parent's coverage is copied
/// unchanged where the polygon includes a pixel centre, matching the integer
/// `parent * 255 / 255` multiply without the full-page pass.
pub(crate) fn clip_mask_into(
    parent: &ClipMask,
    width: u32,
    height: u32,
    polygons: &[Vec<Point>],
    even_odd: bool,
    out: &mut ClipMask,
) -> usize {
    let coverage = out.coverage_mut();
    coverage.fill(0);
    let edges = edges_of(polygons);
    if edges.is_empty() {
        return 0;
    }
    let (first_row, past_last) = rows(&edges, height);
    let row_width = width as usize;
    let mut crossings = Vec::new();
    let mut spans = Vec::new();
    let mut painted = 0;
    for y in first_row..past_last {
        spans_into(
            &edges,
            f64::from(y) + 0.5,
            even_odd,
            &mut crossings,
            &mut spans,
        );
        let parent_row = parent.row(y);
        let base = (y as usize) * row_width;
        for &(start, end) in &spans {
            let (first, past) = centre_span(start, end, width);
            if let Some(source) = parent_row.get(first..past) {
                coverage[base + first..base + past].copy_from_slice(source);
                painted += source.iter().filter(|value| **value > 0).count();
            }
        }
    }
    painted
}

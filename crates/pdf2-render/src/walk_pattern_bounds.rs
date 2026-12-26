//! Device bounds and lattice estimates for pattern-text run splitting.

use super::PatternFill;
use crate::geom::{Matrix, Point};

#[derive(Clone, Copy)]
pub(super) struct Bounds {
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
}

impl Bounds {
    pub(super) fn include(&mut self, point: Point) {
        self.min_x = self.min_x.min(point.x);
        self.min_y = self.min_y.min(point.y);
        self.max_x = self.max_x.max(point.x);
        self.max_y = self.max_y.max(point.y);
    }

    pub(super) fn polygon(self) -> Vec<Vec<Point>> {
        vec![vec![
            Point::new(self.min_x, self.min_y),
            Point::new(self.max_x, self.min_y),
            Point::new(self.max_x, self.max_y),
            Point::new(self.min_x, self.max_y),
        ]]
    }

    pub(super) fn intersects(self, other: Self) -> bool {
        self.min_x <= other.max_x
            && self.max_x >= other.min_x
            && self.min_y <= other.max_y
            && self.max_y >= other.min_y
    }

    pub(super) fn union(self, other: Self) -> Self {
        Self {
            min_x: self.min_x.min(other.min_x),
            min_y: self.min_y.min(other.min_y),
            max_x: self.max_x.max(other.max_x),
            max_y: self.max_y.max(other.max_y),
        }
    }

    /// A one-pixel guard around the whole-pixel footprint. Disjoint expanded
    /// boxes cannot share an anti-aliased device pixel, even when the original
    /// geometries are disjoint but fractional edges land in the same pixel.
    pub(super) fn expanded(self) -> Self {
        Self {
            min_x: (self.min_x - 1.0).floor(),
            min_y: (self.min_y - 1.0).floor(),
            max_x: (self.max_x + 1.0).ceil(),
            max_y: (self.max_y + 1.0).ceil(),
        }
    }
}

pub(super) fn include_bounds(bounds: &mut Option<Bounds>, polygons: &[Vec<Point>]) {
    for point in polygons.iter().flatten() {
        let bounds = bounds.get_or_insert(Bounds {
            min_x: point.x,
            min_y: point.y,
            max_x: point.x,
            max_y: point.y,
        });
        bounds.include(*point);
    }
}

/// Cell count for a prospective text-run union, using the same pattern-space
/// mapping and floor/ceil lattice arithmetic as `Walker::paint_tile`.
/// Shadings need no cells; an invalid transform or step is left to `paint_tile`
/// to report rather than causing a split here.
#[allow(clippy::cast_possible_truncation)]
pub(super) fn tile_cells(pattern: &PatternFill, ctm: Matrix, bounds: Bounds) -> Option<usize> {
    let PatternFill::Tile(tile, _) = pattern else {
        return Some(0);
    };
    if ![bounds.min_x, bounds.min_y, bounds.max_x, bounds.max_y]
        .into_iter()
        .all(f64::is_finite)
    {
        return None;
    }
    let to_pattern = tile.matrix.multiply(ctm).invert()?;
    let step_x = tile.x_step.abs();
    let step_y = tile.y_step.abs();
    if step_x <= 0.0 || step_y <= 0.0 || !step_x.is_finite() || !step_y.is_finite() {
        return None;
    }
    let (mut min_x, mut min_y) = (f64::INFINITY, f64::INFINITY);
    let (mut max_x, mut max_y) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for corner in [
        Point::new(bounds.min_x, bounds.min_y),
        Point::new(bounds.max_x, bounds.min_y),
        Point::new(bounds.max_x, bounds.max_y),
        Point::new(bounds.min_x, bounds.max_y),
    ] {
        let point = to_pattern.apply(corner);
        min_x = min_x.min(point.x);
        min_y = min_y.min(point.y);
        max_x = max_x.max(point.x);
        max_y = max_y.max(point.y);
    }
    if !min_x.is_finite() || !min_y.is_finite() || !max_x.is_finite() || !max_y.is_finite() {
        return None;
    }
    let first_i = (min_x / step_x).floor() as i64;
    let last_i = (max_x / step_x).ceil() as i64;
    let first_j = (min_y / step_y).floor() as i64;
    let last_j = (max_y / step_y).ceil() as i64;
    let columns = last_i.saturating_sub(first_i).saturating_add(1);
    let rows = last_j.saturating_sub(first_j).saturating_add(1);
    Some(usize::try_from(columns.saturating_mul(rows)).unwrap_or(usize::MAX))
}

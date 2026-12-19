//! Fast device-space bounds test for a glyph outline.

use crate::geom::{Matrix, Point};

/// Local bounding box of a glyph's contour points.
pub(crate) fn local(contours: &[Vec<Point>]) -> [f64; 4] {
    let mut bounds = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for contour in contours {
        for point in contour {
            if !point.x.is_finite() || !point.y.is_finite() {
                return [
                    f64::NEG_INFINITY,
                    f64::NEG_INFINITY,
                    f64::INFINITY,
                    f64::INFINITY,
                ];
            }
            bounds[0] = bounds[0].min(point.x);
            bounds[1] = bounds[1].min(point.y);
            bounds[2] = bounds[2].max(point.x);
            bounds[3] = bounds[3].max(point.y);
        }
    }
    bounds
}

/// Whether the transformed local box intersects the canvas.
pub(crate) fn visible(
    bounds: [f64; 4],
    transform: Matrix,
    width: f64,
    height: f64,
    mode: i64,
) -> bool {
    if matches!(mode, 1 | 2 | 5 | 6) {
        return true;
    }
    let [left, bottom, right, top] = bounds;
    if left > right || bottom > top {
        return true;
    }
    let corners = [
        transform.apply(Point::new(left, bottom)),
        transform.apply(Point::new(left, top)),
        transform.apply(Point::new(right, bottom)),
        transform.apply(Point::new(right, top)),
    ];
    let min_x = corners
        .iter()
        .map(|point| point.x)
        .fold(f64::INFINITY, f64::min);
    let max_x = corners
        .iter()
        .map(|point| point.x)
        .fold(f64::NEG_INFINITY, f64::max);
    let min_y = corners
        .iter()
        .map(|point| point.y)
        .fold(f64::INFINITY, f64::min);
    let max_y = corners
        .iter()
        .map(|point| point.y)
        .fold(f64::NEG_INFINITY, f64::max);
    if !min_x.is_finite() || !max_x.is_finite() || !min_y.is_finite() || !max_y.is_finite() {
        return true;
    }
    !(max_x < 0.0 || max_y < 0.0 || min_x > width || min_y > height)
}

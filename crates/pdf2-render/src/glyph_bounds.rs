//! Fast device-space bounds test for a glyph outline.

use crate::geom::{Matrix, Point};

/// Whether any transformed glyph point lies inside (or spans) the canvas.
pub(crate) fn visible(
    contours: &[Vec<Point>],
    transform: Matrix,
    width: f64,
    height: f64,
    mode: i64,
) -> bool {
    if matches!(mode, 1 | 2 | 5 | 6) {
        return true;
    }
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for contour in contours {
        for point in contour {
            let device = transform.apply(*point);
            if !device.x.is_finite() || !device.y.is_finite() {
                return true;
            }
            min_x = min_x.min(device.x);
            min_y = min_y.min(device.y);
            max_x = max_x.max(device.x);
            max_y = max_y.max(device.y);
        }
    }
    !(max_x < 0.0 || max_y < 0.0 || min_x > width || min_y > height)
}

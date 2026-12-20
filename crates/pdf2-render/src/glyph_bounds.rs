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
    let Matrix { a, b, c, d, e, f } = transform;
    // A non-finite bound or transform is kept as visible: skipping it could
    // drop a glyph whose outline the rasteriser still clamps into view.
    if !(left.is_finite()
        && bottom.is_finite()
        && right.is_finite()
        && top.is_finite()
        && a.is_finite()
        && b.is_finite()
        && c.is_finite()
        && d.is_finite()
        && e.is_finite()
        && f.is_finite())
    {
        return true;
    }
    if left > right || bottom > top {
        return true;
    }
    // The extreme x of `a*x + c*y + e` over the box is one of the four
    // transformed corners, selected by the signs of `a` and `c`; computing
    // only that corner is the same value as transforming all four and folding,
    // and halves the arithmetic.
    let (min_x, max_x) = {
        let (x0, x1) = if a >= 0.0 {
            (left, right)
        } else {
            (right, left)
        };
        let (y0, y1) = if c >= 0.0 {
            (bottom, top)
        } else {
            (top, bottom)
        };
        (a * x0 + c * y0 + e, a * x1 + c * y1 + e)
    };
    let (min_y, max_y) = {
        let (x0, x1) = if b >= 0.0 {
            (left, right)
        } else {
            (right, left)
        };
        let (y0, y1) = if d >= 0.0 {
            (bottom, top)
        } else {
            (top, bottom)
        };
        (b * x0 + d * y0 + f, b * x1 + d * y1 + f)
    };
    !(max_x < 0.0 || max_y < 0.0 || min_x > width || min_y > height)
}

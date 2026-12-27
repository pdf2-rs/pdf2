//! Flatness-aware cubic Bézier subdivision (`8.4.4`, Table 58 `/FL`).
//!
//! A flatness of 0 keeps the historical fixed 24 steps, so every committed
//! golden is unchanged. A positive tolerance is in device pixels; the uniform
//! subdivision count comes from the cubic's second differences, whose maximum
//! bounds the flattening error of `n` segments by `3·M/(4·n²)`.

use crate::geom::{Matrix, Point};

/// The fixed subdivision count used when the flatness tolerance is 0.
pub(crate) const DEFAULT_STEPS: usize = 24;
/// The most segments one cubic can produce under a tiny tolerance.
const MAX_STEPS: usize = 256;
/// The most device-space points one renderer path may flatten into.
///
/// A tiny `/FL` (`i`) can expand the 65,536 allowed source segments into
/// millions of points; this caps the flattened path before allocation.
pub(crate) const MAX_FLAT_POINTS: usize = 1 << 18;

/// How many line segments approximate this cubic to within `flatness` device
/// pixels.
pub(crate) fn steps(
    p0: Point,
    c1: Point,
    c2: Point,
    p3: Point,
    ctm: Matrix,
    flatness: f64,
) -> usize {
    if flatness <= 0.0 || !flatness.is_finite() {
        return DEFAULT_STEPS;
    }
    let (d0, d1, d2, d3) = (ctm.apply(p0), ctm.apply(c1), ctm.apply(c2), ctm.apply(p3));
    let norm = |dx: f64, dy: f64| (dx * dx + dy * dy).sqrt();
    let first = norm(d0.x - 2.0 * d1.x + d2.x, d0.y - 2.0 * d1.y + d2.y);
    let second = norm(d1.x - 2.0 * d2.x + d3.x, d1.y - 2.0 * d2.y + d3.y);
    let max_second_difference = first.max(second);
    let needed = (3.0 * max_second_difference / (4.0 * flatness))
        .sqrt()
        .ceil();
    if !needed.is_finite() || needed < 1.0 {
        return 1;
    }
    if needed > MAX_STEPS as f64 {
        return MAX_STEPS;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    {
        needed as usize
    }
}

/// A point on the cubic at parameter `t`.
pub(crate) fn cubic_at(p0: Point, c1: Point, c2: Point, p3: Point, t: f64) -> Point {
    let u = 1.0 - t;
    let a = u * u * u;
    let b = 3.0 * u * u * t;
    let c = 3.0 * u * t * t;
    let d = t * t * t;
    Point::new(
        a * p0.x + b * c1.x + c * c2.x + d * p3.x,
        a * p0.y + b * c1.y + c * c2.y + d * p3.y,
    )
}

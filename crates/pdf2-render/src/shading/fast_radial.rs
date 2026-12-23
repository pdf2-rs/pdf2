//! Direct byte painting for radial shadings with an exponential function.
//!
//! The generic per-pixel path re-reads the radial geometry, re-solves the same
//! quadratic coefficients from scratch and evaluates the function through a
//! `Vec` for every pixel. The cone's coefficients depend only on its `/Coords`,
//! and the exponential function has at most four outputs, so both are prepared
//! once and the row-constant terms are hoisted; the arithmetic and its order
//! match [`Shading::values_at`] and [`Function::eval_into_scratch`] exactly, so
//! the painted bytes are identical.

use super::DirectSpace;
use crate::canvas::{BlendMode, Canvas, ClipMask};
use crate::function::exponential::ExponentialFast;
use crate::geom::{Matrix, Point};

/// The radial cone's per-shading coefficients.
struct Cone {
    x0: f64,
    y0: f64,
    dx: f64,
    dy: f64,
    two_a: f64,
    four_a: f64,
    linear: bool,
    r0_dr: f64,
    r0_sq: f64,
    domain_start: f64,
    domain_span: f64,
    extend: [bool; 2],
}

impl Cone {
    fn new(coords: [f64; 6], domain: [f64; 2], extend: [bool; 2]) -> Option<Self> {
        let [x0, y0, r0, x1, y1, r1] = coords;
        if r0 <= 0.0 && r1 <= 0.0 {
            return None;
        }
        let (dx, dy, dr) = (x1 - x0, y1 - y0, r1 - r0);
        let a = dx * dx + dy * dy - dr * dr;
        Some(Self {
            x0,
            y0,
            dx,
            dy,
            two_a: 2.0 * a,
            four_a: 4.0 * a,
            linear: a.abs() < 1e-12,
            r0_dr: r0 * dr,
            r0_sq: r0 * r0,
            domain_start: domain[0],
            domain_span: domain[1] - domain[0],
            extend,
        })
    }
}

/// Paint a radial shading whose function is exponential and whose colour
/// space converts directly to RGB bytes.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint(
    coords: [f64; 6],
    domain: [f64; 2],
    extend: [bool; 2],
    function: &ExponentialFast,
    space: DirectSpace,
    canvas: &mut Canvas,
    mask: &ClipMask,
    alpha: f64,
    mode: BlendMode,
    inverse: Matrix,
    bounds: (u32, u32, u32, u32),
) {
    let Some(cone) = Cone::new(coords, domain, extend) else {
        return;
    };
    if function.is_linear() {
        paint_rows(
            &cone,
            space,
            canvas,
            mask,
            alpha,
            mode,
            inverse,
            bounds,
            |function, t, values| function.eval_known(t, values),
            function,
        );
    } else {
        paint_rows(
            &cone,
            space,
            canvas,
            mask,
            alpha,
            mode,
            inverse,
            bounds,
            |function, t, values| function.eval(t, values),
            function,
        );
    }
}

/// Paint the cone's rows with `eval` evaluating the exponential function.
#[allow(clippy::too_many_arguments)]
fn paint_rows<E: Fn(&ExponentialFast, f64, &mut [f64; 4])>(
    cone: &Cone,
    space: DirectSpace,
    canvas: &mut Canvas,
    mask: &ClipMask,
    alpha: f64,
    mode: BlendMode,
    inverse: Matrix,
    bounds: (u32, u32, u32, u32),
    eval: E,
    function: &ExponentialFast,
) {
    let Cone {
        x0,
        y0,
        dx,
        dy,
        two_a,
        four_a,
        linear,
        r0_dr,
        r0_sq,
        domain_start,
        domain_span,
        extend,
    } = *cone;
    let (min_x, max_x, min_y, max_y) = bounds;
    let opaque = mode == BlendMode::Normal && alpha >= 1.0;
    let axis_aligned = inverse.b == 0.0 && inverse.c == 0.0;
    let mut values = [0.0; 4];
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
        let row_py = row_y - y0;
        let row_py_dy = row_py * dy;
        let row_py_sq = row_py * row_py;
        canvas.touch_row(y);
        for (offset, &coverage_byte) in row.iter().enumerate().take(last + 1).skip(first) {
            if coverage_byte == 0 {
                continue;
            }
            let pixel_x = u32::try_from(start + offset).unwrap_or(0);
            let point_x = f64::from(pixel_x) + 0.5;
            let (px, py_dy, py_sq) = if axis_aligned {
                let local_x = inverse.a * point_x + inverse.e;
                (local_x - x0, row_py_dy, row_py_sq)
            } else {
                let local = inverse.apply(Point::new(point_x, point_y));
                let px = local.x - x0;
                let py = local.y - y0;
                (px, py * dy, py * py)
            };
            let b = -2.0 * ((px * dx + py_dy) + r0_dr);
            let c = (px * px + py_sq) - r0_sq;
            let (low, high) = if linear {
                if b.abs() < 1e-12 {
                    continue;
                }
                let t = -c / b;
                (t, t)
            } else {
                let discriminant = b * b - four_a * c;
                if discriminant < 0.0 {
                    continue;
                }
                let root = discriminant.sqrt();
                let first = (-b + root) / two_a;
                let second = (-b - root) / two_a;
                (first.min(second), first.max(second))
            };
            let s = if (0.0..=1.0).contains(&low) {
                low
            } else if (0.0..=1.0).contains(&high) {
                high
            } else if extend[0] && high < 0.0 {
                0.0
            } else if extend[1] && low > 1.0 {
                1.0
            } else {
                continue;
            };
            let t = domain_start + s * domain_span;
            eval(function, t, &mut values);
            let bytes = space.bytes(&values);
            if opaque && coverage_byte == 255 {
                canvas.write_rgb_untouched(pixel_x, y, bytes);
            } else {
                let coverage = f64::from(coverage_byte) / 255.0;
                canvas.blend_rgb_untouched(pixel_x, y, bytes, alpha * coverage, mode);
            }
        }
    }
}

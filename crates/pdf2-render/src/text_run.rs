//! Conservative off-canvas culling for the suffix of a long simple-font run.
//!
//! A long `Tj` past the page edge would otherwise compose and visibility-test
//! every glyph while only its pen advance matters. Once one glyph is culled,
//! this module proves from the run's fixed transform, the remaining codes'
//! advances and their union outline bounds whether every remaining glyph is
//! outside the canvas and moving further away. Only then does the caller skip
//! the per-glyph placement; the pen state is still advanced exactly.

use crate::font::Glyph;
use crate::geom::Matrix;
use std::rc::Rc;

/// The invariant parts of `scale * text_matrix * ctm` for one text run, plus
/// the current text-matrix translation.
pub(crate) struct RunTransform {
    /// The fixed linear part of the device transform.
    pub(crate) linear: Matrix,
    /// The current transformation matrix.
    pub(crate) ctm: Matrix,
    /// `0.0 * text_matrix.a + rise * text_matrix.c`, plus the current text `e`.
    pub(crate) st_e_base: f64,
    /// `0.0 * text_matrix.b + rise * text_matrix.d`, plus the current text `f`.
    pub(crate) st_f_base: f64,
    /// Current `text_matrix.e`.
    pub(crate) te: f64,
    /// Current `text_matrix.f`.
    pub(crate) tf: f64,
    /// `text_matrix.a`, the multiplier on advances into `e`.
    pub(crate) ta: f64,
    /// `text_matrix.b`, the multiplier on advances into `f`.
    pub(crate) tb: f64,
}

/// Per-code device-space pen steps for a culled tail (`advance * ta/tb`).
pub(crate) struct TailSteps {
    /// Text-matrix `e` step for each byte code.
    pub(crate) e: [f64; 256],
    /// Text-matrix `f` step for each byte code.
    pub(crate) f: [f64; 256],
}

/// The monotonic direction of a scalar over the remaining glyphs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Dir {
    Up,
    Down,
    Flat,
    Unknown,
}

fn interval_dir(lo: f64, hi: f64, coeff: f64) -> Dir {
    if !(lo.is_finite() && hi.is_finite() && coeff.is_finite()) {
        return Dir::Unknown;
    }
    if coeff == 0.0 || (lo == 0.0 && hi == 0.0) {
        return Dir::Flat;
    }
    let p1 = lo * coeff;
    let p2 = hi * coeff;
    if !(p1.is_finite() && p2.is_finite()) {
        return Dir::Unknown;
    }
    if p1 >= 0.0 && p2 >= 0.0 {
        if p1 == 0.0 && p2 == 0.0 {
            Dir::Flat
        } else {
            Dir::Up
        }
    } else if p1 <= 0.0 && p2 <= 0.0 {
        if p1 == 0.0 && p2 == 0.0 {
            Dir::Flat
        } else {
            Dir::Down
        }
    } else {
        Dir::Unknown
    }
}

fn scaled_dir(dir: Dir, coeff: f64) -> Dir {
    if !coeff.is_finite() {
        return Dir::Unknown;
    }
    if coeff == 0.0 {
        return Dir::Flat;
    }
    match dir {
        Dir::Up if coeff > 0.0 => Dir::Up,
        Dir::Up => Dir::Down,
        Dir::Down if coeff > 0.0 => Dir::Down,
        Dir::Down => Dir::Up,
        Dir::Flat => Dir::Flat,
        Dir::Unknown => Dir::Unknown,
    }
}

fn add_dir(left: Dir, right: Dir) -> Dir {
    match (left, right) {
        (Dir::Unknown, _) | (_, Dir::Unknown) => Dir::Unknown,
        (Dir::Flat, other) | (other, Dir::Flat) => other,
        (a, b) if a == b => a,
        _ => Dir::Unknown,
    }
}

/// Plan the tail when every glyph it can paint is provably off-canvas and the
/// pen only moves further away. `metrics(code)` returns the code's advance in
/// unscaled text space and its glyph, if any.
pub(crate) fn plan_tail(
    bytes: &[u8],
    width: f64,
    height: f64,
    t: &RunTransform,
    mut metrics: impl FnMut(u8) -> (f64, Option<Rc<Glyph>>),
) -> Option<TailSteps> {
    if bytes.is_empty() {
        return None;
    }
    for value in [
        t.linear.a,
        t.linear.b,
        t.linear.c,
        t.linear.d,
        t.ctm.a,
        t.ctm.b,
        t.ctm.c,
        t.ctm.d,
        t.ctm.e,
        t.ctm.f,
        t.st_e_base,
        t.st_f_base,
        t.te,
        t.tf,
        t.ta,
        t.tb,
        width,
        height,
    ] {
        if !value.is_finite() {
            return None;
        }
    }
    let mut seen = [false; 256];
    for &code in bytes {
        seen[usize::from(code)] = true;
    }
    let mut steps = TailSteps {
        e: [0.0; 256],
        f: [0.0; 256],
    };
    let mut min_advance = f64::INFINITY;
    let mut max_advance = f64::NEG_INFINITY;
    let mut min_left = f64::INFINITY;
    let mut min_bottom = f64::INFINITY;
    let mut max_right = f64::NEG_INFINITY;
    let mut max_top = f64::NEG_INFINITY;
    let mut has_shape = false;
    for code in 0..=u8::MAX {
        if !seen[usize::from(code)] {
            continue;
        }
        let (advance, glyph) = metrics(code);
        if !advance.is_finite() {
            return None;
        }
        min_advance = min_advance.min(advance);
        max_advance = max_advance.max(advance);
        let de = advance * t.ta;
        let df = advance * t.tb;
        if !(de.is_finite() && df.is_finite()) {
            return None;
        }
        steps.e[usize::from(code)] = de;
        steps.f[usize::from(code)] = df;
        if let Some(glyph) = glyph
            && !glyph.contours.is_empty()
        {
            let [left, bottom, right, top] = crate::glyph_bounds::local(&glyph.contours);
            if !(left.is_finite() && bottom.is_finite() && right.is_finite() && top.is_finite()) {
                return None;
            }
            min_left = min_left.min(left);
            min_bottom = min_bottom.min(bottom);
            max_right = max_right.max(right);
            max_top = max_top.max(top);
            has_shape = true;
        }
    }
    // Only blank space and missing glyphs remain: no placement paints, so the
    // pen-only tail is always safe.
    if !has_shape {
        return Some(steps);
    }
    let st_e = t.st_e_base + t.te;
    let st_f = t.st_f_base + t.tf;
    let x_e = (st_e * t.ctm.a + st_f * t.ctm.c) + t.ctm.e;
    let x_f = (st_e * t.ctm.b + st_f * t.ctm.d) + t.ctm.f;
    if !(x_e.is_finite() && x_f.is_finite()) {
        return None;
    }
    let dir_te = interval_dir(min_advance, max_advance, t.ta);
    let dir_tf = interval_dir(min_advance, max_advance, t.tb);
    let dir_e = add_dir(scaled_dir(dir_te, t.ctm.a), scaled_dir(dir_tf, t.ctm.c));
    let dir_f = add_dir(scaled_dir(dir_te, t.ctm.b), scaled_dir(dir_tf, t.ctm.d));
    let linear = t.linear;
    let (x0, x1) = if linear.a >= 0.0 {
        (min_left, max_right)
    } else {
        (max_right, min_left)
    };
    let (cy0, cy1) = if linear.c >= 0.0 {
        (min_bottom, max_top)
    } else {
        (max_top, min_bottom)
    };
    let min_x = linear.a * x0 + linear.c * cy0 + x_e;
    let max_x = linear.a * x1 + linear.c * cy1 + x_e;
    let (bx0, bx1) = if linear.b >= 0.0 {
        (min_left, max_right)
    } else {
        (max_right, min_left)
    };
    let (dy0, dy1) = if linear.d >= 0.0 {
        (min_bottom, max_top)
    } else {
        (max_top, min_bottom)
    };
    let min_y = linear.b * bx0 + linear.d * dy0 + x_f;
    let max_y = linear.b * bx1 + linear.d * dy1 + x_f;
    if !(min_x.is_finite() && max_x.is_finite() && min_y.is_finite() && max_y.is_finite()) {
        return None;
    }
    let cull = (dir_e == Dir::Flat && (max_x < 0.0 || min_x > width))
        || (dir_e == Dir::Down && max_x < 0.0)
        || (dir_e == Dir::Up && min_x > width)
        || (dir_f == Dir::Flat && (max_y < 0.0 || min_y > height))
        || (dir_f == Dir::Down && max_y < 0.0)
        || (dir_f == Dir::Up && min_y > height);
    if !cull {
        return None;
    }
    // Keep the pen comfortably inside finite range for the whole tail: a
    // non-finite transform makes the visibility test keep the glyph, so
    // skipping one would not match the unculled path.
    const LIMIT: f64 = 1e100;
    let count = bytes.len() as f64;
    if !count.is_finite() {
        return None;
    }
    let max_abs_advance = min_advance.abs().max(max_advance.abs());
    let bound_te = (t.te.abs() + count * (max_abs_advance * t.ta.abs())) * 2.0 + 1.0;
    let bound_tf = (t.tf.abs() + count * (max_abs_advance * t.tb.abs())) * 2.0 + 1.0;
    if !(bound_te.is_finite() && bound_tf.is_finite()) {
        return None;
    }
    let bound_st_e = (t.st_e_base.abs() + bound_te) * 2.0 + 1.0;
    let bound_st_f = (t.st_f_base.abs() + bound_tf) * 2.0 + 1.0;
    if !(bound_st_e.is_finite() && bound_st_f.is_finite()) {
        return None;
    }
    let bound_x_e =
        (bound_st_e * t.ctm.a.abs() + bound_st_f * t.ctm.c.abs() + t.ctm.e.abs()) * 2.0 + 1.0;
    let bound_x_f =
        (bound_st_e * t.ctm.b.abs() + bound_st_f * t.ctm.d.abs() + t.ctm.f.abs()) * 2.0 + 1.0;
    let max_local_x = min_left.abs().max(max_right.abs());
    let max_local_y = min_bottom.abs().max(max_top.abs());
    let bound_x =
        (linear.a.abs() * max_local_x + linear.c.abs() * max_local_y) * 2.0 + 1.0 + bound_x_e;
    let bound_y =
        (linear.b.abs() * max_local_x + linear.d.abs() * max_local_y) * 2.0 + 1.0 + bound_x_f;
    if !(bound_x.is_finite()
        && bound_y.is_finite()
        && bound_x < LIMIT
        && bound_y < LIMIT
        && bound_x_e < LIMIT
        && bound_x_f < LIMIT
        && bound_st_e < LIMIT
        && bound_st_f < LIMIT)
    {
        return None;
    }
    Some(steps)
}

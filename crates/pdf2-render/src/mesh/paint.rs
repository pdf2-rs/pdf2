//! Barycentric painting for decoded mesh shadings.

use super::Mesh;
use super::Triangle;
use crate::canvas::{BlendMode, Canvas, ClipMask, component_to_byte};
use crate::function::Function;
use crate::geom::{Matrix, Point};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Direct {
    Gray,
    Rgb,
    Cmyk,
    Other,
}

#[inline]
fn clamp01(value: f64) -> f64 {
    value.clamp(0.0, 1.0)
}

#[inline]
fn values_bytes(direct: Direct, values: &[f64]) -> Option<[u8; 3]> {
    let at = |index: usize| values.get(index).copied().unwrap_or(0.0);
    match direct {
        Direct::Gray => {
            let byte = component_to_byte(at(0));
            Some([byte, byte, byte])
        }
        Direct::Rgb => Some([
            component_to_byte(at(0)),
            component_to_byte(at(1)),
            component_to_byte(at(2)),
        ]),
        Direct::Cmyk => {
            let c = clamp01(at(0));
            let m = clamp01(at(1));
            let y = clamp01(at(2));
            let one_minus_k = 1.0 - clamp01(at(3));
            Some([
                component_to_byte((1.0 - c) * one_minus_k),
                component_to_byte((1.0 - m) * one_minus_k),
                component_to_byte((1.0 - y) * one_minus_k),
            ])
        }
        Direct::Other => None,
    }
}

/// One component of a triangle's three vertices, resolved once per triangle.
///
/// A missing component on vertex `a` reads as `0.0`; a short `b`/`c` buffer
/// repeats `a`'s value. Hoisting those `Vec` lookups out of the per-pixel loop
/// keeps the barycentric arithmetic and its order exactly as before.
fn vertex_component(triangle: &Triangle, index: usize) -> [f64; 3] {
    let Some(&value) = triangle.a.components.get(index) else {
        return [0.0; 3];
    };
    [
        value,
        triangle.b.components.get(index).copied().unwrap_or(value),
        triangle.c.components.get(index).copied().unwrap_or(value),
    ]
}

/// The three vertices' components for a direct colour space, prepared once
/// per triangle so the per-pixel path does no `Vec` indexing.
#[derive(Clone, Copy)]
enum DirectSamples {
    Gray([f64; 3]),
    Rgb([[f64; 3]; 3]),
    Cmyk([[f64; 3]; 4]),
    Other,
}

impl DirectSamples {
    fn new(direct: Direct, triangle: &Triangle) -> Self {
        match direct {
            Direct::Gray => Self::Gray(vertex_component(triangle, 0)),
            Direct::Rgb => Self::Rgb([
                vertex_component(triangle, 0),
                vertex_component(triangle, 1),
                vertex_component(triangle, 2),
            ]),
            Direct::Cmyk => Self::Cmyk([
                vertex_component(triangle, 0),
                vertex_component(triangle, 1),
                vertex_component(triangle, 2),
                vertex_component(triangle, 3),
            ]),
            Direct::Other => Self::Other,
        }
    }

    #[inline(always)]
    fn bytes(self, alpha: f64, beta: f64, gamma: f64) -> Option<[u8; 3]> {
        let interpolate = |[a, b, c]: [f64; 3]| alpha * a + beta * b + gamma * c;
        match self {
            Self::Gray(component) => {
                let byte = component_to_byte(interpolate(component));
                Some([byte, byte, byte])
            }
            Self::Rgb([r, g, b]) => Some([
                component_to_byte(interpolate(r)),
                component_to_byte(interpolate(g)),
                component_to_byte(interpolate(b)),
            ]),
            Self::Cmyk([c, m, y, k]) => {
                let c = clamp01(interpolate(c));
                let m = clamp01(interpolate(m));
                let y = clamp01(interpolate(y));
                let one_minus_k = 1.0 - clamp01(interpolate(k));
                Some([
                    component_to_byte((1.0 - c) * one_minus_k),
                    component_to_byte((1.0 - m) * one_minus_k),
                    component_to_byte((1.0 - y) * one_minus_k),
                ])
            }
            Self::Other => None,
        }
    }
}

/// Build the full mixed component vector for a `/Function` or a non-direct
/// colour space.
fn interpolate(triangle: &Triangle, alpha: f64, beta: f64, gamma: f64, mixed: &mut Vec<f64>) {
    mixed.clear();
    for (index, value) in triangle.a.components.iter().enumerate() {
        let other = triangle.b.components.get(index).copied().unwrap_or(*value);
        let third = triangle.c.components.get(index).copied().unwrap_or(*value);
        mixed.push(alpha * value + beta * other + gamma * third);
    }
}

/// The horizontal extent of a triangle at row centre `py`, including vertices
/// within one pixel so boundary and horizontal edges stay covered.
#[inline]
fn row_span(a: Point, b: Point, c: Point, py: f64) -> Option<(f64, f64)> {
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    for v in [a, b, c] {
        if (py - v.y).abs() <= 1.0 {
            min = min.min(v.x);
            max = max.max(v.x);
        }
    }
    for (p, q) in [(a, b), (b, c), (c, a)] {
        let dy = q.y - p.y;
        if dy != 0.0 {
            let t = (py - p.y) / dy;
            if (0.0..=1.0).contains(&t) {
                let x = p.x + t * (q.x - p.x);
                min = min.min(x);
                max = max.max(x);
            }
        }
    }
    if min <= max && min.is_finite() && max.is_finite() {
        Some((min, max))
    } else {
        None
    }
}

/// Paint a decoded mesh over the canvas, inside `mask`, at `alpha` and `mode`.
///
/// `to_device` maps the mesh into device pixels; triangles are walked in order
/// over their own bounding boxes, and the first one containing a covered pixel
/// centre paints it. The arguments mirror the paint state, so clippy's
/// eight-argument limit is allowed here.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_mesh(
    mesh: &Mesh,
    to_device: Matrix,
    space: &crate::shading::Space,
    function: Option<&Function>,
    canvas: &mut Canvas,
    mask: &ClipMask,
    alpha: f64,
    mode: BlendMode,
) {
    if mesh.triangles.is_empty() {
        return;
    }
    // The mesh's device bounding box: only pixels inside it can be covered.
    let (mut min_x, mut min_y) = (f64::MAX, f64::MAX);
    let (mut max_x, mut max_y) = (f64::MIN, f64::MIN);
    let mut device = Vec::with_capacity(mesh.triangles.len());
    for triangle in &mesh.triangles {
        let a = to_device.apply(triangle.a.position);
        let b = to_device.apply(triangle.b.position);
        let c = to_device.apply(triangle.c.position);
        min_x = min_x.min(a.x).min(b.x).min(c.x);
        min_y = min_y.min(a.y).min(b.y).min(c.y);
        max_x = max_x.max(a.x).max(b.x).max(c.x);
        max_y = max_y.max(a.y).max(b.y).max(c.y);
        let denominator = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
        device.push((a, b, c, denominator));
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let first_x = (min_x.max(0.0).floor() as u32).min(canvas.width());
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let last_x = (max_x.ceil() as u32).min(canvas.width());
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let first_y = (min_y.max(0.0).floor() as u32).min(canvas.height());
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let last_y = (max_y.ceil() as u32).min(canvas.height());
    if first_x >= last_x || first_y >= last_y {
        return;
    }
    let mut mixed = Vec::new();
    let mut evaluated = Vec::new();
    let mut eval = crate::function::EvalScratch::default();
    let mut colors = crate::shading::ColorScratch::default();
    let opaque = mode == BlendMode::Normal && alpha >= 1.0;
    let direct = match space {
        crate::shading::Space::Gray => Direct::Gray,
        crate::shading::Space::Rgb => Direct::Rgb,
        crate::shading::Space::Cmyk => Direct::Cmyk,
        _ => Direct::Other,
    };
    let full_mask = mask.covers_all(canvas.width(), canvas.height());
    for y in first_y..last_y {
        canvas.touch_row(y);
    }
    // Each pixel is painted by the first triangle containing it. Walking the
    // triangles in order over their own bounding boxes and marking what they
    // painted keeps that rule while testing orders of magnitude fewer pairs
    // than scanning every triangle for every pixel in the mesh's box.
    let width = usize::try_from(last_x - first_x).unwrap_or(0);
    let mut painted = vec![0_u8; width * usize::try_from(last_y - first_y).unwrap_or(0)];
    for (triangle, &(a, b, c, denominator)) in mesh.triangles.iter().zip(&device) {
        if denominator.abs() < 1e-12 {
            continue;
        }
        let (tx0, tx1) = (a.x.min(b.x).min(c.x), a.x.max(b.x).max(c.x));
        let (ty0, ty1) = (a.y.min(b.y).min(c.y), a.y.max(b.y).max(c.y));
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (x0, x1) = (
            (tx0.max(0.0).floor() as u32).clamp(first_x, last_x),
            (tx1.ceil() as u32).clamp(first_x, last_x),
        );
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (y0, y1) = (
            (ty0.max(0.0).floor() as u32).clamp(first_y, last_y),
            (ty1.ceil() as u32).clamp(first_y, last_y),
        );
        if x0 >= x1 || y0 >= y1 {
            continue;
        }
        let dx_b = b.x - a.x;
        let dy_b = b.y - a.y;
        let dx_c = c.x - a.x;
        let dy_c = c.y - a.y;
        let direct_samples = DirectSamples::new(direct, triangle);
        // A mesh with a direct RGB colour space and no /Function is the common
        // positioned-mesh case: resolve its three vertex triples once so the
        // per-pixel loop interpolates three channels without matching the
        // colour space or testing for a function. Each channel computes the
        // same `alpha * a + beta * b + gamma * c` as `DirectSamples::bytes`.
        let direct_rgb = match (function, direct_samples) {
            (None, DirectSamples::Rgb([r, g, b])) => Some([r, g, b]),
            _ => None,
        };
        let bounded = [a.x, a.y, b.x, b.y, c.x, c.y]
            .iter()
            .all(|value| value.is_finite() && value.abs() <= 1_000_000.0);
        for y in y0..y1 {
            let base = (y - first_y) as usize * width;
            #[allow(clippy::cast_precision_loss)]
            let py = f64::from(y) + 0.5;
            let py_ay = py - a.y;
            let dx_c_py = dx_c * py_ay;
            let dx_b_py = dx_b * py_ay;
            let (row_x0, row_x1) = if bounded {
                match row_span(a, b, c, py) {
                    Some((min, max)) => {
                        // Only pixel centres `x + 0.5` inside the row's span can
                        // pass the barycentric test below; the small margin
                        // covers rounding in the edge intersections.
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        let lo =
                            (min - 0.500_001).ceil().clamp(f64::from(x0), f64::from(x1)) as u32;
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        let hi = (max + 0.500_001)
                            .floor()
                            .clamp(f64::from(x0), f64::from(x1))
                            as u32;
                        if lo >= hi {
                            continue;
                        }
                        (lo, hi)
                    }
                    None => (x0, x1),
                }
            } else {
                (x0, x1)
            };
            if row_x0 >= row_x1 {
                continue;
            }
            if full_mask && opaque {
                let row = canvas.row_bytes_mut(y);
                for x in row_x0..row_x1 {
                    let index = base + (x - first_x) as usize;
                    if painted[index] != 0 {
                        continue;
                    }
                    #[allow(clippy::cast_precision_loss)]
                    let px_ax = (f64::from(x) + 0.5) - a.x;
                    let beta = (px_ax * dy_c - dx_c_py) / denominator;
                    let gamma = (dx_b_py - px_ax * dy_b) / denominator;
                    let alpha_w = 1.0 - beta - gamma;
                    if !(0.0..=1.0).contains(&alpha_w)
                        || !(0.0..=1.0).contains(&beta)
                        || !(0.0..=1.0).contains(&gamma)
                    {
                        continue;
                    }
                    painted[index] = 1;
                    let bytes = if let Some([r, g, b]) = direct_rgb {
                        let channel = |[a, b, c]: [f64; 3]| {
                            component_to_byte(alpha_w * a + beta * b + gamma * c)
                        };
                        [channel(r), channel(g), channel(b)]
                    } else if let Some(function) = function {
                        interpolate(triangle, alpha_w, beta, gamma, &mut mixed);
                        function.eval_into_scratch(&mixed, &mut evaluated, &mut eval);
                        match values_bytes(direct, &evaluated) {
                            Some(bytes) => bytes,
                            None => {
                                crate::shading::color_in_scratch(space, &evaluated, &mut colors)
                                    .to_bytes()
                            }
                        }
                    } else {
                        match direct_samples.bytes(alpha_w, beta, gamma) {
                            Some(bytes) => bytes,
                            None => {
                                interpolate(triangle, alpha_w, beta, gamma, &mut mixed);
                                crate::shading::color_in_scratch(space, &mixed, &mut colors)
                                    .to_bytes()
                            }
                        }
                    };
                    let offset = x as usize * 4;
                    row[offset..offset + 4].copy_from_slice(&[bytes[0], bytes[1], bytes[2], 255]);
                }
                continue;
            }
            let mask_row = if full_mask { &[][..] } else { mask.row(y) };
            for x in row_x0..row_x1 {
                let index = base + (x - first_x) as usize;
                if painted[index] != 0 {
                    continue;
                }
                let coverage_byte = if full_mask {
                    255
                } else {
                    mask_row.get(x as usize).copied().unwrap_or(0)
                };
                if coverage_byte == 0 {
                    continue;
                }
                #[allow(clippy::cast_precision_loss)]
                let px_ax = (f64::from(x) + 0.5) - a.x;
                let beta = (px_ax * dy_c - dx_c_py) / denominator;
                let gamma = (dx_b_py - px_ax * dy_b) / denominator;
                let alpha_w = 1.0 - beta - gamma;
                if !(0.0..=1.0).contains(&alpha_w)
                    || !(0.0..=1.0).contains(&beta)
                    || !(0.0..=1.0).contains(&gamma)
                {
                    continue;
                }
                painted[index] = 1;
                let bytes = if let Some(function) = function {
                    interpolate(triangle, alpha_w, beta, gamma, &mut mixed);
                    function.eval_into_scratch(&mixed, &mut evaluated, &mut eval);
                    match values_bytes(direct, &evaluated) {
                        Some(bytes) => bytes,
                        None => crate::shading::color_in_scratch(space, &evaluated, &mut colors)
                            .to_bytes(),
                    }
                } else {
                    match direct_samples.bytes(alpha_w, beta, gamma) {
                        Some(bytes) => bytes,
                        None => {
                            interpolate(triangle, alpha_w, beta, gamma, &mut mixed);
                            crate::shading::color_in_scratch(space, &mixed, &mut colors).to_bytes()
                        }
                    }
                };
                if opaque && coverage_byte == 255 {
                    canvas.write_rgb_untouched(x, y, bytes);
                } else if full_mask {
                    canvas.blend_rgb_untouched(x, y, bytes, alpha, mode);
                } else {
                    let coverage = f64::from(coverage_byte) / 255.0;
                    canvas.blend_rgb_untouched(x, y, bytes, alpha * coverage, mode);
                }
            }
        }
    }
}

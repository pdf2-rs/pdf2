//! Barycentric painting for decoded mesh shadings.

use super::Mesh;
use super::Triangle;
use crate::canvas::{BlendMode, Canvas, ClipMask, component_to_byte};
use crate::function::Function;
use crate::geom::{Matrix, Point};

#[derive(Clone, Copy)]
enum Direct {
    Gray,
    Rgb,
    Cmyk,
    Other,
}

#[inline]
fn component(values: &[f64], index: usize) -> f64 {
    values.get(index).copied().unwrap_or(0.0).clamp(0.0, 1.0)
}

#[inline]
fn direct_bytes(direct: Direct, values: &[f64]) -> Option<[u8; 3]> {
    match direct {
        Direct::Gray => {
            let byte = component_to_byte(component(values, 0));
            Some([byte, byte, byte])
        }
        Direct::Rgb => Some([
            component_to_byte(component(values, 0)),
            component_to_byte(component(values, 1)),
            component_to_byte(component(values, 2)),
        ]),
        Direct::Cmyk => {
            let c = component(values, 0);
            let m = component(values, 1);
            let y = component(values, 2);
            let one_minus_k = 1.0 - component(values, 3);
            Some([
                component_to_byte((1.0 - c) * one_minus_k),
                component_to_byte((1.0 - m) * one_minus_k),
                component_to_byte((1.0 - y) * one_minus_k),
            ])
        }
        Direct::Other => None,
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
    let mut painted = vec![false; width * usize::try_from(last_y - first_y).unwrap_or(0)];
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
        for y in y0..y1 {
            let base = (y - first_y) as usize * width;
            if full_mask && opaque {
                let row = canvas.row_bytes_mut(y);
                for x in x0..x1 {
                    let index = base + (x - first_x) as usize;
                    if painted[index] {
                        continue;
                    }
                    #[allow(clippy::cast_precision_loss)]
                    let centre = Point::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
                    if !barycentric_into(a, b, c, denominator, centre, triangle, &mut mixed) {
                        continue;
                    }
                    painted[index] = true;
                    let values = if let Some(function) = function {
                        function.eval_into_scratch(&mixed, &mut evaluated, &mut eval);
                        &evaluated
                    } else {
                        &mixed
                    };
                    let bytes = match direct_bytes(direct, values) {
                        Some(bytes) => bytes,
                        None => {
                            crate::shading::color_in_scratch(space, values, &mut colors).to_bytes()
                        }
                    };
                    let offset = x as usize * 4;
                    row[offset..offset + 4].copy_from_slice(&[bytes[0], bytes[1], bytes[2], 255]);
                }
                continue;
            }
            let mask_row = if full_mask { &[][..] } else { mask.row(y) };
            for x in x0..x1 {
                let index = base + (x - first_x) as usize;
                if painted[index] {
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
                let centre = Point::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
                if !barycentric_into(a, b, c, denominator, centre, triangle, &mut mixed) {
                    continue;
                }
                painted[index] = true;
                let values = if let Some(function) = function {
                    function.eval_into_scratch(&mixed, &mut evaluated, &mut eval);
                    &evaluated
                } else {
                    &mixed
                };
                let bytes = match direct_bytes(direct, values) {
                    Some(bytes) => bytes,
                    None => crate::shading::color_in_scratch(space, values, &mut colors).to_bytes(),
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

/// The components at `point` inside the triangle, or `None` when it is outside.
fn barycentric_into(
    a: Point,
    b: Point,
    c: Point,
    denominator: f64,
    point: Point,
    triangle: &Triangle,
    mixed: &mut Vec<f64>,
) -> bool {
    // Signed area form: the page's y-flip makes triangles clockwise, and the page paints both orientations.
    let beta = ((point.x - a.x) * (c.y - a.y) - (c.x - a.x) * (point.y - a.y)) / denominator;
    let gamma = ((b.x - a.x) * (point.y - a.y) - (point.x - a.x) * (b.y - a.y)) / denominator;
    let alpha = 1.0 - beta - gamma;
    if !(0.0..=1.0).contains(&alpha)
        || !(0.0..=1.0).contains(&beta)
        || !(0.0..=1.0).contains(&gamma)
    {
        return false;
    }
    mixed.clear();
    for (index, value) in triangle.a.components.iter().enumerate() {
        let other = triangle.b.components.get(index).copied().unwrap_or(*value);
        let third = triangle.c.components.get(index).copied().unwrap_or(*value);
        mixed.push(alpha * value + beta * other + gamma * third);
    }
    true
}

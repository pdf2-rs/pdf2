//! Mesh shadings (`8.7.4.5.5`–`8.7.4.5.8`, `/ShadingType` 4–7).
//!
//! A mesh shading carries its colours at *vertices* instead of computing them
//! from a parameter: type 4 is a free-form Gouraud-shaded triangle mesh, type 5
//! the same grid implied by `/VerticesPerRow`, types 6 and 7 are Coons and
//! tensor-product patches — bicubic surfaces the rasteriser subdivides into a
//! fixed grid. What all four share is a bit-stream of coordinates and colour
//! components at `/BitsPerCoordinate` and `/BitsPerComponent`, mapped through
//! `/Decode`, and an optional `/Function` read at the interpolated parameters.
//!
//! The paint is a barycentric triangle painter: every triangle is rasterised at
//! its pixel centres, each covered pixel's colour interpolated from the vertex
//! colours (or sampled through the `/Function`). No anti-aliasing — the same
//! crisp-edge contract the scanline fills keep. Degenerate triangles are
//! skipped, and the mesh is bounded by [`MAX_TRIANGLES`] so a crafted stream
//! cannot turn one page into millions of patches.

use pdf2::{Dictionary, Object};

use crate::canvas::{BlendMode, Canvas, ClipMask};
use crate::function::Function;
use crate::geom::{Matrix, Point};
use crate::{Error, Result};

/// The most triangles one mesh shading may contribute to a paint.
///
/// The clause bounds nothing but the stream, and a type 6/7 mesh multiplies its
/// patch count by [`PATCH_SUBDIVISIONS`]²: a few kilobytes of bits can otherwise
/// become millions of triangles. In the shape of `MAX_TILE_CELLS`: a named
/// constant, a reported operator, a test.
pub(crate) const MAX_TRIANGLES: usize = 65_536;

/// The subdivision each patch edge is cut into: a patch becomes
/// `PATCH_SUBDIVISIONS²` quads, two triangles each — the plan's fixed factor,
/// so a crafted mesh cannot turn one stream into a billion triangles.
const PATCH_SUBDIVISIONS: usize = 4;

/// A vertex: a position in the mesh's own space and its colour components.
#[derive(Debug, Clone)]
struct Vertex {
    position: Point,
    components: Vec<f64>,
}

/// One triangle with its three vertices.
#[derive(Debug, Clone)]
struct Triangle {
    a: Vertex,
    b: Vertex,
    c: Vertex,
}

/// A decoded mesh: the triangles it paints, in the shading's own space.
#[derive(Debug, Clone, Default)]
pub(crate) struct Mesh {
    triangles: Vec<Triangle>,
}

/// Decode a mesh stream (8.7.4.5) into triangles.
///
/// Every malformed shape — an unknown flag, a short stream, a patch without its
/// control points, a triangle budget exceeded — is an error, which is what keeps
/// the `sh` report honest: the page says it could not paint this shading rather
/// than painting the part that could be read.
pub(crate) fn decode(dict: &Dictionary, data: &[u8], space_components: usize) -> Result<Mesh> {
    let space_components = space_components.max(1);
    let bits_per_coordinate = dict
        .get(b"BitsPerCoordinate")
        .and_then(Object::as_integer)
        .ok_or_else(|| Error::malformed("a mesh without /BitsPerCoordinate"))?;
    if !(1..=32).contains(&bits_per_coordinate) {
        return Err(Error::malformed(
            "a mesh with a /BitsPerCoordinate outside 1..32",
        ));
    }
    let bits_per_coordinate = bits_per_coordinate as u32;
    let bits_per_component = dict
        .get(b"BitsPerComponent")
        .and_then(Object::as_integer)
        .ok_or_else(|| Error::malformed("a mesh without /BitsPerComponent"))?;
    if !(1..=32).contains(&bits_per_component) {
        return Err(Error::malformed(
            "a mesh with a /BitsPerComponent outside 1..32",
        ));
    }
    let bits_per_component = bits_per_component as u32;
    let shading_type = dict
        .get(b"ShadingType")
        .and_then(Object::as_integer)
        .ok_or_else(|| Error::malformed("a mesh without /ShadingType"))?;
    // `/Decode` maps the coordinates and the colours separately (table 79): the
    // first half of the array belongs to the coordinates, the second to the
    // colour components. The split follows the component count, the only number
    // the clause gives for where the halves meet; a half without a `/Decode`
    // maps its raw range onto 0..1.
    let decode: Vec<f64> = dict
        .get(b"Decode")
        .and_then(Object::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Object::as_real)
                .collect::<Vec<f64>>()
        })
        .unwrap_or_default();
    // The `/Decode` array pairs each raw range with a mapped one; an odd
    // trailing value is ignored, the same rule the clause's table gives.
    let mut pairs = Vec::with_capacity(decode.len() / 2);
    let mut values = decode.iter();
    while let (Some(low), Some(high)) = (values.next(), values.next()) {
        pairs.push((*low, *high));
    }
    // The coordinate half is the first pair; the colour half is whatever follows.
    let coordinate_x = pairs.first().copied().unwrap_or((0.0, 1.0));
    let coordinate_y = pairs.get(1).copied().unwrap_or((0.0, 1.0));
    // The colour half starts after the two coordinate pairs, when the array has
    // them; a short array leaves every component on the 0..1 default.
    let components = if pairs.len() > 2 { &pairs[2..] } else { &[] };
    let component_pair = |index: usize| components.get(index).copied().unwrap_or((0.0, 1.0));
    let flag_bits = match dict.get(b"BitsPerFlag").and_then(Object::as_integer) {
        Some(bits) if bits >= 1 => bits as u32,
        Some(_) => return Err(Error::malformed("a mesh with a /BitsPerFlag below 1")),
        None => 0,
    };
    let mut reader = BitReader::new(data);
    let mut mesh = Mesh::default();
    let read_coordinate = |reader: &mut BitReader| -> Option<Point> {
        let (x, y) = (
            reader.bits(bits_per_coordinate)?,
            reader.bits(bits_per_coordinate)?,
        );
        Some(Point::new(
            decode_value(x, coordinate_x, bits_per_coordinate),
            decode_value(y, coordinate_y, bits_per_coordinate),
        ))
    };
    let read_components = |reader: &mut BitReader| -> Option<Vec<f64>> {
        (0..space_components)
            .map(|index| {
                let raw = reader.bits(bits_per_component)?;
                Some(decode_value(raw, component_pair(index), bits_per_component))
            })
            .collect()
    };
    match shading_type {
        4 => {
            if flag_bits < 1 {
                return Err(Error::malformed("a type 4 mesh without /BitsPerFlag"));
            }
            // The previous triangle's vertices: a continuing flag forms the
            // new triangle on one of its sides (8.7.4.5.5, Figure 25). Flag 1
            // continues on side *vbc* — the triangle is `(vb, vc, vd)` — and
            // flag 2 on side *vac*, `(va, vc, vd)`. Side *vab* is assumed
            // shared with a preceding triangle, so it is never reused.
            let mut previous: Option<[Vertex; 3]> = None;
            let mut triangle: Vec<Vertex> = Vec::with_capacity(3);
            let mut finished = false;
            // The loop leaves two ways: the flag read runs out, or the stream
            // is exhausted mid-loop, so it is not a plain `while let`.
            #[allow(clippy::while_let_loop)]
            loop {
                let Some(flag) = reader.bits(flag_bits) else {
                    break;
                };
                if flag > 2 {
                    return Err(Error::malformed("a mesh flag outside 0..2"));
                }
                let Some(read) = read_vertex(&mut reader, &read_coordinate, &read_components)
                else {
                    return Err(Error::malformed("a truncated type 4 mesh"));
                };
                // A flag-0 vertex begins a new triangle; a flag-1 or flag-2
                // vertex continues the *previous* triangle on one of its sides
                // (8.7.4.5.5, Figure 25). `previous` therefore persists across
                // the continuing vertices and is only replaced once a triangle
                // has been completed.
                let vertex = match flag {
                    // A flag-0 vertex begins a new triangle. The first one of
                    // a triangle finds `triangle` empty (the previous was taken
                    // when it completed); a later one appends to the vertices
                    // already read (8.7.4.5.5, Figure 25). Clearing on every
                    // flag-0 would wipe the vertices just read, so the clear
                    // happens only when the triangle is already empty.
                    0 => read,
                    1 => match &previous {
                        // `(va, vc, vd)`: the new vertex joins side vac.
                        Some([a, _, c]) => {
                            triangle.clear();
                            triangle.push(a.clone());
                            triangle.push(c.clone());
                            read
                        }
                        None => {
                            return Err(Error::malformed(
                                "a mesh continuation without a previous triangle",
                            ));
                        }
                    },
                    _ => match &previous {
                        // `(vb, vc, vd)`: the new vertex joins side vbc.
                        Some([_, b, c]) => {
                            triangle.clear();
                            triangle.push(b.clone());
                            triangle.push(c.clone());
                            read
                        }
                        None => {
                            return Err(Error::malformed(
                                "a mesh continuation without a previous triangle",
                            ));
                        }
                    },
                };
                triangle.push(vertex);
                if triangle.len() == 3 {
                    let taken = core::mem::take(&mut triangle);
                    let [a, b, c] = <[Vertex; 3]>::try_from(taken)
                        .map_err(|_| Error::malformed("a type 4 mesh without three vertices"))?;
                    push(
                        &mut mesh.triangles,
                        Triangle {
                            a: a.clone(),
                            b: b.clone(),
                            c: c.clone(),
                        },
                    )?;
                    previous = Some([a, b, c]);
                    finished = true;
                }
                if reader.exhausted() {
                    break;
                }
            }
            if !finished && !triangle.is_empty() {
                // The stream ended mid-triangle: three vertices are required,
                // so this is malformed rather than a partial paint.
                return Err(Error::malformed("a truncated type 4 mesh"));
            }
        }
        5 => {
            let per_row = dict
                .get(b"VerticesPerRow")
                .and_then(Object::as_integer)
                .ok_or_else(|| Error::malformed("a type 5 mesh without /VerticesPerRow"))?;
            if per_row < 2 {
                return Err(Error::malformed(
                    "a type 5 mesh with /VerticesPerRow below 2",
                ));
            }
            let per_row = per_row as usize;
            let mut row: Vec<Vertex> = Vec::new();
            let mut current: Vec<Vertex> = Vec::new();
            // As the type-4 loop: the vertex read running out and the stream
            // being exhausted are two exits, so it is not a plain `while let`.
            #[allow(clippy::while_let_loop)]
            loop {
                let Some(vertex) = read_vertex(&mut reader, &read_coordinate, &read_components)
                else {
                    break;
                };
                current.push(vertex);
                if current.len() == per_row {
                    row.append(&mut current);
                }
                if reader.exhausted() {
                    break;
                }
            }
            // The last row may be short; the clause pads the grid by repeating
            // the final vertex.
            if !current.is_empty() {
                let last = row.last().cloned().or_else(|| current.first().cloned());
                if let Some(last) = last {
                    while current.len() < per_row {
                        current.push(last.clone());
                    }
                    row.append(&mut current);
                }
            }
            let rows = row.len() / per_row;
            for band in 0..rows.saturating_sub(1) {
                for column in 0..per_row.saturating_sub(1) {
                    let upper_left = row[band * per_row + column].clone();
                    let upper_right = row[band * per_row + column + 1].clone();
                    let lower_left = row[(band + 1) * per_row + column].clone();
                    let lower_right = row[(band + 1) * per_row + column + 1].clone();
                    // Two triangles per cell, split along the upper-left to
                    // lower-right diagonal, as the clause's figure shows.
                    push(
                        &mut mesh.triangles,
                        Triangle {
                            a: upper_left.clone(),
                            b: lower_left,
                            c: lower_right.clone(),
                        },
                    )?;
                    push(
                        &mut mesh.triangles,
                        Triangle {
                            a: upper_left,
                            b: lower_right,
                            c: upper_right,
                        },
                    )?;
                }
            }
        }
        6 | 7 => {
            if flag_bits < 1 {
                return Err(Error::malformed("a patch mesh without /BitsPerFlag"));
            }
            let patch_points: usize = if shading_type == 7 { 16 } else { 12 };
            // One patch is a flag, `patch_points` coordinate pairs and four
            // colour components; the stream may end on a byte boundary with a
            // few padding bits, so a patch is read only when every one of its
            // bits is present rather than the padding being read as a flag.
            let patch_bits =
                flag_bits + patch_points as u32 * 2 * bits_per_coordinate + 4 * bits_per_component;
            // The previous patch's first and last control points: flags 1 and 2
            // reuse them the way type 4 reuses its edge (8.7.4.5.7–8).
            let mut previous: (Option<[Point; 2]>, Option<[Point; 2]>) = (None, None);
            loop {
                if reader.data.len() * 8 - reader.position < patch_bits as usize {
                    break;
                }
                let Some(flag) = reader.bits(flag_bits) else {
                    break;
                };
                if flag > 2 {
                    return Err(Error::malformed("a patch mesh flag outside 0..2"));
                }
                let points: Option<Vec<Point>> = (0..patch_points)
                    .map(|_| read_coordinate(&mut reader))
                    .collect();
                let Some(mut points) = points else {
                    return Err(Error::malformed("a truncated patch mesh"));
                };
                let colours: Option<Vec<Vec<f64>>> =
                    (0..4).map(|_| read_components(&mut reader)).collect();
                let Some(colours) = colours else {
                    return Err(Error::malformed("a truncated patch mesh"));
                };
                if flag != 0 {
                    // A continuing patch: its first two control points come from
                    // the previous patch's last edge (flag 1) or its first edge
                    // (flag 2).
                    let replacement = if flag == 1 { previous.1 } else { previous.0 };
                    let Some(replacement) = replacement else {
                        return Err(Error::malformed(
                            "a patch mesh continuation without a previous patch",
                        ));
                    };
                    points[0] = replacement[0];
                    points[1] = replacement[1];
                }
                tessellate(&mut mesh.triangles, &points, &colours)?;
                // The next flag reuses *this* patch's edges.
                previous = (
                    Some([points[0], points[1]]),
                    Some([points[patch_points - 2], points[patch_points - 1]]),
                );
            }
        }
        _ => {
            return Err(Error::malformed("a mesh without a known /ShadingType"));
        }
    }
    Ok(mesh)
}

/// Read one vertex: a coordinate pair then its colour components.
fn read_vertex(
    reader: &mut BitReader,
    read_coordinate: &dyn Fn(&mut BitReader) -> Option<Point>,
    read_components: &dyn Fn(&mut BitReader) -> Option<Vec<f64>>,
) -> Option<Vertex> {
    let position = read_coordinate(reader)?;
    let components = read_components(reader)?;
    Some(Vertex {
        position,
        components,
    })
}

/// Map a raw value through its `/Decode` pair, defaulting onto 0..1.
fn decode_value(raw: u32, decode: (f64, f64), bits: u32) -> f64 {
    let (low, high) = decode;
    if bits >= 32 {
        return low;
    }
    let span = (1_u64 << bits) - 1;
    #[allow(clippy::cast_precision_loss)]
    let position = f64::from(raw) / (span.max(1)) as f64;
    low + (high - low) * position
}

fn push(triangles: &mut Vec<Triangle>, triangle: Triangle) -> Result<()> {
    if triangles.len() >= MAX_TRIANGLES {
        return Err(Error::malformed(
            "a mesh with more than MAX_TRIANGLES triangles",
        ));
    }
    triangles.push(triangle);
    Ok(())
}

/// Cut one patch into [`PATCH_SUBDIVISIONS`]² quads and push two triangles each.
///
/// The surface is the bicubic Bézier patch of the clause's figure: the control
/// points steer the corners and, for type 7, the interior. The colour at each
/// subdivision point is the bilinear blend of the patch's four corner colours —
/// the plan's fixed subdivision, with the Gouraud blend across the patch.
fn tessellate(triangles: &mut Vec<Triangle>, points: &[Point], colours: &[Vec<f64>]) -> Result<()> {
    let shade = |u: f64, v: f64| -> Vec<f64> {
        let left = lerp_colours(&colours[0], &colours[2], u);
        let right = lerp_colours(&colours[1], &colours[3], u);
        lerp_colours(&left, &right, v)
    };
    let steps = PATCH_SUBDIVISIONS as f64;
    for row in 0..PATCH_SUBDIVISIONS {
        for column in 0..PATCH_SUBDIVISIONS {
            #[allow(clippy::cast_precision_loss)]
            let (u0, v0) = (
                f64::from(column as u32) / steps,
                f64::from(row as u32) / steps,
            );
            #[allow(clippy::cast_precision_loss)]
            let (u1, v1) = (
                f64::from((column + 1) as u32) / steps,
                f64::from((row + 1) as u32) / steps,
            );
            let vertex = |point: Point, u: f64, v: f64| Vertex {
                position: point,
                components: shade(u, v),
            };
            let quad = [
                bezier(points, u0, v0),
                bezier(points, u1, v0),
                bezier(points, u1, v1),
                bezier(points, u0, v1),
            ];
            let (a, b, c, d) = (
                vertex(quad[0], u0, v0),
                vertex(quad[1], u1, v0),
                vertex(quad[2], u1, v1),
                vertex(quad[3], u0, v1),
            );
            push(
                triangles,
                Triangle {
                    a: a.clone(),
                    b,
                    c: c.clone(),
                },
            )?;
            push(triangles, Triangle { a, c, b: d })?;
        }
    }
    Ok(())
}

fn lerp_colours(left: &[f64], right: &[f64], t: f64) -> Vec<f64> {
    left.iter()
        .zip(right.iter())
        .map(|(left, right)| left + (right - left) * t)
        .collect()
}

/// The point on the patch's bicubic Bézier surface at `(u, v)`.
///
/// Type 6's twelve control points are the clause's figure: four corners and
/// eight edge handles. Type 7 adds the four interior ones, which steer the
/// surface through the middle (table 77's layout).
fn bezier(points: &[Point], u: f64, v: f64) -> Point {
    if points.len() == 12 {
        // The v = 0 edge runs through p00, p01, p02, p30 as the figure lays
        // them out: the four corner handles first, then the two edges'.
        let p00 = points[0];
        let p01 = points[4];
        let p02 = points[5];
        let p30 = points[3];
        let p03 = points[8];
        let p31 = points[6];
        let p32 = points[7];
        let p33 = points[11];
        let bottom = cubic(p00, p01, p02, p30, u);
        let top = cubic(p03, p31, p32, p33, u);
        lerp_point(bottom, top, v)
    } else {
        // Type 7: sixteen control points, four per row.
        let rows: Vec<Point> = (0..4)
            .map(|row| {
                let base = row * 4;
                cubic(
                    points[base],
                    points[base + 1],
                    points[base + 2],
                    points[base + 3],
                    u,
                )
            })
            .collect();
        cubic(rows[0], rows[1], rows[2], rows[3], v)
    }
}

fn cubic(a: Point, b: Point, c: Point, d: Point, t: f64) -> Point {
    let (s, u) = (1.0 - t, t);
    let weight = [s * s * s, 3.0 * s * s * u, 3.0 * s * u * u, u * u * u];
    Point::new(
        weight[0] * a.x + weight[1] * b.x + weight[2] * c.x + weight[3] * d.x,
        weight[0] * a.y + weight[1] * b.y + weight[2] * c.y + weight[3] * d.y,
    )
}

fn lerp_point(a: Point, b: Point, t: f64) -> Point {
    Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

/// A big-endian bit reader over the mesh stream.
struct BitReader<'a> {
    data: &'a [u8],
    /// Bit position from the start of `data`.
    position: usize,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, position: 0 }
    }

    /// The next `count` bits, big-endian within each byte, or `None` when the
    /// stream runs out.
    fn bits(&mut self, count: u32) -> Option<u32> {
        if count == 0 || count > 32 || self.position + count as usize > self.data.len() * 8 {
            return None;
        }
        let mut value = 0_u32;
        for index in 0..count {
            let bit = self.position + index as usize;
            let byte = self.data[bit / 8];
            let shift = 7 - (bit % 8);
            value = (value << 1) | u32::from((byte >> shift) & 1);
        }
        self.position += count as usize;
        Some(value)
    }

    /// Whether every bit of the stream has been read.
    fn exhausted(&self) -> bool {
        self.position >= self.data.len() * 8
    }
}

/// Paint a decoded mesh over the canvas, inside `mask`, at `alpha` and `mode`.
///
/// `to_device` maps the mesh's shading space into device pixels. Every covered
/// pixel centre inside the mesh's bounding box is tested against the triangles
/// in order; the first one containing it paints, which is the same rule a path
/// fill uses for overlapping subpaths.
///
/// The parameter list mirrors the paint state a shading carries — the geometry,
/// the colour source and the blend — so it runs one over clippy's seven; the
/// alternatives (a struct, or splitting the colour source) would obscure that
/// correspondence for a single-caller internal entry point.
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
    for triangle in &mesh.triangles {
        for vertex in [&triangle.a, &triangle.b, &triangle.c] {
            let point = to_device.apply(vertex.position);
            min_x = min_x.min(point.x);
            min_y = min_y.min(point.y);
            max_x = max_x.max(point.x);
            max_y = max_y.max(point.y);
        }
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
    for y in first_y..last_y {
        for x in first_x..last_x {
            let coverage = mask.alpha(x, y);
            if coverage <= 0.0 {
                continue;
            }
            #[allow(clippy::cast_precision_loss)]
            let centre = Point::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            for triangle in &mesh.triangles {
                let a = to_device.apply(triangle.a.position);
                let b = to_device.apply(triangle.b.position);
                let c = to_device.apply(triangle.c.position);
                let Some(values) = barycentric_values(a, b, c, centre, triangle) else {
                    continue;
                };
                // With a `/Function`, the interpolated components are its input;
                // otherwise they are the colour itself.
                let colour = match function {
                    Some(function) => crate::shading::color_in(space, &function.eval(&values)),
                    None => crate::shading::color_in(space, &values),
                };
                canvas.blend_with(x, y, colour, alpha * coverage, mode);
                break;
            }
        }
    }
}

/// The interpolated components at `point` inside the triangle, or `None` when
/// the point is outside or the triangle is degenerate.
fn barycentric_values(
    a: Point,
    b: Point,
    c: Point,
    point: Point,
    triangle: &Triangle,
) -> Option<Vec<f64>> {
    // The area form, signed by the triangle's own orientation: the page's y-flip
    // makes a mesh triangle clockwise in device space, so a form that assumes
    // counter-clockwise winding returns negative weights and paints nothing.
    let denominator = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
    if denominator.abs() < 1e-12 {
        return None;
    }
    let beta = ((point.x - a.x) * (c.y - a.y) - (c.x - a.x) * (point.y - a.y)) / denominator;
    let gamma = ((b.x - a.x) * (point.y - a.y) - (point.x - a.x) * (b.y - a.y)) / denominator;
    let alpha = 1.0 - beta - gamma;
    if !(0.0..=1.0).contains(&alpha)
        || !(0.0..=1.0).contains(&beta)
        || !(0.0..=1.0).contains(&gamma)
    {
        return None;
    }
    let mut mixed = Vec::with_capacity(triangle.a.components.len());
    for (index, value) in triangle.a.components.iter().enumerate() {
        let other = triangle.b.components.get(index).copied().unwrap_or(*value);
        let third = triangle.c.components.get(index).copied().unwrap_or(*value);
        mixed.push(alpha * value + beta * other + gamma * third);
    }
    Some(mixed)
}

#[cfg(test)]
mod tests {
    use super::{BitReader, decode_value};

    #[test]
    fn the_bit_reader_reads_big_endian_across_bytes() {
        let mut reader = BitReader::new(&[0b1010_0000, 0b0000_0101]);
        assert_eq!(reader.bits(3), Some(0b101));
        // The next five bits are the tail of the first byte (`000`) and the
        // head of the second (`00`).
        assert_eq!(reader.bits(5), Some(0b00000));
        // The stream's next two bits are the second byte's head (`00`); the
        // `01` at its tail is three reads further on.
        assert_eq!(reader.bits(2), Some(0b00));
        assert_eq!(reader.bits(4), Some(0b0001));
        // The stream's last two bits are `01`, then nothing is left.
        assert_eq!(reader.bits(1), Some(0b0));
        assert_eq!(reader.bits(1), Some(0b1));
        assert_eq!(reader.bits(1), None);
    }

    #[test]
    fn a_read_past_the_end_is_none() {
        let mut reader = BitReader::new(&[0xFF]);
        assert_eq!(reader.bits(8), Some(0xFF));
        assert_eq!(reader.bits(1), None);
        assert!(reader.exhausted());
    }

    #[test]
    fn a_raw_value_maps_onto_zero_one_by_default() {
        assert_eq!(decode_value(0, (0.0, 1.0), 8), 0.0);
        assert_eq!(decode_value(255, (0.0, 1.0), 8), 1.0);
        assert_eq!(decode_value(128, (0.0, 1.0), 8), 128.0 / 255.0);
        // With a `/Decode` pair the range is remapped.
        assert_eq!(decode_value(255, (0.0, 2.0), 8), 2.0);
    }
}

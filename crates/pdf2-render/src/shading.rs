//! Shadings (`8.7.4`): types 1–3 sample per pixel; types 4–7 are painted by [`crate::mesh`].
mod axial;
mod bilinear;
#[path = "shading_bounds.rs"]
mod bounds;
mod fast;
mod lab;
mod space;
mod space_defaults;

#[cfg(test)]
pub(crate) use space::parse_space;
pub(crate) use space::{
    CmykFallback, ColorScratch, Space, check_space_depth, color_in, color_in_intent,
    color_in_scratch, icc_components, indexed_hival, parse_space_with_fallback,
};
#[cfg(feature = "icc-default-cmyk")]
pub(crate) use space_defaults::has_default_colour_space;
pub(crate) use space_defaults::{
    DeviceKind, bundled_cmyk_fallback, default_colour_spaces, default_device_space,
    initial_device_colour, remap_device_space_with_profiles,
};

use crate::canvas::{BlendMode, Canvas, ClipMask, Color};
use crate::entries::{flags, numbers};
use crate::function::{EvalScratch, Function};
use crate::geom::Matrix;
use crate::image::SharedImageCache;
use crate::{Error, Result, mesh};
use pdf2::{Dictionary, Document, Object};
/// A parsed shading.
#[derive(Debug, Clone)]
pub(crate) struct Shading {
    space: Space,
    /// `/Matrix` maps shading space into the default space (type 1).
    matrix: Matrix,
    kind: Kind,
    /// `/BBox` in shading space, clipping the painted region (Table 78).
    bbox: Option<[f64; 4]>,
    /// `/Background` colour, painted only for shading patterns (Table 78).
    background: Option<Color>,
}
#[derive(Debug, Clone)]
enum Kind {
    /// Type 1: `f(x, y)` over `/Domain`, which `/Matrix` maps into the page.
    Function {
        domain: [f64; 4],
        function: Function,
    },
    /// Type 2: `f(t)` along a line, `t` the projection of the point onto it.
    Axial {
        coords: [f64; 4],
        /// `[t0 t1]`: the axis runs from `t0` to `t1`, not necessarily 0 to 1.
        domain: [f64; 2],
        function: Function,
        extend: [bool; 2],
    },
    /// Type 3: `f(t)` outwards from two circles.
    Radial {
        coords: [f64; 6],
        /// `[t0 t1]`: the function argument at the starting and ending circles.
        domain: [f64; 2],
        function: Function,
        extend: [bool; 2],
    },
    /// Types 4–7 mesh shadings; `None` marks a mesh whose decode failed.
    Mesh {
        mesh: Option<std::rc::Rc<crate::mesh::Mesh>>,
        function: Option<Function>,
    },
}
impl Shading {
    /// Read a shading from an object that may be a reference or a dictionary.
    ///
    /// `cache` holds the decoded mesh geometry of a shading stream across
    /// renders, keyed by the stream's object id when `object` is a reference.
    pub(crate) fn from_object(
        document: &Document,
        object: &Object,
        resources: Option<&Dictionary>,
        output_profiles: &[Option<pdf2::ObjectId>; 3],
        cache: Option<&SharedImageCache>,
    ) -> Result<Self> {
        match object {
            Object::Stream(stream) => {
                Self::from_stream(document, stream, resources, output_profiles, cache, None)
            }
            Object::Reference(id) => match document.get_object(*id)? {
                Object::Stream(stream) => Self::from_stream(
                    document,
                    &stream,
                    resources,
                    output_profiles,
                    cache,
                    Some(*id),
                ),
                other => Self::from_value(document, other, resources, output_profiles),
            },
            other => Self::from_value(document, other.clone(), resources, output_profiles),
        }
    }
    /// A shading whose bits live in the stream's own payload.
    fn from_stream(
        document: &Document,
        stream: &pdf2::Stream,
        resources: Option<&Dictionary>,
        output_profiles: &[Option<pdf2::ObjectId>; 3],
        cache: Option<&SharedImageCache>,
        object_id: Option<pdf2::ObjectId>,
    ) -> Result<Self> {
        let data = document.decode_stream(stream)?;
        let mut shading = Self::parse(document, stream.dict(), resources, output_profiles)?;
        let components = shading.space_components();
        if let Kind::Mesh { mesh, .. } = &mut shading.kind {
            *mesh = Some(crate::mesh_cache::decode_mesh(
                document,
                stream.dict(),
                &data,
                components,
                cache,
                object_id,
            )?);
        }
        Ok(shading)
    }

    fn from_value(
        document: &Document,
        object: Object,
        resources: Option<&Dictionary>,
        output_profiles: &[Option<pdf2::ObjectId>; 3],
    ) -> Result<Self> {
        let Object::Dictionary(dict) = object else {
            return Err(Error::malformed("a /Shading that is not a dictionary"));
        };
        Self::parse(document, &dict, resources, output_profiles)
    }
    /// Paint the shading whole, or where a shading pattern's path fills.
    pub(crate) fn paint_through(
        &self,
        canvas: &mut Canvas,
        mask: &ClipMask,
        alpha: f64,
        mode: BlendMode,
    ) {
        paint(self, canvas, mask, alpha, mode);
    }
    /// Read a shading dictionary.
    pub(crate) fn parse(
        document: &Document,
        dict: &Dictionary,
        resources: Option<&Dictionary>,
        output_profiles: &[Option<pdf2::ObjectId>; 3],
    ) -> Result<Self> {
        let space_object = match dict.get(b"ColorSpace") {
            Some(value) => crate::entries::resolve(document, value, 0)?,
            None => return Err(Error::malformed("a shading without a /ColorSpace")),
        };
        let space_object = remap_device_space_with_profiles(
            document,
            resources,
            space_object.as_ref(),
            output_profiles,
        )?;
        let fallback = bundled_cmyk_fallback(document, resources, output_profiles);
        let space = parse_space_with_fallback(document, &space_object, fallback)?;
        let shading_type = crate::entries::integer(document, dict.get(b"ShadingType"), 0)?;
        let function = match shading_type {
            Some(4..=7) => parse_function(document, dict.get(b"Function")).ok(),
            _ => Some(parse_function(document, dict.get(b"Function"))?),
        };
        let matrix = crate::matrix_util::resolved_matrix(document, dict);
        let kind = match shading_type {
            Some(1) => Kind::Function {
                domain: numbers(document, dict, b"Domain", 4)?.unwrap_or([0.0, 1.0, 0.0, 1.0]),
                function: function
                    .ok_or_else(|| Error::malformed("a function shading without a /Function"))?,
            },
            Some(2) => Kind::Axial {
                coords: numbers(document, dict, b"Coords", 4)?
                    .ok_or(Error::malformed("an axial shading without /Coords"))?,
                domain: numbers(document, dict, b"Domain", 2)?.unwrap_or([0.0, 1.0]),
                function: function
                    .ok_or_else(|| Error::malformed("an axial shading without a /Function"))?,
                extend: flags(document, dict, b"Extend")?,
            },
            Some(3) => Kind::Radial {
                coords: numbers(document, dict, b"Coords", 6)?
                    .ok_or(Error::malformed("a radial shading without /Coords"))?,
                domain: numbers(document, dict, b"Domain", 2)?.unwrap_or([0.0, 1.0]),
                function: function
                    .ok_or_else(|| Error::malformed("a radial shading without a /Function"))?,
                extend: flags(document, dict, b"Extend")?,
            },
            Some(4..=7) => Kind::Mesh {
                mesh: None,
                function,
            },
            _ => return Err(Error::malformed("a shading without a known /ShadingType")),
        };
        let bbox = bounds::parse_bbox(document, dict)?;
        let background = bounds::parse_background(document, dict, &space)?;
        Ok(Self {
            space,
            matrix,
            kind,
            bbox,
            background,
        })
    }
    /// The colour at `(x, y)` in shading space, when inside its region.
    fn colour_at(
        &self,
        x: f64,
        y: f64,
        out: &mut Vec<f64>,
        scratch: &mut EvalScratch,
        colors: &mut ColorScratch,
    ) -> Option<Color> {
        if !self.values_at(x, y, out, scratch) {
            return None;
        }
        Some(color_in_scratch(&self.space, out, colors))
    }

    /// Evaluate the shading's function at `(x, y)` into `out`, when inside its region.
    fn values_at(&self, x: f64, y: f64, out: &mut Vec<f64>, scratch: &mut EvalScratch) -> bool {
        let t = match &self.kind {
            Kind::Function { domain, function } => {
                if x < domain[0] || x > domain[1] || y < domain[2] || y > domain[3] {
                    return false;
                }
                function.eval_into_scratch(&[x, y], out, scratch);
                return true;
            }
            Kind::Axial {
                coords,
                domain,
                extend,
                ..
            } => {
                let (x0, y0, x1, y1) = (coords[0], coords[1], coords[2], coords[3]);
                let (dx, dy) = (x1 - x0, y1 - y0);
                let length = dx * dx + dy * dy;
                if length <= 0.0 {
                    return false;
                }
                let position = ((x - x0) * dx + (y - y0) * dy) / length;
                if (position < 0.0 && !extend[0]) || (position > 1.0 && !extend[1]) {
                    return false;
                }
                let position = position.clamp(0.0, 1.0);
                domain[0] + position * (domain[1] - domain[0])
            }
            Kind::Radial {
                coords,
                domain,
                extend,
                ..
            } => {
                let (x0, y0, r0, x1, y1, r1) = (
                    coords[0], coords[1], coords[2], coords[3], coords[4], coords[5],
                );
                if r0 <= 0.0 && r1 <= 0.0 {
                    return false;
                }
                let (dx, dy, dr) = (x1 - x0, y1 - y0, r1 - r0);
                let (px, py) = (x - x0, y - y0);
                let a = dx * dx + dy * dy - dr * dr;
                let b = -2.0 * (px * dx + py * dy + r0 * dr);
                let c = px * px + py * py - r0 * r0;
                let Some((low, high)) = solve_quadratic(a, b, c) else {
                    return false;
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
                    return false;
                };
                domain[0] + s * (domain[1] - domain[0])
            }
            Kind::Mesh { .. } => return false,
        };
        let function = match &self.kind {
            Kind::Axial { function, .. } | Kind::Radial { function, .. } => function,
            Kind::Function { .. } | Kind::Mesh { .. } => return false,
        };
        function.eval_into_scratch(&[t], out, scratch);
        true
    }

    /// A constant axial shading paints one colour everywhere it extends.
    fn constant_axial(&self) -> Option<Color> {
        let Kind::Axial {
            domain,
            extend,
            function,
            ..
        } = &self.kind
        else {
            return None;
        };
        if *extend != [true, true] || !function.is_constant() {
            return None;
        }
        let mut values = Vec::new();
        function.eval_into(&[domain[0]], &mut values);
        Some(self.color(&values))
    }

    /// An unrestricted constant pattern is exactly a solid text paint.
    pub(crate) fn constant_pattern_color(&self) -> Option<Color> {
        if self.bbox.is_some() || self.background.is_some() {
            return None;
        }
        self.constant_axial()
    }

    /// The shading's `/Matrix`, mapping shading space to default space.
    pub(crate) fn matrix(&self) -> Matrix {
        self.matrix
    }
    /// The shading's `/Background` colour, for shading patterns (Table 78).
    pub(crate) fn background(&self) -> Option<Color> {
        self.background
    }
    /// The shading with its matrix replaced by the full shading-to-device product.
    pub(crate) fn with_matrix(&self, matrix: Matrix) -> Self {
        Self {
            matrix,
            ..self.clone()
        }
    }

    fn color(&self, values: &[f64]) -> Color {
        color_in(&self.space, values)
    }

    /// The number of colour components the shading's space carries.
    fn space_components(&self) -> usize {
        self.space.components()
    }
}

/// Paint a shading over the canvas, inside `mask` and `bounds` (device space).
pub(crate) fn paint(
    shading: &Shading,
    canvas: &mut Canvas,
    mask: &ClipMask,
    alpha: f64,
    mode: BlendMode,
) {
    let clipped = bounds::clip_to_bbox(shading, canvas, mask);
    let mask = clipped.as_ref().unwrap_or(mask);
    if let Kind::Mesh { mesh, function } = &shading.kind {
        let Some(mesh) = mesh else {
            return;
        };
        mesh::paint_mesh(
            mesh,
            shading.matrix(),
            &shading.space,
            function.as_ref(),
            canvas,
            mask,
            alpha,
            mode,
        );
        return;
    }
    if let Some(colour) = shading.constant_axial() {
        canvas.fill_mask_solid(mask, colour, alpha, mode);
        return;
    }
    let Some(inverse) = shading.matrix().invert() else {
        return;
    };
    let bounds = match &shading.kind {
        Kind::Function { domain, .. } => {
            let matrix = shading.matrix();
            let corners = [
                matrix.apply(crate::geom::Point::new(domain[0], domain[2])),
                matrix.apply(crate::geom::Point::new(domain[1], domain[2])),
                matrix.apply(crate::geom::Point::new(domain[0], domain[3])),
                matrix.apply(crate::geom::Point::new(domain[1], domain[3])),
            ];
            let min = |axis: fn(&crate::geom::Point) -> f64| {
                corners.iter().map(axis).fold(f64::INFINITY, f64::min)
            };
            let max = |axis: fn(&crate::geom::Point) -> f64| {
                corners.iter().map(axis).fold(f64::NEG_INFINITY, f64::max)
            };
            let (min_x, max_x, min_y, max_y) =
                (min(|p| p.x), max(|p| p.x), min(|p| p.y), max(|p| p.y));
            if [min_x, max_x, min_y, max_y]
                .iter()
                .all(|value| value.is_finite())
            {
                (
                    min_x.floor().max(0.0) as u32,
                    max_x.ceil().clamp(0.0, f64::from(canvas.width())) as u32,
                    min_y.floor().max(0.0) as u32,
                    max_y.ceil().clamp(0.0, f64::from(canvas.height())) as u32,
                )
            } else {
                (0, canvas.width(), 0, canvas.height())
            }
        }
        _ => (0, canvas.width(), 0, canvas.height()),
    };
    if axial::paint(shading, canvas, mask, alpha, mode, inverse, bounds) {
        return;
    }
    if fast::paint(shading, canvas, mask, alpha, mode, inverse, bounds) {
        return;
    }
    let (min_x, max_x, min_y, max_y) = bounds;
    let mut colours = Vec::new();
    let mut scratch = EvalScratch::default();
    let mut color_scratch = ColorScratch::default();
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
        canvas.touch_row(y);
        for (offset, &coverage_byte) in row.iter().enumerate().take(last + 1).skip(first) {
            if coverage_byte == 0 {
                continue;
            }
            let coverage = f64::from(coverage_byte) / 255.0;
            let pixel_x = u32::try_from(start + offset).unwrap_or(0);
            #[allow(clippy::cast_precision_loss)]
            let point = (f64::from(pixel_x) + 0.5, f64::from(y) + 0.5);
            let local = inverse.apply(crate::geom::Point::new(point.0, point.1));
            let Some(colour) = shading.colour_at(
                local.x,
                local.y,
                &mut colours,
                &mut scratch,
                &mut color_scratch,
            ) else {
                continue;
            };
            canvas.blend_rgb_untouched(pixel_x, y, colour.to_bytes(), alpha * coverage, mode);
        }
    }
}

fn solve_quadratic(a: f64, b: f64, c: f64) -> Option<(f64, f64)> {
    if a.abs() < 1e-12 {
        if b.abs() < 1e-12 {
            return None;
        }
        let t = -c / b;
        return Some((t, t));
    }
    let discriminant = b * b - 4.0 * a * c;
    if discriminant < 0.0 {
        return None;
    }
    let root = discriminant.sqrt();
    let first = (-b + root) / (2.0 * a);
    let second = (-b - root) / (2.0 * a);
    Some((first.min(second), first.max(second)))
}

fn parse_function(document: &Document, object: Option<&Object>) -> Result<Function> {
    let Some(object) = object else {
        return Err(Error::malformed("a shading without a /Function"));
    };
    Function::parse(document, object)
}

#[cfg(test)]
mod tests;

//! Shadings (`8.7.4`): types 1–3 sample per pixel; types 4–7 are painted by [`crate::mesh`].
mod axial;
mod bilinear;
#[path = "shading_bounds.rs"]
mod bounds;
mod fast;
mod lab;

use crate::canvas::{BlendMode, Canvas, ClipMask, Color};
use crate::function::{EvalScratch, Function};
use crate::geom::Matrix;
use crate::{Error, Result, mesh};
use fast::clamped;
use lab::lab_color;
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
pub(crate) enum Space {
    Gray,
    Rgb,
    Cmyk,
    /// `/CalGray` (`8.6.5.3`): one gamma curve against a white point.
    CalGray(crate::cie::CalGray),
    /// `/CalRGB` (`8.6.5.4`): gamma-decoded components and a XYZ matrix.
    CalRgb(crate::cie::CalRgb),
    /// `/Lab` (`8.6.5.5`): CIE L*a*b* against the dictionary's white point.
    Lab {
        white: [f64; 3],
        range: [f64; 4],
    },
    /// `/ICCBased` (`8.6.5.5`), managed by `moxcms` with the `icc` feature.
    #[cfg(feature = "icc")]
    Icc(std::rc::Rc<crate::icc::Icc>),
    /// `/Separation` (8.6.6.4): one tint through its function.
    Separation {
        alternate: Box<Space>,
        tint: Function,
    },
    /// `/DeviceN` (8.6.6.5): N tint values through one function.
    DeviceN {
        alternate: Box<Space>,
        tint: Function,
        components: usize,
    },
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
    pub(crate) fn from_object(document: &Document, object: &Object) -> Result<Self> {
        match object {
            Object::Stream(stream) => Self::from_stream(document, stream),
            Object::Reference(id) => match document.get_object(*id)? {
                Object::Stream(stream) => Self::from_stream(document, &stream),
                other => Self::from_value(document, other),
            },
            other => Self::from_value(document, other.clone()),
        }
    }
    /// A shading whose bits live in the stream's own payload.
    fn from_stream(document: &Document, stream: &pdf2::Stream) -> Result<Self> {
        let data = document.decode_stream(stream)?;
        let mut shading = Self::parse(document, stream.dict())?;
        let components = shading.space_components();
        if let Kind::Mesh { mesh, .. } = &mut shading.kind {
            *mesh = Some(std::rc::Rc::new(mesh::decode(
                stream.dict(),
                &data,
                components,
            )?));
        }
        Ok(shading)
    }

    fn from_value(document: &Document, object: Object) -> Result<Self> {
        let Object::Dictionary(dict) = object else {
            return Err(Error::malformed("a /Shading that is not a dictionary"));
        };
        Self::parse(document, &dict)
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
    pub(crate) fn parse(document: &Document, dict: &Dictionary) -> Result<Self> {
        let space_object = match dict.get(b"ColorSpace") {
            Some(Object::Reference(id)) => document.get_object(*id)?,
            Some(other) => other.clone(),
            None => return Err(Error::malformed("a shading without a /ColorSpace")),
        };
        let space = parse_space(document, &space_object)?;
        let function = match dict.get(b"ShadingType").and_then(Object::as_integer) {
            Some(4..=7) => parse_function(document, dict.get(b"Function")).ok(),
            _ => Some(parse_function(document, dict.get(b"Function"))?),
        };
        let matrix = crate::matrix_util::resolved_matrix(document, dict);
        let kind = match dict.get(b"ShadingType").and_then(Object::as_integer) {
            Some(1) => Kind::Function {
                domain: numbers(dict, b"Domain", 4).unwrap_or([0.0, 1.0, 0.0, 1.0]),
                function: function
                    .ok_or_else(|| Error::malformed("a function shading without a /Function"))?,
            },
            Some(2) => Kind::Axial {
                coords: numbers(dict, b"Coords", 4)
                    .ok_or(Error::malformed("an axial shading without /Coords"))?,
                domain: numbers(dict, b"Domain", 2).unwrap_or([0.0, 1.0]),
                function: function
                    .ok_or_else(|| Error::malformed("an axial shading without a /Function"))?,
                extend: flags(dict, b"Extend"),
            },
            Some(3) => Kind::Radial {
                coords: numbers(dict, b"Coords", 6)
                    .ok_or(Error::malformed("a radial shading without /Coords"))?,
                domain: numbers(dict, b"Domain", 2).unwrap_or([0.0, 1.0]),
                function: function
                    .ok_or_else(|| Error::malformed("a radial shading without a /Function"))?,
                extend: flags(dict, b"Extend"),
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

impl Space {
    /// The number of components a colour in this space carries.
    pub(crate) fn components(&self) -> usize {
        match self {
            Self::Gray | Self::CalGray(_) | Self::Separation { .. } => 1,
            Self::Rgb | Self::CalRgb(_) | Self::Lab { .. } => 3,
            Self::Cmyk => 4,
            #[cfg(feature = "icc")]
            Self::Icc(profile) => profile.components(),
            Self::DeviceN { components, .. } => *components,
        }
    }
}
/// Maximum nesting of `/Separation`, `/DeviceN` and `/ICCBased` alternates.
pub(crate) const MAX_SPACE_DEPTH: usize = 32;

pub(crate) fn check_space_depth(depth: usize) -> Result<()> {
    if depth > MAX_SPACE_DEPTH {
        return Err(Error::malformed("a colour space nested too deeply"));
    }
    Ok(())
}

/// Resolve a colour space object, including the array forms a shading may use.
pub(crate) fn parse_space(document: &Document, object: &Object) -> Result<Space> {
    parse_space_at(document, object, 0)
}

fn parse_space_at(document: &Document, object: &Object, depth: usize) -> Result<Space> {
    check_space_depth(depth)?;
    let object = match object {
        Object::Reference(id) => document.get_object(*id)?,
        other => other.clone(),
    };
    match object {
        Object::Name(name) => match name.as_slice() {
            b"DeviceGray" | b"CalGray" => Ok(Space::Gray),
            b"DeviceRGB" | b"CalRGB" => Ok(Space::Rgb),
            b"DeviceCMYK" => Ok(Space::Cmyk),
            _ => Err(Error::Unsupported {
                what: "a colour space other than Gray, RGB, CMYK, Separation or DeviceN",
            }),
        },
        Object::Array(items) => {
            let family = items
                .first()
                .and_then(Object::as_name)
                .unwrap_or(b"")
                .to_vec();
            match family.as_slice() {
                b"ICCBased" => return icc_based(document, &items, depth),
                b"Lab" => {
                    let (white, range) = crate::cie::lab_space(document, &items)?;
                    return Ok(Space::Lab { white, range });
                }
                b"CalGray" => {
                    return crate::cie::CalGray::from_array(document, &items).map(Space::CalGray);
                }
                b"CalRGB" => {
                    return crate::cie::CalRgb::from_array(document, &items).map(Space::CalRgb);
                }
                b"Separation" | b"DeviceN" => {}
                _ => {
                    return Err(Error::Unsupported {
                        what: "an array colour space other than ICCBased, Lab, Separation or DeviceN",
                    });
                }
            }
            let alternate_at = 2;
            let Some(alternate) = items.get(alternate_at) else {
                return Err(Error::malformed(
                    "a colour space array without an alternate",
                ));
            };
            let alternate = Box::new(parse_space_at(document, alternate, depth + 1)?);
            let Some(tint_object) = items.last() else {
                return Err(Error::malformed("a colour space array without a function"));
            };
            let tint = Function::parse(document, tint_object)?;
            let components = if family == b"DeviceN" {
                let Some(names) = items.get(1).and_then(Object::as_array) else {
                    return Err(Error::malformed("a /DeviceN space without colourants"));
                };
                names.len()
            } else {
                1
            };
            match family.as_slice() {
                b"Separation" => Ok(Space::Separation { alternate, tint }),
                b"DeviceN" => Ok(Space::DeviceN {
                    alternate,
                    tint,
                    components,
                }),
                _ => Err(Error::Unsupported {
                    what: "an array colour space other than ICCBased, Separation or DeviceN",
                }),
            }
        }
        _ => Err(Error::malformed(
            "a colour space that is neither a name nor an array",
        )),
    }
}

/// How many components an `/ICCBased` profile declares, and the space that means.
pub(crate) fn icc_components(document: &Document, items: &[Object]) -> Result<Space> {
    icc_components_at(document, items, 0)
}

fn icc_components_at(document: &Document, items: &[Object], depth: usize) -> Result<Space> {
    check_space_depth(depth)?;
    let Some(Object::Reference(id)) = items.get(1) else {
        return Err(Error::malformed("an /ICCBased space without a stream"));
    };
    let profile = document.stream(*id)?;
    match profile.dict().get(b"N").and_then(Object::as_integer) {
        Some(1) => Ok(Space::Gray),
        Some(3) => Ok(Space::Rgb),
        Some(4) => Ok(Space::Cmyk),
        _ => match profile.dict().get(b"Alternate") {
            Some(alternate) => parse_space_at(document, alternate, depth + 1),
            None => Err(Error::Unsupported {
                what: "an /ICCBased colour space of a component count it cannot name",
            }),
        },
    }
}

fn icc_based(document: &Document, items: &[Object], depth: usize) -> Result<Space> {
    #[cfg(feature = "icc")]
    if let Some(profile) = crate::icc::parse(document, items, intent_of(document, items))? {
        return Ok(Space::Icc(std::rc::Rc::new(profile)));
    }
    icc_components_at(document, items, depth)
}

/// The `/Intent` an `/ICCBased` array states (`8.6.5.8`), defaulting to Perceptual.
#[cfg(feature = "icc")]
fn intent_of(document: &Document, items: &[Object]) -> i64 {
    let Some(Object::Reference(id)) = items.get(1) else {
        return 0;
    };
    document
        .stream(*id)
        .ok()
        .and_then(|stream| stream.dict().get(b"Intent").and_then(Object::as_integer))
        .filter(|value| (0..=3).contains(value))
        .unwrap_or(0)
}

/// Reusable buffers for the per-pixel tint evaluation `/Separation` and
/// `/DeviceN` paint with: the tint function's output and its evaluator scratch.
#[derive(Default)]
pub(crate) struct ColorScratch {
    value: Vec<f64>,
    eval: EvalScratch,
}

/// A colour in `space` from `values` (tints for `/Separation` and `/DeviceN`).
pub(crate) fn color_in(space: &Space, values: &[f64]) -> Color {
    match space {
        Space::Separation { .. } | Space::DeviceN { .. } => {
            let mut scratch = ColorScratch::default();
            color_in_scratch(space, values, &mut scratch)
        }
        _ => color_in_direct(space, values),
    }
}

/// [`color_in`], reusing `scratch` across calls instead of allocating the tint
/// function's output and evaluator state per pixel.
pub(crate) fn color_in_scratch(space: &Space, values: &[f64], scratch: &mut ColorScratch) -> Color {
    match space {
        Space::Separation { alternate, tint } => {
            tint.eval_into_scratch(&[clamped(values, 0)], &mut scratch.value, &mut scratch.eval);
            color_in_alternate(alternate, &scratch.value)
        }
        Space::DeviceN {
            alternate, tint, ..
        } => {
            tint.eval_into_scratch(values, &mut scratch.value, &mut scratch.eval);
            color_in_alternate(alternate, &scratch.value)
        }
        _ => color_in_direct(space, values),
    }
}

/// The alternate of a separation's tint is a device or CIE space in practice;
/// a malformed nested tint falls back to [`color_in`] so it stays bounded.
fn color_in_alternate(space: &Space, values: &[f64]) -> Color {
    match space {
        Space::Separation { .. } | Space::DeviceN { .. } => color_in(space, values),
        _ => color_in_direct(space, values),
    }
}

fn color_in_direct(space: &Space, values: &[f64]) -> Color {
    let at = |index: usize| clamped(values, index);
    match space {
        Space::Gray => Color::rgb(at(0), at(0), at(0)),
        Space::Rgb => Color::rgb(at(0), at(1), at(2)),
        Space::Cmyk => Color::from_cmyk(at(0), at(1), at(2), at(3)),
        Space::CalGray(cal) => cal.color(values),
        Space::CalRgb(cal) => cal.color(values),
        Space::Lab { white, range } => lab_color(values, *white, *range),
        #[cfg(feature = "icc")]
        Space::Icc(profile) => profile.color(values),
        Space::Separation { .. } | Space::DeviceN { .. } => color_in(space, values),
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

fn numbers<const N: usize>(dict: &Dictionary, key: &[u8], count: usize) -> Option<[f64; N]> {
    let Object::Array(items) = dict.get(key)? else {
        return None;
    };
    let values: Vec<f64> = items.iter().filter_map(Object::as_real).collect();
    if values.len() < count || N != count {
        return None;
    }
    let mut out = [0.0; N];
    out.copy_from_slice(&values[..count]);
    Some(out)
}

fn flags(dict: &Dictionary, key: &[u8]) -> [bool; 2] {
    match dict.get(key) {
        Some(Object::Array(items)) => [
            matches!(items.first(), Some(Object::Boolean(true))),
            matches!(items.get(1), Some(Object::Boolean(true))),
        ],
        _ => [false, false],
    }
}

#[cfg(test)]
mod tests;

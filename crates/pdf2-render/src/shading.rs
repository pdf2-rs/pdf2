//! Shadings (`8.7.4`): axial, radial, function-based and mesh gradients.
//!
//! A shading maps a *parameter* `t` — how far along an axis, how far out from a
//! centre, or where a point sits in a box — through a `/Function` to a colour, and
//! paints it over a region. Types 1 (function-based), 2 (axial) and 3 (radial) are
//! computed per pixel here; types 4–7 (the mesh shadings, `8.7.4.5.5`–`.8`) carry
//! their colours at vertices and are decoded and painted by [`crate::mesh`].
//!
//! Painting is per pixel inside the batch's bounding box and the current clip,
//! which is slower than a scanline gradient but is the same code for all the
//! types and cannot drift from what the `sh` operator asked for.
use crate::canvas::{BlendMode, Canvas, ClipMask, Color};
use crate::function::Function;
use crate::geom::Matrix;
use crate::{Error, Result, mesh};
use pdf2::{Dictionary, Document, Object};
/// A parsed shading.
#[derive(Debug, Clone)]
pub(crate) struct Shading {
    space: Space,
    /// `/Matrix` maps shading space into the default space (type 1).
    matrix: Matrix,
    kind: Kind,
}
#[derive(Debug, Clone)]
pub(crate) enum Space {
    Gray,
    Rgb,
    Cmyk,
    /// `/Lab` (`8.6.5.5`): CIE L*a*b* against the dictionary's white point.
    Lab {
        white: [f64; 3],
        range: [f64; 4],
    },
    /// `/ICCBased` (`8.6.5.5`): the samples are managed through `moxcms` when
    /// the `icc` feature is on, and read by component count when it is off.
    #[cfg(feature = "icc")]
    Icc(std::rc::Rc<crate::icc::Icc>),
    /// `/Separation` (8.6.6.4): one tint value through its function into the
    /// alternate space.
    Separation {
        alternate: Box<Space>,
        tint: Function,
    },
    /// `/DeviceN` (8.6.6.5): N tint values through one function.
    DeviceN {
        alternate: Box<Space>,
        tint: Function,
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
        function: Function,
        extend: [bool; 2],
    },
    /// Types 4–7 (`8.7.4.5`): the mesh shadings, decoded by [`crate::mesh`].
    ///
    /// The decoded triangles are kept so a shading is parsed once, however
    /// often it is painted; `None` is a mesh whose decode failed, which the
    /// paint reports rather than paints.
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
            // A malformed mesh keeps the `sh` report instead of painting a
            // partial one, so the decode error is propagated, not swallowed.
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
    /// The colours this shading produces, as a fill would use them: `sh` paints
    /// it whole, a shading pattern paints it where a path fills.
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
        // A mesh shading's `/Function` is optional and may be malformed; the
        // other types require it.
        let function = match dict.get(b"ShadingType").and_then(Object::as_integer) {
            Some(4..=7) => parse_function(document, dict.get(b"Function")).ok(),
            _ => Some(parse_function(document, dict.get(b"Function"))?),
        };
        let matrix = dict
            .get(b"Matrix")
            .and_then(Object::as_array)
            .and_then(matrix_operand)
            .unwrap_or(Matrix::IDENTITY);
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
                function: function
                    .ok_or_else(|| Error::malformed("a radial shading without a /Function"))?,
                extend: flags(dict, b"Extend"),
            },
            Some(4..=7) => {
                // The bits live in the shading's own stream, which `parse` does
                // not see; `from_stream` fills them in. A malformed mesh keeps
                // the report instead of painting a partial one.
                Kind::Mesh {
                    mesh: None,
                    function,
                }
            }
            _ => return Err(Error::malformed("a shading without a known /ShadingType")),
        };
        Ok(Self {
            space,
            matrix,
            kind,
        })
    }
    /// The colour of the shading at `(x, y)` in the *shading's* space, if the
    /// point is inside its region.
    pub(crate) fn colour_at(&self, x: f64, y: f64, out: &mut Vec<f64>) -> Option<Color> {
        let t = match &self.kind {
            Kind::Function { domain, function } => {
                // `/Matrix` maps the domain rectangle into the target space, so
                // the inverse has already put this point *in domain space*
                // (8.7.4.5.2). Nothing is renormalised through /BBox: that box
                // is a clip, not part of the coordinate map.
                if x < domain[0] || x > domain[1] || y < domain[2] || y > domain[3] {
                    return None;
                }
                function.eval_into(&[x, y], out);
                return Some(self.color(out));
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
                    return None;
                }
                // The axis position is x' in 0..=1; the function's argument is
                // that mapped into the shading's /Domain (8.7.4.5.3), which
                // defaults to [0 1]. Extending clamps to the domain endpoints.
                let position = ((x - x0) * dx + (y - y0) * dy) / length;
                if (position < 0.0 && !extend[0]) || (position > 1.0 && !extend[1]) {
                    return None;
                }
                let position = position.clamp(0.0, 1.0);
                domain[0] + position * (domain[1] - domain[0])
            }
            Kind::Radial { coords, extend, .. } => {
                // The parameter is the `t` where the point lies on the circle
                // `(1-t) c0 + t c1` — a quadratic in `t`.
                let (x0, y0, r0, x1, y1, r1) = (
                    coords[0], coords[1], coords[2], coords[3], coords[4], coords[5],
                );
                let (dx, dy, dr) = (x1 - x0, y1 - y0, r1 - r0);
                let (px, py) = (x - x0, y - y0);
                let a = dx * dx + dy * dy - dr * dr;
                let b = -2.0 * (px * dx + py * dy + r0 * dr);
                let c = px * px + py * py - r0 * r0;
                let (low, high) = solve_quadratic(a, b, c)?;
                // The point lies on two circles' worth of `t`; the smaller root in
                // range is the one a reader sees, and a root outside `[0, 1]` is
                // only used when `/Extend` says the gradient may spill.
                if (0.0..=1.0).contains(&low) {
                    low
                } else if (0.0..=1.0).contains(&high) {
                    high
                } else if extend[0] && high < 0.0 {
                    0.0
                } else if extend[1] && low > 1.0 {
                    1.0
                } else {
                    return None;
                }
            }
            // A mesh shading has no parameter to evaluate: `paint` rasterises
            // its triangles instead of sampling this function.
            Kind::Mesh { .. } => return None,
        };
        let function = match &self.kind {
            Kind::Axial { function, .. } | Kind::Radial { function, .. } => function,
            Kind::Function { .. } | Kind::Mesh { .. } => return None,
        };
        function.eval_into(&[t], out);
        Some(self.color(out))
    }

    /// The shading's `/Matrix`, mapping shading space to default space.
    pub(crate) fn matrix(&self) -> Matrix {
        self.matrix
    }
    /// The same shading with its matrix replaced by the full shading-to-device
    /// product, which is what `paint` needs to sample through.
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
        match &self.space {
            Space::Gray => 1,
            Space::Rgb => 3,
            Space::Cmyk => 4,
            Space::Lab { .. } => 3,
            #[cfg(feature = "icc")]
            Space::Icc(profile) => profile.components(),
            Space::Separation { .. } | Space::DeviceN { .. } => 1,
        }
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
    if let Kind::Mesh { mesh, function } = &shading.kind {
        // A mesh paints by triangles, not by per-pixel sampling: the decoded
        // mesh is mapped straight into device space.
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
    // Every device pixel is a candidate: a shading may extend past any box the
    // operator names, and the clip decides where it lands.
    let Some(inverse) = shading.matrix().invert() else {
        return;
    };
    let mut colours = Vec::new();
    for y in 0..canvas.height() {
        let row = mask.row(y);
        let Some(first) = row.iter().position(|&coverage| coverage > 0) else {
            continue;
        };
        let last = row
            .iter()
            .rposition(|&coverage| coverage > 0)
            .unwrap_or(first);
        for (x, &coverage_byte) in row.iter().enumerate().take(last + 1).skip(first) {
            if coverage_byte == 0 {
                continue;
            }
            let coverage = f64::from(coverage_byte) / 255.0;
            let pixel_x = u32::try_from(x).unwrap_or(0);
            #[allow(clippy::cast_precision_loss)]
            let point = (f64::from(pixel_x) + 0.5, f64::from(y) + 0.5);
            // Device space back into shading space for the sample.
            let local = inverse.apply(crate::geom::Point::new(point.0, point.1));
            let Some(colour) = shading.colour_at(local.x, local.y, &mut colours) else {
                continue;
            };
            canvas.blend_with(pixel_x, y, colour, alpha * coverage, mode);
        }
    }
}

/// Resolve a colour space object, including the array forms a shading may use.
pub(crate) fn parse_space(document: &Document, object: &Object) -> Result<Space> {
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
            // The family decides the shape of the array, so it is read *before*
            // any of the entries are interpreted: `[/ICCBased stream]` has no
            // alternate and no function at all, and treating every array as a
            // tint space is what made a page whose fill space is ICCBased paint
            // black — `9721 (10.9.5)`'s array sub-forms do not share a layout.
            match family.as_slice() {
                b"ICCBased" => return icc_based(document, &items),
                b"Lab" => return lab_space(document, &items),
                b"Separation" | b"DeviceN" => {}
                _ => {
                    return Err(Error::Unsupported {
                        what: "an array colour space other than ICCBased, Lab, Separation or DeviceN",
                    });
                }
            }
            // `[/Separation /Spot /DeviceCMYK fn]` and
            // `[/DeviceN [/A /B] /DeviceCMYK fn]`: the alternate space is the
            // third entry in both, and the function is the last.
            let alternate_at = 2;
            let Some(alternate) = items.get(alternate_at) else {
                return Err(Error::malformed(
                    "a colour space array without an alternate",
                ));
            };
            let alternate = Box::new(parse_space(document, alternate)?);
            let Some(tint_object) = items.last() else {
                return Err(Error::malformed("a colour space array without a function"));
            };
            let tint = Function::parse(document, tint_object)?;
            match family.as_slice() {
                b"Separation" => Ok(Space::Separation { alternate, tint }),
                b"DeviceN" => Ok(Space::DeviceN { alternate, tint }),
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

/// Parse `[ /Lab << /WhitePoint [...] /Range [...] >> ]` (8.6.5.5).
fn lab_space(document: &Document, items: &[Object]) -> Result<Space> {
    let Some(Object::Dictionary(dict)) = items.get(1) else {
        return Err(Error::malformed("a /Lab space without its dictionary"));
    };
    let array = |key: &[u8]| -> Option<Vec<f64>> {
        let value = match dict.get(key) {
            Some(Object::Reference(id)) => document.get_object(*id).ok()?,
            Some(other) => other.clone(),
            None => return None,
        };
        let Object::Array(items) = value else {
            return None;
        };
        Some(items.iter().filter_map(Object::as_real).collect())
    };
    let white = match array(b"WhitePoint") {
        Some(values) if values.len() >= 3 => [values[0], values[1], values[2]],
        _ => [0.9642, 1.0, 0.8249],
    };
    let range = match array(b"Range") {
        Some(values) if values.len() >= 4 => [values[0], values[1], values[2], values[3]],
        _ => [-100.0, 100.0, -100.0, 100.0],
    };
    Ok(Space::Lab { white, range })
}

/// CIE L*a*b* to sRGB (8.6.5.5): L is 0–100, a and b are clamped to `/Range`;
/// the XYZ result is adapted from the dictionary white to D65 with the Bradford
/// matrix and then sent through the sRGB transfer function.
fn lab_color(values: &[f64], white: [f64; 3], range: [f64; 4]) -> Color {
    let l = values.first().copied().unwrap_or(0.0).clamp(0.0, 100.0);
    let a = values
        .get(1)
        .copied()
        .unwrap_or(0.0)
        .clamp(range[0].min(range[1]), range[0].max(range[1]));
    let b = values
        .get(2)
        .copied()
        .unwrap_or(0.0)
        .clamp(range[2].min(range[3]), range[2].max(range[3]));
    let fy = (l + 16.0) / 116.0;
    let fx = fy + a / 500.0;
    let fz = fy - b / 200.0;
    let inv = |t: f64| {
        let cube = t * t * t;
        if cube > 0.008_856 {
            cube
        } else {
            (t - 16.0 / 116.0) / 7.787
        }
    };
    let xyz = [inv(fx) * white[0], inv(fy) * white[1], inv(fz) * white[2]];
    // Bradford cone-response adaptation from the Lab white point to D65.
    const BRADFORD: [[f64; 3]; 3] = [
        [0.8951, 0.2664, -0.1614],
        [-0.7502, 1.7135, 0.0367],
        [0.0389, -0.0685, 1.0296],
    ];
    const BRADFORD_INV: [[f64; 3]; 3] = [
        [0.986_992_929, -0.147_054_380, 0.159_962_654],
        [0.432_305_464, 0.518_360_269, 0.049_291_267],
        [-0.008_528_713, 0.040_042_755, 0.968_486_068],
    ];
    let apply = |matrix: &[[f64; 3]; 3], v: [f64; 3]| {
        [
            matrix[0][0] * v[0] + matrix[0][1] * v[1] + matrix[0][2] * v[2],
            matrix[1][0] * v[0] + matrix[1][1] * v[1] + matrix[1][2] * v[2],
            matrix[2][0] * v[0] + matrix[2][1] * v[1] + matrix[2][2] * v[2],
        ]
    };
    const D65: [f64; 3] = [0.950_47, 1.0, 1.088_83];
    let src_cone = apply(&BRADFORD, white);
    let dst_cone = apply(&BRADFORD, D65);
    let cone = apply(&BRADFORD, xyz);
    let adapted_cone = [
        cone[0] * dst_cone[0] / src_cone[0],
        cone[1] * dst_cone[1] / src_cone[1],
        cone[2] * dst_cone[2] / src_cone[2],
    ];
    let adapted = apply(&BRADFORD_INV, adapted_cone);
    // sRGB (D65) linear, then companding.
    let red = 3.240_454_2 * adapted[0] - 1.537_138_5 * adapted[1] - 0.498_531_4 * adapted[2];
    let green = -0.969_266 * adapted[0] + 1.876_010_8 * adapted[1] + 0.041_556 * adapted[2];
    let blue = 0.055_643_4 * adapted[0] - 0.204_025_9 * adapted[1] + 1.057_225_2 * adapted[2];
    let encode = |linear: f64| {
        let linear = linear.clamp(0.0, 1.0);
        if linear <= 0.003_130_8 {
            12.92 * linear
        } else {
            1.055 * linear.powf(1.0 / 2.4) - 0.055
        }
    };
    Color::rgb(encode(red), encode(green), encode(blue))
}

/// How many components an `/ICCBased` profile declares, and the space that means.
///
/// `/N` is the authority for the sample count (`8.6.5.5`), and the profile's own
/// numbers are what a reader without colour management can honour: 1, 3 and 4 map
/// onto Gray, RGB and CMYK. When `/N` is something else the array's `/Alternate`
/// is the writer's fallback, and it is used instead of guessing.
pub(crate) fn icc_components(document: &Document, items: &[Object]) -> Result<Space> {
    let Some(Object::Reference(id)) = items.get(1) else {
        return Err(Error::malformed("an /ICCBased space without a stream"));
    };
    // The profile is a *stream*: its `/N` lives in the stream's dictionary, which
    // `Object::as_dict` does not expose.
    let profile = document.stream(*id)?;
    match profile.dict().get(b"N").and_then(Object::as_integer) {
        Some(1) => Ok(Space::Gray),
        Some(3) => Ok(Space::Rgb),
        Some(4) => Ok(Space::Cmyk),
        _ => match profile.dict().get(b"Alternate") {
            Some(alternate) => parse_space(document, alternate),
            None => Err(Error::Unsupported {
                what: "an /ICCBased colour space of a component count it cannot name",
            }),
        },
    }
}

fn icc_based(document: &Document, items: &[Object]) -> Result<Space> {
    // With colour management on, the profile is parsed and carried: the samples
    // are managed through `moxcms` instead of read by component count. A stream
    // that does not parse falls back to the count mapping, so a broken profile
    // degrades to today's behaviour instead of failing the page.
    #[cfg(feature = "icc")]
    if let Some(profile) = crate::icc::parse(document, items, intent_of(document, items))? {
        return Ok(Space::Icc(std::rc::Rc::new(profile)));
    }
    icc_components(document, items)
}

/// The `/Intent` an `/ICCBased` array states (`8.6.5.8`): the profile stream's
/// dictionary carries it when the writer puts one there. Absent or invalid
/// defaults to Perceptual.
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

/// A colour in `space` from `values` (tints for `/Separation` and `/DeviceN`).
pub(crate) fn color_in(space: &Space, values: &[f64]) -> Color {
    let at = |index: usize| values.get(index).copied().unwrap_or(0.0).clamp(0.0, 1.0);
    match space {
        Space::Gray => Color::rgb(at(0), at(0), at(0)),
        Space::Rgb => Color::rgb(at(0), at(1), at(2)),
        Space::Cmyk => Color::from_cmyk(at(0), at(1), at(2), at(3)),
        Space::Lab { white, range } => lab_color(values, *white, *range),
        #[cfg(feature = "icc")]
        Space::Icc(profile) => profile.color(values),
        Space::Separation { alternate, tint } => color_in(alternate, &tint.eval(&[at(0)])),
        Space::DeviceN { alternate, tint } => color_in(alternate, &tint.eval(values)),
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

fn matrix_operand(items: &[Object]) -> Option<Matrix> {
    if items.len() < 6 {
        return None;
    }
    let value = |index: usize| items.get(index).and_then(Object::as_real).unwrap_or(0.0);
    Some(Matrix::new(
        value(0),
        value(1),
        value(2),
        value(3),
        value(4),
        value(5),
    ))
}

#[cfg(test)]
mod tests {
    use super::{Color, color_in, parse_space};
    use pdf2::{Document, Object};

    fn corpus(name: &str) -> Document {
        let full = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
        let bytes = std::fs::read(format!("{full}/corpus/tier-a/{name}")).expect("corpus");
        Document::open(bytes).expect("open")
    }

    #[test]
    fn a_separation_reaches_its_alternate_space_through_the_tint() {
        // Object 13 of the corpus page is `[/Separation /Spot /DeviceCMYK fn]`,
        // whose tint function runs to `[0.1 0.9 0.8 0.05]` at full ink.
        let document = corpus("function_based_shading_cmyk.pdf");
        let space = parse_space(&document, &Object::Reference(pdf2::ObjectId::new(13, 0)))
            .expect("separation space");
        let none = color_in(&space, &[0.0]).to_bytes();
        let full = color_in(&space, &[1.0]).to_bytes();
        assert_eq!(none, [255, 255, 255], "no ink is white");
        assert_eq!(full, Color::from_cmyk(0.1, 0.9, 0.8, 0.05).to_bytes());
        let half = color_in(&space, &[0.5]).to_bytes();
        assert_ne!(half, none);
        assert_ne!(half, full);
    }

    #[test]
    fn a_devicen_space_feeds_its_function_every_tint() {
        // `[/DeviceN [/A /B] /DeviceCMYK fn]` with one input per colourant.
        let document = corpus("function_based_shading_cmyk.pdf");
        let space = parse_space(
            &document,
            &Object::Array(vec![
                Object::name("DeviceN"),
                Object::Array(vec![Object::name("A"), Object::name("B")]),
                Object::name("DeviceCMYK"),
                Object::Reference(pdf2::ObjectId::new(12, 0)),
            ]),
        )
        .expect("devicen space");
        // Object 12 is `C0 [0 0 0 0] → C1 [0.1 0.9 0.8 0.05]` over one input.
        assert_eq!(
            color_in(&space, &[1.0, 0.0]).to_bytes(),
            Color::from_cmyk(0.1, 0.9, 0.8, 0.05).to_bytes()
        );
    }
}

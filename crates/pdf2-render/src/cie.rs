//! CIE-based colour conversion shared by paints, shadings and images.
//!
//! `/CalGray` (`8.6.5.3`) and `/CalRGB` (`8.6.5.4`) define colours in CIE 1931
//! XYZ against a declared white point. The canvas is sRGB (D65), so each space
//! is converted to XYZ, chromatically adapted to D65 with the Bradford matrix
//! and encoded with the sRGB transfer function. `L*a*b*` in [`crate::shading`]
//! uses the same XYZ-to-sRGB half.

use crate::canvas::Color;
use pdf2::{Dictionary, Document, Object};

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
const D65: [f64; 3] = [0.950_47, 1.0, 1.088_83];

fn apply(matrix: &[[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    [
        matrix[0][0] * v[0] + matrix[0][1] * v[1] + matrix[0][2] * v[2],
        matrix[1][0] * v[0] + matrix[1][1] * v[1] + matrix[1][2] * v[2],
        matrix[2][0] * v[0] + matrix[2][1] * v[1] + matrix[2][2] * v[2],
    ]
}

/// Convert a CIE XYZ colour under `white` to sRGB, adapting to D65.
pub(crate) fn xyz_to_srgb(xyz: [f64; 3], white: [f64; 3]) -> Color {
    let src_cone = apply(&BRADFORD, white);
    let dst_cone = apply(&BRADFORD, D65);
    let cone = apply(&BRADFORD, xyz);
    let adapted_cone = [
        cone[0] * dst_cone[0] / src_cone[0],
        cone[1] * dst_cone[1] / src_cone[1],
        cone[2] * dst_cone[2] / src_cone[2],
    ];
    let adapted = apply(&BRADFORD_INV, adapted_cone);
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

/// The dictionary of a CIE space array `[ /Family <<…>> ]`.
fn space_dictionary(
    document: &Document,
    items: &[Object],
    what: &'static str,
) -> crate::Result<Dictionary> {
    let object = match items.get(1) {
        Some(Object::Reference(id)) => document.get_object(*id)?,
        Some(other) => other.clone(),
        None => return Err(crate::Error::malformed(what)),
    };
    match object {
        Object::Dictionary(dict) => Ok(dict),
        _ => Err(crate::Error::malformed(what)),
    }
}

fn number(document: &Document, dict: &Dictionary, key: &[u8]) -> Option<f64> {
    let value = match dict.get(key)? {
        Object::Reference(id) => document.get_object(*id).ok()?,
        other => other.clone(),
    };
    value.as_real()
}

fn array<const N: usize>(document: &Document, dict: &Dictionary, key: &[u8]) -> Option<[f64; N]> {
    let object = match dict.get(key)? {
        Object::Reference(id) => document.get_object(*id).ok()?,
        other => other.clone(),
    };
    let Object::Array(items) = object else {
        return None;
    };
    if items.len() < N {
        return None;
    }
    let mut out = [0.0; N];
    for (slot, item) in out.iter_mut().zip(&items) {
        *slot = item.as_real()?;
    }
    Some(out)
}

/// Parse `[ /Lab << /WhitePoint […] /Range […] >> ]` (`8.6.5.5`).
pub(crate) fn lab_space(
    document: &Document,
    items: &[Object],
) -> crate::Result<([f64; 3], [f64; 4])> {
    let dict = space_dictionary(document, items, "a /Lab space without its dictionary")?;
    let white = array::<3>(document, &dict, b"WhitePoint").unwrap_or([0.9642, 1.0, 0.8249]);
    let range = array::<4>(document, &dict, b"Range").unwrap_or([-100.0, 100.0, -100.0, 100.0]);
    Ok((white, range))
}

/// `/CalGray` (`8.6.5.3`): one component through a gamma curve against a white
/// point, in CIE XYZ.
#[derive(Debug, Clone)]
pub(crate) struct CalGray {
    white: [f64; 3],
    gamma: f64,
}

impl CalGray {
    /// Parse `[ /CalGray << /WhitePoint […] /Gamma g >> ]`.
    pub(crate) fn from_array(document: &Document, items: &[Object]) -> crate::Result<Self> {
        let dict = space_dictionary(document, items, "a /CalGray space without its dictionary")?;
        let white = array::<3>(document, &dict, b"WhitePoint").unwrap_or([0.9505, 1.0, 1.089]);
        let gamma = number(document, &dict, b"Gamma")
            .filter(|gamma| gamma.is_finite() && *gamma > 0.0)
            .unwrap_or(1.0);
        Ok(Self { white, gamma })
    }

    /// Convert one component (0..1) to sRGB.
    pub(crate) fn color(&self, values: &[f64]) -> Color {
        let a = values.first().copied().unwrap_or(0.0).clamp(0.0, 1.0);
        let linear = a.powf(self.gamma);
        xyz_to_srgb(
            [
                self.white[0] * linear,
                self.white[1] * linear,
                self.white[2] * linear,
            ],
            self.white,
        )
    }
}

/// `/CalRGB` (`8.6.5.4`): three gamma-decoded components through a matrix
/// whose columns are the XYZ primaries against a white point.
#[derive(Debug, Clone)]
pub(crate) struct CalRgb {
    white: [f64; 3],
    gamma: [f64; 3],
    matrix: [f64; 9],
}

impl CalRgb {
    /// Parse `[ /CalRGB << /WhitePoint […] /Gamma […] /Matrix […] >> ]`.
    pub(crate) fn from_array(document: &Document, items: &[Object]) -> crate::Result<Self> {
        let dict = space_dictionary(document, items, "a /CalRGB space without its dictionary")?;
        let white = array::<3>(document, &dict, b"WhitePoint").unwrap_or([0.9505, 1.0, 1.089]);
        let gamma = array::<3>(document, &dict, b"Gamma").unwrap_or([1.0, 1.0, 1.0]);
        let matrix = array::<9>(document, &dict, b"Matrix")
            .unwrap_or([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
        Ok(Self {
            white,
            gamma,
            matrix,
        })
    }

    /// Convert three components (0..1) to sRGB.
    pub(crate) fn color(&self, values: &[f64]) -> Color {
        let at = |index: usize| values.get(index).copied().unwrap_or(0.0).clamp(0.0, 1.0);
        let linear = [
            at(0).powf(self.gamma[0]),
            at(1).powf(self.gamma[1]),
            at(2).powf(self.gamma[2]),
        ];
        let m = &self.matrix;
        // Table 65 lays the matrix out as the XYZ triples of components A, B, C.
        let xyz = [
            m[0] * linear[0] + m[3] * linear[1] + m[6] * linear[2],
            m[1] * linear[0] + m[4] * linear[1] + m[7] * linear[2],
            m[2] * linear[0] + m[5] * linear[1] + m[8] * linear[2],
        ];
        xyz_to_srgb(xyz, self.white)
    }
}

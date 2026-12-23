//! Type 1 `/FontMatrix`: maps charstring glyph space to text space.
//!
//! Every Type 1 font in practice declares `[0.001 0 0 0.001 0 0]`, but the
//! matrix is part of the program and a font may state another (Type 1 Font
//! Format §5.2, ISO 32000-2 9.6.2). The parser reads the six numbers from the
//! program's clear-text dictionary and transforms outlines and advances.

use crate::geom::Point;

/// The default `[0.001 0 0 0.001 0 0]` matrix.
pub(crate) const DEFAULT: FontMatrix = FontMatrix {
    a: 0.001,
    b: 0.0,
    c: 0.0,
    d: 0.001,
    e: 0.0,
    f: 0.0,
};

/// A 2-D affine FontMatrix `[a b c d e f]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FontMatrix {
    pub(crate) a: f64,
    pub(crate) b: f64,
    pub(crate) c: f64,
    pub(crate) d: f64,
    pub(crate) e: f64,
    pub(crate) f: f64,
}

impl FontMatrix {
    /// Read `/FontMatrix [a b c d e f]` from a Type 1 program's clear text.
    pub(crate) fn parse(program: &[u8]) -> Option<Self> {
        let at = program
            .windows(b"/FontMatrix".len())
            .position(|window| window == b"/FontMatrix")?
            + b"/FontMatrix".len();
        let rest = program.get(at..)?;
        let open = rest.iter().position(|byte| !byte.is_ascii_whitespace())?;
        if rest.get(open) != Some(&b'[') {
            return None;
        }
        let mut numbers = [0.0_f64; 6];
        let mut count = 0;
        let mut index = open + 1;
        while count < 6 {
            while rest.get(index).is_some_and(u8::is_ascii_whitespace) {
                index += 1;
            }
            let start = index;
            while rest
                .get(index)
                .is_some_and(|byte| !byte.is_ascii_whitespace() && *byte != b']')
            {
                index += 1;
            }
            let token = core::str::from_utf8(rest.get(start..index)?).ok()?;
            let value = token
                .parse::<f64>()
                .ok()
                .filter(|value| value.is_finite())?;
            numbers[count] = value;
            count += 1;
            if rest.get(index) == Some(&b']') {
                break;
            }
        }
        if count != 6 {
            return None;
        }
        if numbers.iter().any(|value| !value.is_finite()) {
            return None;
        }
        Some(Self {
            a: numbers[0],
            b: numbers[1],
            c: numbers[2],
            d: numbers[3],
            e: numbers[4],
            f: numbers[5],
        })
    }

    /// Whether this is the usual thousandths matrix, kept on the exact
    /// division path so default fonts rasterise bit-identically.
    fn is_default(self) -> bool {
        self == DEFAULT
    }

    /// A charstring point in text-space em units.
    pub(crate) fn point(self, x: f64, y: f64) -> Point {
        if self.is_default() {
            return Point::new(x / 1000.0, y / 1000.0);
        }
        Point::new(
            self.a * x + self.c * y + self.e,
            self.b * x + self.d * y + self.f,
        )
    }

    /// A displacement in glyph space (for `seac` accent offsets), without the
    /// matrix translation.
    pub(crate) fn displacement(self, x: f64, y: f64) -> Point {
        Point::new(self.a * x + self.c * y, self.b * x + self.d * y)
    }

    /// A horizontal charstring advance in text-space em units.
    pub(crate) fn advance(self, width: f64) -> f64 {
        if self.is_default() {
            width / 1000.0
        } else {
            width * self.a
        }
    }
}

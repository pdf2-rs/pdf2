//! Colour, border and path content builders for reader-side annotation defaults.

use std::fmt::Write as _;

/// A DeviceGray, DeviceRGB or DeviceCMYK annotation colour.
#[derive(Clone, Copy)]
pub(super) struct Colour {
    components: [f64; 4],
    len: usize,
}

impl Colour {
    pub(super) fn new(components: &[f64]) -> Option<Self> {
        if !matches!(components.len(), 1 | 3 | 4)
            || components.iter().any(|value| !value.is_finite())
        {
            return None;
        }
        let mut values = [0.0; 4];
        for (slot, value) in values.iter_mut().zip(components) {
            *slot = value.clamp(0.0, 1.0);
        }
        Some(Self {
            components: values,
            len: components.len(),
        })
    }

    pub(super) fn black() -> Self {
        Self::new(&[0.0]).expect("one finite component")
    }

    fn gray(value: f64) -> Self {
        Self::new(&[value]).expect("one finite component")
    }

    pub(super) fn scaled(self, factor: f64) -> Self {
        let mut scaled = [0.0; 4];
        for (slot, value) in scaled.iter_mut().zip(&self.components[..self.len]) {
            *slot = value * factor;
        }
        Self::new(&scaled[..self.len]).expect("scaling finite colour components")
    }

    /// Format this colour for a fill (`false`) or stroke (`true`) operator.
    pub(super) fn paint(self, stroke: bool) -> String {
        let operator = match (self.len, stroke) {
            (1, false) => "g",
            (1, true) => "G",
            (3, false) => "rg",
            (3, true) => "RG",
            (4, false) => "k",
            (4, true) => "K",
            _ => unreachable!("colour constructor checks the component count"),
        };
        let mut out = String::new();
        for component in &self.components[..self.len] {
            let _ = write!(out, "{component} ");
        }
        out.push_str(operator);
        out
    }
}

/// Resolved `/BS` and `/Border` values used by stroked default appearances.
pub(super) struct Style {
    pub(super) width: f64,
    pub(super) dashes: Vec<f64>,
    pub(super) style: u8,
    pub(super) radii: (f64, f64),
}

impl Style {
    fn dash_operator(&self) -> String {
        if self.style != b'D' || self.dashes.is_empty() {
            return String::new();
        }
        let mut out = String::from("[");
        for dash in &self.dashes {
            let _ = write!(out, "{dash} ");
        }
        out.push_str("] 0 d\n");
        out
    }
}

pub(super) type Point2 = (f64, f64);

/// Append a page-space path translated into the local form box.
pub(super) fn path(out: &mut String, points: &[Point2], origin: Point2, close: bool) {
    for (index, point) in points.iter().enumerate() {
        let operator = if index == 0 { "m" } else { "l" };
        let _ = writeln!(
            out,
            "{} {} {operator}",
            point.0 - origin.0,
            point.1 - origin.1
        );
    }
    if close {
        out.push_str("h\n");
    }
}

/// The existing Square/Line solid-stroke geometry, plus fills, dashes, rounded
/// corners, ellipses and deterministic beveled/inset double edges.
pub(super) fn shape(
    ellipse: bool,
    rect: pdf2::Rect,
    stroke: Colour,
    fill: Option<Colour>,
    style: &Style,
) -> String {
    let mut out = String::from("q\n");
    if let Some(fill) = fill {
        let _ = writeln!(out, "{}", fill.paint(false));
    }
    if style.width > 0.0 {
        stroke_style(&mut out, stroke, style, false);
    }
    let inset = if style.width < rect.width().min(rect.height()) {
        style.width / 2.0
    } else {
        0.0
    };
    shape_path(&mut out, ellipse, rect, inset, style.radii);
    match (fill.is_some(), style.width > 0.0) {
        (true, true) => out.push_str("B\n"),
        (true, false) => out.push_str("f\n"),
        (false, true) => out.push_str("S\n"),
        (false, false) => {}
    }
    if style.width > 0.0 && matches!(style.style, b'B' | b'I') {
        let inner_inset = inset + style.width;
        if inner_inset * 2.0 < rect.width().min(rect.height()) {
            let edge = if style.style == b'B' {
                Colour::gray(1.0)
            } else {
                Colour::gray(0.0)
            };
            let _ = writeln!(out, "{}", edge.paint(true));
            let _ = writeln!(out, "{} w", (style.width / 3.0).max(0.25));
            out.push_str("[] 0 d\n");
            let radii = (
                (style.radii.0 - style.width).max(0.0),
                (style.radii.1 - style.width).max(0.0),
            );
            shape_path(&mut out, ellipse, rect, inner_inset, radii);
            out.push_str("S\n");
        }
    }
    out.push_str("Q\n");
    out
}

fn stroke_style(out: &mut String, colour: Colour, style: &Style, round: bool) {
    let _ = writeln!(out, "{}", colour.paint(true));
    let _ = writeln!(out, "{} w", style.width);
    out.push_str(&style.dash_operator());
    if round {
        out.push_str("1 J\n1 j\n");
    }
}

fn shape_path(out: &mut String, ellipse: bool, rect: pdf2::Rect, inset: f64, radii: (f64, f64)) {
    let width = (rect.width() - 2.0 * inset).max(0.01);
    let height = (rect.height() - 2.0 * inset).max(0.01);
    if ellipse {
        ellipse_path(
            out,
            rect.width() * 0.5,
            rect.height() * 0.5,
            (rect.width() * 0.5 - inset).max(0.01),
            (rect.height() * 0.5 - inset).max(0.01),
        );
        out.push_str("h\n");
    } else if radii.0 > 0.0 && radii.1 > 0.0 {
        rounded_rect_path(out, inset, inset, width, height, radii);
        out.push_str("h\n");
    } else {
        let _ = writeln!(out, "{inset} {inset} {width} {height} re");
    }
}

fn ellipse_path(out: &mut String, cx: f64, cy: f64, rx: f64, ry: f64) {
    let k = 0.552_284_749_830_793_6;
    let _ = writeln!(out, "{} {cy} m", cx - rx);
    for (c1, c2, end) in [
        (
            (cx - rx, cy + k * ry),
            (cx - k * rx, cy + ry),
            (cx, cy + ry),
        ),
        (
            (cx + k * rx, cy + ry),
            (cx + rx, cy + k * ry),
            (cx + rx, cy),
        ),
        (
            (cx + rx, cy - k * ry),
            (cx + k * rx, cy - ry),
            (cx, cy - ry),
        ),
        (
            (cx - k * rx, cy - ry),
            (cx - rx, cy - k * ry),
            (cx - rx, cy),
        ),
    ] {
        curve(out, c1, c2, end);
    }
}

fn rounded_rect_path(out: &mut String, x: f64, y: f64, width: f64, height: f64, radii: (f64, f64)) {
    let rx = radii.0.min(width * 0.5);
    let ry = radii.1.min(height * 0.5);
    let k = 0.552_284_749_830_793_6;
    let _ = writeln!(out, "{} {y} m", x + rx);
    let _ = writeln!(out, "{} {y} l", x + width - rx);
    curve(
        out,
        (x + width - rx + k * rx, y),
        (x + width, y + ry - k * ry),
        (x + width, y + ry),
    );
    let _ = writeln!(out, "{} {} l", x + width, y + height - ry);
    curve(
        out,
        (x + width, y + height - ry + k * ry),
        (x + width - rx + k * rx, y + height),
        (x + width - rx, y + height),
    );
    let _ = writeln!(out, "{} {} l", x + rx, y + height);
    curve(
        out,
        (x + rx - k * rx, y + height),
        (x, y + height - ry + k * ry),
        (x, y + height - ry),
    );
    let _ = writeln!(out, "{x} {} l", y + ry);
    curve(out, (x, y + ry - k * ry), (x + rx - k * rx, y), (x + rx, y));
}

fn curve(out: &mut String, c1: Point2, c2: Point2, end: Point2) {
    let _ = writeln!(
        out,
        "{} {} {} {} {} {} c",
        c1.0, c1.1, c2.0, c2.1, end.0, end.1
    );
}

pub(super) fn line(
    rect: pdf2::Rect,
    coordinates: [f64; 4],
    colour: Colour,
    style: &Style,
) -> String {
    let [x0, y0, x1, y1] = coordinates;
    let mut out = String::from("q\n");
    stroke_style(&mut out, colour, style, true);
    path(&mut out, &[(x0, y0), (x1, y1)], (rect.x0, rect.y0), false);
    out.push_str("S\nQ\n");
    out
}

pub(super) fn vertices(
    rect: pdf2::Rect,
    points: &[Point2],
    closed: bool,
    stroke: Colour,
    fill: Option<Colour>,
    style: &Style,
) -> String {
    let mut out = String::from("q\n");
    if let Some(fill) = fill {
        let _ = writeln!(out, "{}", fill.paint(false));
        path(&mut out, points, (rect.x0, rect.y0), closed);
        out.push_str("f\n");
    }
    if style.width > 0.0 {
        stroke_style(&mut out, stroke, style, true);
        path(&mut out, points, (rect.x0, rect.y0), closed);
        out.push_str("S\n");
    }
    out.push_str("Q\n");
    out
}

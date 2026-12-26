//! Markup quads and note, attachment and caret icon content builders.

use super::default_content::{Colour, Point2, path};
use std::fmt::Write as _;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum MarkupKind {
    Highlight,
    Underline,
    StrikeOut,
    Squiggly,
}

/// Quad points in PDF's top-left, top-right, bottom-left, bottom-right order.
pub(super) type Quad = [Point2; 4];

fn add(a: Point2, b: Point2) -> Point2 {
    (a.0 + b.0, a.1 + b.1)
}

fn sub(a: Point2, b: Point2) -> Point2 {
    (a.0 - b.0, a.1 - b.1)
}

fn mul(a: Point2, factor: f64) -> Point2 {
    (a.0 * factor, a.1 * factor)
}

fn mix(a: Point2, b: Point2, t: f64) -> Point2 {
    add(a, mul(sub(b, a), t))
}

fn length(a: Point2) -> f64 {
    (a.0 * a.0 + a.1 * a.1).sqrt()
}

/// Markup geometry follows each quad rather than merely filling `/Rect`.
pub(super) fn markup(kind: MarkupKind, rect: pdf2::Rect, quads: &[Quad], colour: Colour) -> String {
    let mut out = String::from("q\n");
    if kind == MarkupKind::Highlight {
        let _ = writeln!(out, "/GS0 gs\n{}", colour.paint(false));
        for quad in quads {
            path(
                &mut out,
                &[quad[0], quad[1], quad[3], quad[2]],
                (rect.x0, rect.y0),
                true,
            );
            out.push_str("f\n");
        }
        out.push_str("Q\n");
        return out;
    }
    for quad in quads {
        let left = sub(quad[0], quad[2]);
        let right = sub(quad[1], quad[3]);
        let height = (length(left) + length(right)) * 0.5;
        let average = mul(add(left, right), 0.5);
        let average_length = length(average);
        if height <= 0.0 || average_length <= 0.0 {
            continue;
        }
        let up = mul(average, 1.0 / average_length);
        let thickness = (height * 0.08)
            .clamp(0.75, 4.0)
            .min((height * 0.5).max(0.1));
        let baseline = (thickness * 0.5).min(height * 0.1);
        let fraction = if kind == MarkupKind::StrikeOut {
            0.5
        } else {
            baseline / height
        };
        let start = add(quad[2], mul(left, fraction));
        let end = add(quad[3], mul(right, fraction));
        let _ = writeln!(out, "{}\n{thickness} w", colour.paint(true));
        if kind == MarkupKind::Squiggly {
            squiggly(&mut out, rect, start, end, up, height);
        } else {
            path(&mut out, &[start, end], (rect.x0, rect.y0), false);
        }
        out.push_str("S\n");
    }
    out.push_str("Q\n");
    out
}

fn squiggly(
    out: &mut String,
    rect: pdf2::Rect,
    start: Point2,
    end: Point2,
    up: Point2,
    height: f64,
) {
    let amplitude = (height * 0.08).clamp(0.5, 2.5);
    // Clamp the float before the integer cast: a huge but finite quad made the
    // cast saturate to usize::MAX and the following `+ 1` panic in debug builds.
    let segments = ((length(sub(end, start)) / 4.0).clamp(1.0, 511.0) as usize + 1).clamp(2, 512);
    path(out, &[start], (rect.x0, rect.y0), false);
    for segment in 1..=segments {
        let mut point = mix(start, end, segment as f64 / segments as f64);
        if segment % 2 == 1 {
            point = add(point, mul(up, amplitude));
        }
        let _ = writeln!(out, "{} {} l", point.0 - rect.x0, point.1 - rect.y0);
    }
}

pub(super) fn rect_quad(rect: pdf2::Rect) -> Quad {
    [
        (rect.x0, rect.y1),
        (rect.x1, rect.y1),
        (rect.x0, rect.y0),
        (rect.x1, rect.y0),
    ]
}

pub(super) fn note(rect: pdf2::Rect, colour: Colour) -> String {
    let (width, height) = (rect.width(), rect.height());
    let fold = width.min(height) * 0.25;
    let mut out = String::from("q\n");
    let _ = writeln!(out, "{}", colour.paint(false));
    path(
        &mut out,
        &[
            (0.0, 0.0),
            (width, 0.0),
            (width, height - fold),
            (width - fold, height),
            (0.0, height),
        ],
        (0.0, 0.0),
        true,
    );
    out.push_str("f\n");
    let _ = writeln!(out, "{}", colour.scaled(0.65).paint(false));
    path(
        &mut out,
        &[
            (width, height - fold),
            (width - fold, height - fold),
            (width - fold, height),
        ],
        (0.0, 0.0),
        true,
    );
    out.push_str("f\nQ\n");
    out
}

pub(super) fn attachment(rect: pdf2::Rect, colour: Colour) -> String {
    let (width, height) = (rect.width(), rect.height());
    let fold = width.min(height) * 0.28;
    let dark = colour.scaled(0.7);
    let mut out = String::from("q\n");
    let _ = writeln!(out, "{}", colour.paint(false));
    path(
        &mut out,
        &[
            (0.0, 0.0),
            (width, 0.0),
            (width, height - fold),
            (width - fold, height),
            (0.0, height),
        ],
        (0.0, 0.0),
        true,
    );
    out.push_str("f\n");
    let _ = writeln!(out, "{}", dark.paint(false));
    path(
        &mut out,
        &[
            (width, height - fold),
            (width - fold, height - fold),
            (width - fold, height),
        ],
        (0.0, 0.0),
        true,
    );
    out.push_str("f\n");
    let _ = writeln!(
        out,
        "{}\n{} w",
        dark.paint(true),
        (height * 0.05).clamp(0.5, 2.0)
    );
    let inset = width * 0.15;
    for step in 0..3 {
        let y = height * (0.62 - 0.16 * f64::from(step));
        if y <= fold * 0.5 {
            break;
        }
        path(
            &mut out,
            &[(inset, y), (width - inset, y)],
            (0.0, 0.0),
            false,
        );
        out.push_str("S\n");
    }
    out.push_str("Q\n");
    out
}

pub(super) fn caret(rect: pdf2::Rect, colour: Colour) -> String {
    let stroke = 1.5_f64
        .min(rect.width().min(rect.height()) * 0.25)
        .max(0.25);
    let margin = rect.width().min(rect.height()) * 0.2;
    let mut out = String::from("q\n");
    let _ = writeln!(out, "{}\n{stroke} w", colour.paint(true));
    path(
        &mut out,
        &[
            (margin, margin),
            (rect.width() * 0.5, rect.height() - margin),
            (rect.width() - margin, margin),
        ],
        (0.0, 0.0),
        false,
    );
    out.push_str("S\nQ\n");
    out
}

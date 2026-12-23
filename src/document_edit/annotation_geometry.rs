//! Authoring `/Ink`, `/Polygon` and `/Polyline` annotations with generated
//! appearances (§12.5.6.13, §12.5.6.14, §12.5.6.15).

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::fmt::Write as _;

use crate::document_edit::annotation_author::{
    base_annotation, color_array, validate_color, validate_rect, validate_width,
};
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page::Rect;

/// Ceiling on points in one authored path annotation, matching the reader.
const MAX_POINTS: usize = 4096;

fn check_points(points: &[(f64, f64)]) -> Result<()> {
    if points.iter().any(|(x, y)| !x.is_finite() || !y.is_finite()) {
        return Err(Error::malformed("annotation coordinates must be finite"));
    }
    Ok(())
}

fn bounds(points: impl Iterator<Item = (f64, f64)>, pad: f64) -> Result<Rect> {
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for (x, y) in points {
        if !x.is_finite() || !y.is_finite() {
            return Err(Error::malformed("annotation coordinates must be finite"));
        }
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
    }
    validate_rect(Rect::new(
        min_x - pad,
        min_y - pad,
        max_x + pad,
        max_y + pad,
    ))
}

fn local(point: (f64, f64), rect: Rect) -> (f64, f64) {
    (point.0 - rect.x0, point.1 - rect.y0)
}

fn move_to(out: &mut String, point: (f64, f64), first: bool) {
    let operator = if first { 'm' } else { 'l' };
    let _ = writeln!(out, "{:.4} {:.4} {operator}", point.0, point.1);
}

fn set_path(out: &mut String, points: &[(f64, f64)], rect: Rect) {
    for (index, point) in points.iter().enumerate() {
        move_to(out, local(*point, rect), index == 0);
    }
}

fn stroke_style(out: &mut String, color: [f64; 3], width: f64) {
    let _ = writeln!(
        out,
        "{:.4} {:.4} {:.4} RG\n{:.4} w\n1 J\n1 j",
        color[0], color[1], color[2], width
    );
}

fn fill_style(out: &mut String, color: [f64; 3]) {
    let _ = writeln!(out, "{:.4} {:.4} {:.4} rg", color[0], color[1], color[2]);
}

fn border_dictionary(width: f64) -> Dictionary {
    let mut bs = Dictionary::new();
    bs.insert("W", Object::Real(width));
    bs.insert("S", Object::name("S"));
    bs
}

fn border_entry(width: f64) -> Object {
    Object::Array(vec![
        Object::Integer(0),
        Object::Integer(0),
        Object::Real(width),
    ])
}

impl MutableDocument {
    /// Add an `/Ink` annotation drawing one or more freehand strokes.
    ///
    /// Every stroke must hold at least two points; there may be at most 4096
    /// points in total. The annotation rectangle is the padded bounding box of
    /// the strokes, and the generated appearance draws each stroke in `color`
    /// at line width `width`.
    pub fn add_ink_annotation(
        &mut self,
        index: usize,
        strokes: &[Vec<(f64, f64)>],
        color: [f64; 3],
        width: f64,
    ) -> Result<ObjectId> {
        validate_color(color)?;
        validate_width(width)?;
        if strokes.is_empty() {
            return Err(Error::malformed(
                "an ink annotation needs at least one stroke",
            ));
        }
        let mut total = 0_usize;
        for stroke in strokes {
            if stroke.len() < 2 {
                return Err(Error::malformed("an ink stroke needs at least two points"));
            }
            check_points(stroke)?;
            total += stroke.len();
        }
        if total > MAX_POINTS {
            return Err(Error::TooMany {
                what: "annotation points",
                limit: MAX_POINTS,
            });
        }
        let pad = width.max(1.0);
        let rect = bounds(strokes.iter().flatten().copied(), pad)?;
        let mut annot = base_annotation("Ink", rect, color, None)?;
        let ink_list = strokes
            .iter()
            .map(|stroke| {
                let mut items = Vec::with_capacity(stroke.len() * 2);
                for (x, y) in stroke {
                    items.push(Object::Real(*x));
                    items.push(Object::Real(*y));
                }
                Object::Array(items)
            })
            .collect();
        annot.insert("InkList", Object::Array(ink_list));
        annot.insert("Border", border_entry(width));
        annot.insert("BS", Object::Dictionary(border_dictionary(width)));
        let mut content = String::from("q\n");
        stroke_style(&mut content, color, width);
        for stroke in strokes {
            set_path(&mut content, stroke, rect);
            content.push_str("S\n");
        }
        content.push_str("Q\n");
        self.form_annotation(
            index,
            annot,
            rect.width(),
            rect.height(),
            content.into_bytes(),
            Dictionary::new(),
        )
    }

    /// Add a closed `/Polygon` annotation over `vertices`.
    ///
    /// At least three points are required (at most 4096). `stroke` and `fill`
    /// are optional independently except that at least one must be given;
    /// `width` is the stroke width and is validated even when stroking is off.
    /// The generated appearance closes and fills the path when `fill` is set.
    pub fn add_polygon_annotation(
        &mut self,
        index: usize,
        vertices: &[(f64, f64)],
        stroke: Option<[f64; 3]>,
        fill: Option<[f64; 3]>,
        width: f64,
    ) -> Result<ObjectId> {
        if stroke.is_none() && fill.is_none() {
            return Err(Error::malformed(
                "a polygon annotation needs a stroke or a fill colour",
            ));
        }
        if vertices.len() < 3 {
            return Err(Error::malformed("a polygon needs at least three vertices"));
        }
        if vertices.len() > MAX_POINTS {
            return Err(Error::TooMany {
                what: "annotation points",
                limit: MAX_POINTS,
            });
        }
        check_points(vertices)?;
        if let Some(color) = stroke {
            validate_color(color)?;
        }
        if let Some(color) = fill {
            validate_color(color)?;
        }
        validate_width(width)?;
        let pad = width.max(1.0);
        let rect = bounds(vertices.iter().copied(), pad)?;
        let anchor = stroke.or(fill).unwrap_or([0.0; 3]);
        let mut annot = base_annotation("Polygon", rect, anchor, None)?;
        let mut items = Vec::with_capacity(vertices.len() * 2);
        for (x, y) in vertices {
            items.push(Object::Real(*x));
            items.push(Object::Real(*y));
        }
        annot.insert("Vertices", Object::Array(items));
        if let Some(fill_color) = fill {
            annot.insert("IC", color_array(fill_color));
        }
        annot.insert("Border", border_entry(width));
        annot.insert("BS", Object::Dictionary(border_dictionary(width)));
        let mut content = String::from("q\n");
        if let Some(fill_color) = fill {
            fill_style(&mut content, fill_color);
            set_path(&mut content, vertices, rect);
            content.push_str("h f\n");
        }
        if let Some(stroke_color) = stroke {
            stroke_style(&mut content, stroke_color, width);
            set_path(&mut content, vertices, rect);
            content.push_str("h S\n");
        }
        content.push_str("Q\n");
        self.form_annotation(
            index,
            annot,
            rect.width(),
            rect.height(),
            content.into_bytes(),
            Dictionary::new(),
        )
    }

    /// Add an open `/Polyline` annotation through `vertices`.
    ///
    /// At least two points are required (at most 4096); the generated
    /// appearance draws the open path in `color` at line width `width`.
    pub fn add_polyline_annotation(
        &mut self,
        index: usize,
        vertices: &[(f64, f64)],
        color: [f64; 3],
        width: f64,
    ) -> Result<ObjectId> {
        if vertices.len() < 2 {
            return Err(Error::malformed("a polyline needs at least two vertices"));
        }
        if vertices.len() > MAX_POINTS {
            return Err(Error::TooMany {
                what: "annotation points",
                limit: MAX_POINTS,
            });
        }
        check_points(vertices)?;
        validate_color(color)?;
        validate_width(width)?;
        let pad = width.max(1.0);
        let rect = bounds(vertices.iter().copied(), pad)?;
        let mut annot = base_annotation("Polyline", rect, color, None)?;
        let mut items = Vec::with_capacity(vertices.len() * 2);
        for (x, y) in vertices {
            items.push(Object::Real(*x));
            items.push(Object::Real(*y));
        }
        annot.insert("Vertices", Object::Array(items));
        annot.insert("Border", border_entry(width));
        annot.insert("BS", Object::Dictionary(border_dictionary(width)));
        let mut content = String::from("q\n");
        stroke_style(&mut content, color, width);
        set_path(&mut content, vertices, rect);
        content.push_str("S\nQ\n");
        self.form_annotation(
            index,
            annot,
            rect.width(),
            rect.height(),
            content.into_bytes(),
            Dictionary::new(),
        )
    }
}

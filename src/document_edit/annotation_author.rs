//! Authoring page markup, text and shape annotations with generated appearances.

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use crate::document_edit::annotation_appearance::{
    MarkupKind, form_stream, free_text_appearance, line_appearance, markup_appearance,
    note_appearance, shape_appearance,
};
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, PdfString};
use crate::page::Rect;

/// Ceiling on annotation entries one page may hold, matching the reader.
const MAX_PAGE_ANNOTATIONS: usize = 4096;

pub(super) fn validate_color(color: [f64; 3]) -> Result<()> {
    if color
        .iter()
        .any(|component| !component.is_finite() || !(0.0..=1.0).contains(component))
    {
        return Err(Error::malformed(
            "annotation colour components must be in 0..=1",
        ));
    }
    Ok(())
}

pub(super) fn validate_rect(rect: Rect) -> Result<Rect> {
    if ![rect.x0, rect.y0, rect.x1, rect.y1]
        .iter()
        .all(|value| value.is_finite())
    {
        return Err(Error::malformed("annotation coordinates must be finite"));
    }
    let rect = Rect::new(rect.x0, rect.y0, rect.x1, rect.y1);
    if !rect.width().is_finite()
        || !rect.height().is_finite()
        || rect.width() <= 0.0
        || rect.height() <= 0.0
    {
        return Err(Error::malformed(
            "annotation rectangle must have finite dimensions and positive width and height",
        ));
    }
    Ok(rect)
}

pub(super) fn validate_width(width: f64) -> Result<()> {
    if !width.is_finite() || width <= 0.0 {
        return Err(Error::malformed("annotation stroke width must be positive"));
    }
    Ok(())
}

fn rect_array(rect: Rect) -> Object {
    Object::Array(vec![
        Object::Real(rect.x0),
        Object::Real(rect.y0),
        Object::Real(rect.x1),
        Object::Real(rect.y1),
    ])
}

pub(super) fn color_array(color: [f64; 3]) -> Object {
    Object::Array(vec![
        Object::Real(color[0]),
        Object::Real(color[1]),
        Object::Real(color[2]),
    ])
}

fn contents_object(text: &str) -> Result<Object> {
    crate::caps::check_text(text)?;
    let mut string = PdfString::literal(Vec::new());
    string.set_text_value(text);
    Ok(Object::String(string))
}

pub(super) fn base_annotation(
    subtype: &str,
    rect: Rect,
    color: [f64; 3],
    contents: Option<&str>,
) -> Result<Dictionary> {
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("Annot"));
    dict.insert("Subtype", Object::name(subtype));
    dict.insert("Rect", rect_array(rect));
    dict.insert("C", color_array(color));
    dict.insert("F", Object::Integer(4));
    if let Some(text) = contents {
        dict.insert("Contents", contents_object(text)?);
    }
    Ok(dict)
}

impl MutableDocument {
    pub(super) fn form_annotation(
        &mut self,
        index: usize,
        mut annot: Dictionary,
        width: f64,
        height: f64,
        content: Vec<u8>,
        resources: Dictionary,
    ) -> Result<ObjectId> {
        let (page_id, mut page_dict) = self.editable_page(index)?;
        let mut items = self.page_annotations(&page_dict)?;
        if items.len() >= MAX_PAGE_ANNOTATIONS {
            return Err(Error::TooMany {
                what: "page annotation entries",
                limit: MAX_PAGE_ANNOTATIONS,
            });
        }
        let stream = form_stream(width, height, content, resources)?;
        let stream_id = self.try_add_object(Object::Stream(stream))?;
        let mut ap = Dictionary::new();
        ap.insert("N", Object::Reference(stream_id));
        annot.insert("AP", Object::Dictionary(ap));
        let annot_id = self.try_add_object(Object::Dictionary(annot))?;
        items.push(Object::Reference(annot_id));
        page_dict.insert("Annots", Object::Array(items));
        self.set_object(page_id, Object::Dictionary(page_dict));
        Ok(annot_id)
    }

    fn add_markup(
        &mut self,
        index: usize,
        rect: Rect,
        color: [f64; 3],
        contents: Option<&str>,
        subtype: &str,
        kind: MarkupKind,
    ) -> Result<ObjectId> {
        let rect = validate_rect(rect)?;
        validate_color(color)?;
        let mut annot = base_annotation(subtype, rect, color, contents)?;
        let (x0, y0, x1, y1) = (rect.x0, rect.y0, rect.x1, rect.y1);
        annot.insert(
            "QuadPoints",
            Object::Array(vec![
                Object::Real(x0),
                Object::Real(y1),
                Object::Real(x1),
                Object::Real(y1),
                Object::Real(x0),
                Object::Real(y0),
                Object::Real(x1),
                Object::Real(y0),
            ]),
        );
        let (content, resources) = markup_appearance(kind, rect.width(), rect.height(), color);
        self.form_annotation(
            index,
            annot,
            rect.width(),
            rect.height(),
            content,
            resources,
        )
    }

    /// Add a `/Highlight` markup annotation over `rect`.
    pub fn add_highlight_annotation(
        &mut self,
        index: usize,
        rect: Rect,
        color: [f64; 3],
        contents: Option<&str>,
    ) -> Result<ObjectId> {
        self.add_markup(
            index,
            rect,
            color,
            contents,
            "Highlight",
            MarkupKind::Highlight,
        )
    }

    /// Add an `/Underline` markup annotation under `rect`.
    pub fn add_underline_annotation(
        &mut self,
        index: usize,
        rect: Rect,
        color: [f64; 3],
        contents: Option<&str>,
    ) -> Result<ObjectId> {
        self.add_markup(
            index,
            rect,
            color,
            contents,
            "Underline",
            MarkupKind::Underline,
        )
    }

    /// Add a `/StrikeOut` markup annotation across `rect`.
    pub fn add_strikeout_annotation(
        &mut self,
        index: usize,
        rect: Rect,
        color: [f64; 3],
        contents: Option<&str>,
    ) -> Result<ObjectId> {
        self.add_markup(
            index,
            rect,
            color,
            contents,
            "StrikeOut",
            MarkupKind::StrikeOut,
        )
    }

    /// Add a `/Squiggly` markup annotation under `rect` with a wavy appearance.
    pub fn add_squiggly_annotation(
        &mut self,
        index: usize,
        rect: Rect,
        color: [f64; 3],
        contents: Option<&str>,
    ) -> Result<ObjectId> {
        self.add_markup(
            index,
            rect,
            color,
            contents,
            "Squiggly",
            MarkupKind::Squiggly,
        )
    }

    /// Add a sticky-note `/Text` annotation with a drawn note icon.
    pub fn add_text_annotation(
        &mut self,
        index: usize,
        rect: Rect,
        contents: &str,
        color: [f64; 3],
    ) -> Result<ObjectId> {
        let rect = validate_rect(rect)?;
        validate_color(color)?;
        let mut annot = base_annotation("Text", rect, color, Some(contents))?;
        annot.insert("Name", Object::name("Note"));
        let content = note_appearance(rect.width(), rect.height(), color);
        self.form_annotation(
            index,
            annot,
            rect.width(),
            rect.height(),
            content,
            Dictionary::new(),
        )
    }

    /// Add a `/FreeText` annotation whose appearance draws `contents` in
    /// standard Helvetica (`/Helv`) at `font_size`.
    pub fn add_free_text_annotation(
        &mut self,
        index: usize,
        rect: Rect,
        contents: &str,
        font_size: f64,
        color: [f64; 3],
    ) -> Result<ObjectId> {
        let rect = validate_rect(rect)?;
        validate_color(color)?;
        if !font_size.is_finite() || font_size <= 0.0 {
            return Err(Error::malformed("annotation font size must be positive"));
        }
        let mut annot = base_annotation("FreeText", rect, color, Some(contents))?;
        let mut da = PdfString::literal(Vec::new());
        da.set_text_value(&format!(
            "/Helv {:.2} Tf {:.4} {:.4} {:.4} rg",
            font_size, color[0], color[1], color[2]
        ));
        annot.insert("DA", Object::String(da));
        annot.insert("Q", Object::Integer(0));
        let (content, resources) = free_text_appearance(
            self,
            rect.width(),
            rect.height(),
            contents,
            font_size,
            color,
        )?;
        self.form_annotation(
            index,
            annot,
            rect.width(),
            rect.height(),
            content,
            resources,
        )
    }

    fn add_shape(
        &mut self,
        index: usize,
        rect: Rect,
        stroke: [f64; 3],
        fill: Option<[f64; 3]>,
        width: f64,
        ellipse: bool,
    ) -> Result<ObjectId> {
        let rect = validate_rect(rect)?;
        validate_color(stroke)?;
        validate_width(width)?;
        if let Some(fill) = fill {
            validate_color(fill)?;
        }
        let subtype = if ellipse { "Circle" } else { "Square" };
        let mut annot = base_annotation(subtype, rect, stroke, Some(""))?;
        if let Some(fill) = fill {
            annot.insert("IC", color_array(fill));
        }
        annot.insert(
            "Border",
            Object::Array(vec![
                Object::Integer(0),
                Object::Integer(0),
                Object::Real(width),
            ]),
        );
        let mut bs = Dictionary::new();
        bs.insert("W", Object::Real(width));
        bs.insert("S", Object::name("S"));
        annot.insert("BS", Object::Dictionary(bs));
        let content = shape_appearance(ellipse, rect.width(), rect.height(), stroke, fill, width);
        self.form_annotation(
            index,
            annot,
            rect.width(),
            rect.height(),
            content,
            Dictionary::new(),
        )
    }

    /// Add a `/Square` annotation with an optional interior fill.
    pub fn add_square_annotation(
        &mut self,
        index: usize,
        rect: Rect,
        stroke: [f64; 3],
        fill: Option<[f64; 3]>,
        width: f64,
    ) -> Result<ObjectId> {
        self.add_shape(index, rect, stroke, fill, width, false)
    }

    /// Add a `/Circle` (ellipse) annotation with an optional interior fill.
    pub fn add_circle_annotation(
        &mut self,
        index: usize,
        rect: Rect,
        stroke: [f64; 3],
        fill: Option<[f64; 3]>,
        width: f64,
    ) -> Result<ObjectId> {
        self.add_shape(index, rect, stroke, fill, width, true)
    }

    /// Add a `/Line` annotation between two page-space points.
    ///
    /// The `/Rect` is the endpoint bounding box padded by the stroke width so
    /// horizontal, vertical and short strokes still have a non-empty
    /// appearance box and caps are not clipped.
    pub fn add_line_annotation(
        &mut self,
        index: usize,
        start: (f64, f64),
        end: (f64, f64),
        color: [f64; 3],
        width: f64,
    ) -> Result<ObjectId> {
        if ![start.0, start.1, end.0, end.1]
            .iter()
            .all(|value| value.is_finite())
        {
            return Err(Error::malformed("annotation coordinates must be finite"));
        }
        validate_color(color)?;
        validate_width(width)?;
        if start == end {
            return Err(Error::malformed("line annotation endpoints must differ"));
        }
        let pad = width.max(1.0);
        let raw = Rect::new(
            start.0.min(end.0) - pad,
            start.1.min(end.1) - pad,
            start.0.max(end.0) + pad,
            start.1.max(end.1) + pad,
        );
        let rect = validate_rect(raw)?;
        let mut annot = base_annotation("Line", rect, color, Some(""))?;
        annot.insert(
            "L",
            Object::Array(vec![
                Object::Real(start.0),
                Object::Real(start.1),
                Object::Real(end.0),
                Object::Real(end.1),
            ]),
        );
        annot.insert(
            "Border",
            Object::Array(vec![
                Object::Integer(0),
                Object::Integer(0),
                Object::Real(width),
            ]),
        );
        let mut bs = Dictionary::new();
        bs.insert("W", Object::Real(width));
        bs.insert("S", Object::name("S"));
        annot.insert("BS", Object::Dictionary(bs));
        let content = line_appearance(
            start.0 - rect.x0,
            start.1 - rect.y0,
            end.0 - rect.x0,
            end.1 - rect.y0,
            color,
            width,
        );
        self.form_annotation(
            index,
            annot,
            rect.width(),
            rect.height(),
            content,
            Dictionary::new(),
        )
    }
}

//! Pure annotation dictionaries and generated appearances shared by
//! [`DocumentBuilder`](crate::DocumentBuilder) new-document authoring and
//! [`MutableDocument`](crate::MutableDocument) editing.

use alloc::vec;
use alloc::vec::Vec;

pub(crate) use super::annotation_appearance::MarkupKind;
use super::annotation_appearance::{markup_appearance, shape_appearance};
use crate::DestinationView;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, PdfString, Stream};
use crate::page::Rect;

/// Ceiling on annotation entries one page may hold, matching the reader.
pub(crate) const MAX_PAGE_ANNOTATIONS: usize = 4096;

/// A generated normal appearance stream and the box it draws into.
pub(crate) struct Appearance {
    pub(crate) width: f64,
    pub(crate) height: f64,
    pub(crate) content: Vec<u8>,
    pub(crate) resources: Dictionary,
}

/// A validated annotation dictionary and its optional generated appearance.
pub(crate) struct BuiltAnnotation {
    pub(crate) dict: Dictionary,
    pub(crate) appearance: Option<Appearance>,
}

pub(crate) fn validate_color(color: [f64; 3]) -> Result<()> {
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

pub(crate) fn validate_rect(rect: Rect) -> Result<Rect> {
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

/// Normalise a link rectangle and refuse non-finite coordinates or extents
/// before an annotation object is added.
pub(crate) fn validated_link_rect(rect: Rect) -> Result<Rect> {
    if ![rect.x0, rect.y0, rect.x1, rect.y1]
        .iter()
        .all(|value| value.is_finite())
    {
        return Err(Error::malformed("annotation coordinates must be finite"));
    }
    let rect = Rect::new(rect.x0, rect.y0, rect.x1, rect.y1);
    if !rect.width().is_finite() || !rect.height().is_finite() {
        return Err(Error::malformed(
            "annotation rectangle dimensions must be finite",
        ));
    }
    Ok(rect)
}

pub(crate) fn validate_width(width: f64) -> Result<()> {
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

pub(crate) fn color_array(color: [f64; 3]) -> Object {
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

pub(crate) fn base_annotation(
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

/// Build a markup annotation (`Highlight`, `Underline`, `StrikeOut` or
/// `Squiggly`) with `/QuadPoints` and a generated appearance.
pub(crate) fn markup_annotation(
    rect: Rect,
    color: [f64; 3],
    contents: Option<&str>,
    subtype: &str,
    kind: MarkupKind,
) -> Result<BuiltAnnotation> {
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
    Ok(BuiltAnnotation {
        dict: annot,
        appearance: Some(Appearance {
            width: rect.width(),
            height: rect.height(),
            content,
            resources,
        }),
    })
}

/// Build a `/Square` or `/Circle` annotation with an optional interior fill
/// and a generated stroked (and optionally filled) appearance.
pub(crate) fn shape_annotation(
    rect: Rect,
    stroke: [f64; 3],
    fill: Option<[f64; 3]>,
    width: f64,
    ellipse: bool,
) -> Result<BuiltAnnotation> {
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
    Ok(BuiltAnnotation {
        dict: annot,
        appearance: Some(Appearance {
            width: rect.width(),
            height: rect.height(),
            content,
            resources: Dictionary::new(),
        }),
    })
}

fn link_base(rect: Rect) -> Dictionary {
    let mut annot = Dictionary::new();
    annot.insert("Type", Object::name("Annot"));
    annot.insert("Subtype", Object::name("Link"));
    annot.insert("Rect", rect_array(rect));
    annot.insert(
        "Border",
        Object::Array(vec![
            Object::Integer(0),
            Object::Integer(0),
            Object::Integer(0),
        ]),
    );
    annot
}

/// Build a `/Link` annotation with a `/URI` action.
pub(crate) fn uri_link_annotation(rect: Rect, uri: &str) -> Result<BuiltAnnotation> {
    crate::caps::check_text(uri)?;
    let rect = validated_link_rect(rect)?;
    let mut annot = link_base(rect);
    let mut action = Dictionary::new();
    action.insert("S", Object::name("URI"));
    let mut text = PdfString::literal(Vec::new());
    text.set_text_value(uri);
    action.insert("URI", Object::String(text));
    annot.insert("A", Object::Dictionary(action));
    Ok(BuiltAnnotation {
        dict: annot,
        appearance: None,
    })
}

/// Build a `/Link` annotation with an explicit destination page and view.
pub(crate) fn page_link_annotation(
    rect: Rect,
    page_id: ObjectId,
    view: &DestinationView,
) -> Result<BuiltAnnotation> {
    let destination = link_destination(page_id, view)?;
    let rect = validated_link_rect(rect)?;
    let mut annot = link_base(rect);
    annot.insert("Dest", destination);
    Ok(BuiltAnnotation {
        dict: annot,
        appearance: None,
    })
}

/// Build the `/Dest` array `[page_ref, <view>...]` for a GoTo link.
fn link_destination(page_id: ObjectId, view: &DestinationView) -> Result<Object> {
    let mut items = vec![Object::Reference(page_id)];
    match view {
        DestinationView::Fit => items.push(Object::name("Fit")),
        DestinationView::FitHorizontally(top) => {
            items.push(Object::name("FitH"));
            items.push(destination_number(*top)?);
        }
        DestinationView::FitVertically(left) => {
            items.push(Object::name("FitV"));
            items.push(destination_number(*left)?);
        }
        DestinationView::FitRectangle(rect) => {
            items.push(Object::name("FitR"));
            for &value in rect {
                items.push(required_destination_number(value)?);
            }
        }
        DestinationView::Xyz { left, top, zoom } => {
            items.push(Object::name("XYZ"));
            items.push(destination_number(*left)?);
            items.push(destination_number(*top)?);
            items.push(destination_number(*zoom)?);
        }
    }
    Ok(Object::Array(items))
}

fn destination_number(value: Option<f64>) -> Result<Object> {
    match value {
        Some(value) => required_destination_number(value),
        None => Ok(Object::Null),
    }
}

fn required_destination_number(value: f64) -> Result<Object> {
    if !value.is_finite() {
        return Err(Error::malformed("a destination coordinate must be finite"));
    }
    Ok(Object::Real(value))
}

/// Build a Form XObject stream around `content`.
pub(crate) fn form_stream(
    width: f64,
    height: f64,
    content: Vec<u8>,
    resources: Dictionary,
) -> Result<Stream> {
    super::annotation_appearance::form_stream(width, height, content, resources)
}

//! Reader-side defaults for annotation dictionaries without a usable `/AP /N`.

use super::super::*;
use super::default_content as content;
use super::default_misc as misc;
use super::default_read::MAX_POINTS;
use misc::{MarkupKind, Quad};

const MAX_APPEARANCE_BYTES: usize = 1 << 20;

impl Walker<'_> {
    /// Synthesize a normal appearance only for subtypes whose standard
    /// dictionary entries determine a useful graphic. Explicit `/AP` handling
    /// remains in `draw_annotations`; excluded and text-bearing subtypes return
    /// `None` here and therefore remain unpainted.
    pub(super) fn default_appearance(
        &self,
        dict: &Dictionary,
        rect: pdf2::Rect,
    ) -> crate::Result<Option<pdf2::Stream>> {
        if ![rect.x0, rect.y0, rect.x1, rect.y1]
            .into_iter()
            .all(|value| value.is_finite())
        {
            return Ok(None);
        }
        let Some(value) = dict.get(b"Subtype") else {
            return Ok(None);
        };
        let subtype = resolve(self.document, Some(value))?;
        let Some(subtype) = subtype.as_name() else {
            return Ok(None);
        };
        match subtype {
            b"Square" => shape_default(self, dict, rect, false),
            b"Circle" => shape_default(self, dict, rect, true),
            b"Line" => line_default(self, dict, rect),
            b"Polygon" => vertices_default(self, dict, rect, true),
            b"PolyLine" | b"Polyline" => vertices_default(self, dict, rect, false),
            b"Ink" => ink_default(self, dict, rect),
            b"Highlight" => markup_default(self, dict, rect, MarkupKind::Highlight),
            b"Underline" => markup_default(self, dict, rect, MarkupKind::Underline),
            b"StrikeOut" => markup_default(self, dict, rect, MarkupKind::StrikeOut),
            b"Squiggly" => markup_default(self, dict, rect, MarkupKind::Squiggly),
            b"Text" => icon_default(self, dict, rect, b"Text"),
            b"FileAttachment" => icon_default(self, dict, rect, b"FileAttachment"),
            b"Caret" => icon_default(self, dict, rect, b"Caret"),
            _ => Ok(None),
        }
    }
}

fn shape_default(
    walker: &Walker<'_>,
    dict: &Dictionary,
    rect: pdf2::Rect,
    ellipse: bool,
) -> crate::Result<Option<pdf2::Stream>> {
    let Some(style) = walker.annotation_border(dict)? else {
        return Ok(None);
    };
    let Some(stroke) = walker.annotation_colour(dict, b"C")? else {
        return Ok(None);
    };
    let fill = walker.annotation_colour(dict, b"IC")?;
    if style.width == 0.0 && fill.is_none() {
        return Ok(None);
    }
    finish(
        rect,
        content::shape(ellipse, rect, stroke, fill, &style),
        false,
    )
}

fn line_default(
    walker: &Walker<'_>,
    dict: &Dictionary,
    rect: pdf2::Rect,
) -> crate::Result<Option<pdf2::Stream>> {
    let Some(style) = walker.annotation_border(dict)? else {
        return Ok(None);
    };
    if style.width == 0.0 {
        return Ok(None);
    }
    let Some(colour) = walker.annotation_colour(dict, b"C")? else {
        return Ok(None);
    };
    let Some(value) = dict.get(b"L") else {
        return Ok(None);
    };
    let mut budget = MAX_POINTS;
    let Some(points) = walker.annotation_points(value, &mut budget)? else {
        return Ok(None);
    };
    if points.len() < 2 {
        return Ok(None);
    }
    let coordinates = [points[0].0, points[0].1, points[1].0, points[1].1];
    finish(
        rect,
        content::line(rect, coordinates, colour, &style),
        false,
    )
}

fn vertices_default(
    walker: &Walker<'_>,
    dict: &Dictionary,
    rect: pdf2::Rect,
    closed: bool,
) -> crate::Result<Option<pdf2::Stream>> {
    let Some(style) = walker.annotation_border(dict)? else {
        return Ok(None);
    };
    let Some(stroke) = walker.annotation_colour(dict, b"C")? else {
        return Ok(None);
    };
    let fill = if closed {
        walker.annotation_colour(dict, b"IC")?
    } else {
        None
    };
    if style.width == 0.0 && fill.is_none() {
        return Ok(None);
    }
    let Some(value) = dict.get(b"Vertices") else {
        return Ok(None);
    };
    let mut budget = MAX_POINTS;
    let Some(points) = walker.annotation_points(value, &mut budget)? else {
        return Ok(None);
    };
    if points.len() < if closed { 3 } else { 2 } {
        return Ok(None);
    }
    finish(
        rect,
        content::vertices(rect, &points, closed, stroke, fill, &style),
        false,
    )
}

fn ink_default(
    walker: &Walker<'_>,
    dict: &Dictionary,
    rect: pdf2::Rect,
) -> crate::Result<Option<pdf2::Stream>> {
    let Some(style) = walker.annotation_border(dict)? else {
        return Ok(None);
    };
    if style.width == 0.0 {
        return Ok(None);
    }
    let Some(colour) = walker.annotation_colour(dict, b"C")? else {
        return Ok(None);
    };
    let Some(value) = dict.get(b"InkList") else {
        return Ok(None);
    };
    if let Object::Array(strokes) = value
        && strokes.len() > MAX_POINTS
    {
        return Err(Error::TooMany {
            what: "annotation points",
            limit: MAX_POINTS,
        });
    }
    let resolved = resolve(walker.document, Some(value))?;
    if matches!(resolved, Object::Null) {
        return Ok(None);
    }
    let Object::Array(strokes) = resolved else {
        return Ok(None);
    };
    if strokes.len() > MAX_POINTS {
        return Err(Error::TooMany {
            what: "annotation points",
            limit: MAX_POINTS,
        });
    }
    let mut budget = MAX_POINTS;
    let mut out = String::new();
    for stroke in &strokes {
        let Some(points) = walker.annotation_points(stroke, &mut budget)? else {
            return Ok(None);
        };
        if points.len() < 2 {
            return Ok(None);
        }
        out.push_str(&content::vertices(
            rect, &points, false, colour, None, &style,
        ));
    }
    finish(rect, out, false)
}

fn markup_default(
    walker: &Walker<'_>,
    dict: &Dictionary,
    rect: pdf2::Rect,
    kind: MarkupKind,
) -> crate::Result<Option<pdf2::Stream>> {
    let Some(colour) = walker.annotation_colour(dict, b"C")? else {
        return Ok(None);
    };
    let quads: Vec<Quad> = match dict.get(b"QuadPoints") {
        None => vec![misc::rect_quad(rect)],
        Some(value) => {
            let mut budget = MAX_POINTS;
            let Some(points) = walker.annotation_points(value, &mut budget)? else {
                return Ok(None);
            };
            if points.len() < 4 || !points.len().is_multiple_of(4) {
                return Ok(None);
            }
            points
                .as_chunks::<4>()
                .0
                .iter()
                .map(|quad| [quad[0], quad[1], quad[2], quad[3]])
                .collect()
        }
    };
    finish(
        rect,
        misc::markup(kind, rect, &quads, colour),
        kind == MarkupKind::Highlight,
    )
}

fn icon_default(
    walker: &Walker<'_>,
    dict: &Dictionary,
    rect: pdf2::Rect,
    subtype: &[u8],
) -> crate::Result<Option<pdf2::Stream>> {
    let Some(colour) = walker.annotation_colour(dict, b"C")? else {
        return Ok(None);
    };
    let out = match subtype {
        b"Text" => misc::note(rect, colour),
        b"FileAttachment" => misc::attachment(rect, colour),
        b"Caret" => misc::caret(rect, colour),
        _ => return Ok(None),
    };
    finish(rect, out, false)
}

/// Cap generated work and wrap it in the same local form used by Square/Line.
fn finish(
    rect: pdf2::Rect,
    content: String,
    highlight: bool,
) -> crate::Result<Option<pdf2::Stream>> {
    if content.is_empty() {
        return Ok(None);
    }
    if content.len() > MAX_APPEARANCE_BYTES {
        return Err(Error::TooMany {
            what: "annotation appearance bytes",
            limit: MAX_APPEARANCE_BYTES,
        });
    }
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("XObject"));
    dict.insert("Subtype", Object::name("Form"));
    dict.insert("FormType", Object::Integer(1));
    dict.insert(
        "BBox",
        Object::Array(vec![
            Object::Real(0.0),
            Object::Real(0.0),
            Object::Real(rect.width()),
            Object::Real(rect.height()),
        ]),
    );
    let mut resources = Dictionary::new();
    if highlight {
        let mut state = Dictionary::new();
        state.insert("ca", Object::Real(0.35));
        state.insert("CA", Object::Real(0.35));
        let mut states = Dictionary::new();
        states.insert("GS0", Object::Dictionary(state));
        resources.insert("ExtGState", Object::Dictionary(states));
    }
    dict.insert("Resources", Object::Dictionary(resources));
    dict.insert("Length", Object::Integer(content.len() as i64));
    Ok(Some(pdf2::Stream::new(dict, content.into_bytes())))
}

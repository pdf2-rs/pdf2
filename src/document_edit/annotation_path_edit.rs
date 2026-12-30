//! Authoring annotation `/Path` geometry (§12.5.6.9, §12.5.6.13).

use alloc::format;
use alloc::string::String;
use alloc::vec;

use crate::annotation_path::{AnnotationPathSegment, MAX_PATH_SEGMENTS, is_path_subtype};
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::Object;

fn check_point(x: f64, y: f64) -> Result<()> {
    if !x.is_finite() || !y.is_finite() {
        return Err(Error::malformed(
            "annotation path coordinates must be finite",
        ));
    }
    Ok(())
}

fn check_path(subtype: &str, path: &[AnnotationPathSegment]) -> Result<()> {
    if path.is_empty() {
        return Err(Error::malformed(
            "an annotation path needs at least one segment",
        ));
    }
    if !matches!(path[0], AnnotationPathSegment::Move(..)) {
        return Err(Error::malformed(
            "an annotation path must start with a move segment",
        ));
    }
    let mut points = 0_usize;
    let mut drawn = false;
    for segment in path {
        match *segment {
            AnnotationPathSegment::Move(x, y) => {
                check_point(x, y)?;
                points += 1;
            }
            AnnotationPathSegment::Line(x, y) => {
                check_point(x, y)?;
                points += 1;
                drawn = true;
            }
            AnnotationPathSegment::Curve(x1, y1, x2, y2, x3, y3) => {
                check_point(x1, y1)?;
                check_point(x2, y2)?;
                check_point(x3, y3)?;
                points += 3;
                drawn = true;
            }
        }
    }
    if !drawn {
        return Err(Error::malformed(
            "an annotation path needs at least one line or curve segment",
        ));
    }
    if subtype == "Polygon" {
        if points < 3 {
            return Err(Error::malformed(
                "a polygon path needs at least three points",
            ));
        }
    } else if points < 2 {
        return Err(Error::malformed(
            "an annotation path needs at least two points",
        ));
    }
    Ok(())
}

fn segment_object(segment: AnnotationPathSegment) -> Object {
    let numbers = match segment {
        AnnotationPathSegment::Move(x, y) => {
            vec![Object::Integer(0), Object::Real(x), Object::Real(y)]
        }
        AnnotationPathSegment::Line(x, y) => {
            vec![Object::Integer(1), Object::Real(x), Object::Real(y)]
        }
        AnnotationPathSegment::Curve(x1, y1, x2, y2, x3, y3) => vec![
            Object::Integer(2),
            Object::Real(x1),
            Object::Real(y1),
            Object::Real(x2),
            Object::Real(y2),
            Object::Real(x3),
            Object::Real(y3),
        ],
    };
    Object::Array(numbers)
}

fn path_object(path: &[AnnotationPathSegment]) -> Object {
    Object::Array(path.iter().copied().map(segment_object).collect())
}

fn target_subtype(edit: &MutableDocument, index: usize, annotation_index: usize) -> Result<String> {
    let (_, page_dict) = edit.editable_page(index)?;
    let items = edit.page_annotations(&page_dict)?;
    let Some(entry) = items.get(annotation_index) else {
        return Err(Error::malformed(
            "annotation index is past the last annotation",
        ));
    };
    let object = match entry {
        Object::Reference(id) => edit.get_object(*id)?,
        other => other.clone(),
    };
    let dict = object
        .as_dict()
        .ok_or_else(|| Error::malformed("annotation is not a dictionary"))?;
    let subtype = match super::shallow(edit, dict.get(b"Subtype"))? {
        Some(Object::Name(name)) => crate::caps::bytes(&name)?,
        _ => return Err(Error::malformed("annotation has no /Subtype name")),
    };
    if !is_path_subtype(&subtype) {
        return Err(Error::form(format!(
            "annotation subtype `{subtype}` has no /Path geometry"
        )));
    }
    Ok(subtype)
}

impl MutableDocument {
    /// Set or clear one annotation's `/Path` geometry (§12.5.6.9 Table 181,
    /// §12.5.6.13 Table 185).
    ///
    /// The annotation's `/Subtype` must be `Ink`, `Polygon` or `PolyLine`.
    /// The path must start with a move segment, contain at least one line or
    /// curve segment, use only finite coordinates, and hold no more than 4096
    /// segments; a `Polygon` path needs at least three points, while `Ink`
    /// and `PolyLine` paths need at least two. `None` removes `/Path`; other
    /// geometry entries such as `/InkList` and `/Vertices` are preserved.
    pub fn set_page_annotation_path(
        &mut self,
        index: usize,
        annotation_index: usize,
        path: Option<&[AnnotationPathSegment]>,
    ) -> Result<()> {
        let subtype = target_subtype(self, index, annotation_index)?;
        if let Some(path) = path {
            if path.len() > MAX_PATH_SEGMENTS {
                return Err(Error::TooMany {
                    what: "annotation path segments",
                    limit: MAX_PATH_SEGMENTS,
                });
            }
            check_path(&subtype, path)?;
        }
        self.update_annotation(index, annotation_index, |dict| match path {
            Some(path) => {
                dict.insert("Path", path_object(path));
            }
            None => {
                dict.remove(b"Path");
            }
        })
    }

    /// Remove one annotation's `/Path` entry, preserving its other geometry
    /// keys (§12.5.6.9, §12.5.6.13).
    pub fn clear_page_annotation_path(
        &mut self,
        index: usize,
        annotation_index: usize,
    ) -> Result<()> {
        self.set_page_annotation_path(index, annotation_index, None)
    }
}

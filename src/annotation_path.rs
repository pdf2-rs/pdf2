//! Annotation `/Path` geometry (§12.5.6.9 Table 181, §12.5.6.13 Table 185).
//!
//! PDF 2.0 lets `/Ink`, `/Polygon` and `/PolyLine` annotations carry a `/Path`
//! array of path segments as an alternative to `/InkList` or `/Vertices`. Each
//! segment is an array whose first entry is an integer operator (`0` move,
//! `1` line, `2` cubic curve) followed by its finite coordinates.

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

/// Most path segments one annotation's `/Path` may carry.
pub const MAX_PATH_SEGMENTS: usize = 4096;

/// Annotation subtypes that may carry `/Path` geometry.
const PATH_SUBTYPES: [&str; 4] = ["Ink", "Polygon", "PolyLine", "Polyline"];

/// One segment of an annotation's `/Path` array.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AnnotationPathSegment {
    /// Move the current point to `(x, y)` (operator `0`).
    Move(f64, f64),
    /// Draw a line to `(x, y)` (operator `1`).
    Line(f64, f64),
    /// Draw a cubic Bézier curve with two control points and an endpoint
    /// `(x1, y1, x2, y2, x3, y3)` (operator `2`).
    Curve(f64, f64, f64, f64, f64, f64),
}

/// One path-capable annotation's `/Path`, in `/Annots` order.
#[derive(Debug, Clone, PartialEq)]
pub struct AnnotationPathAnnotation {
    /// The annotation object id, when it is indirect.
    pub id: Option<ObjectId>,
    /// The `/Subtype` name.
    pub subtype: String,
    /// The `/Path` segments; empty when the entry is absent or null.
    pub path: Vec<AnnotationPathSegment>,
}

/// Whether an annotation subtype may carry `/Path` geometry.
pub(crate) fn is_path_subtype(subtype: &str) -> bool {
    PATH_SUBTYPES.contains(&subtype)
}

impl Document {
    fn path_number(&self, value: &Object) -> Result<f64> {
        let resolved = self.resolve_shallow(Some(value))?.unwrap_or(Object::Null);
        let number = match resolved {
            Object::Integer(value) => value as f64,
            Object::Real(value) if value.is_finite() => value,
            _ => {
                return Err(Error::malformed(
                    "annotation /Path entries must be finite numbers",
                ));
            }
        };
        if !number.is_finite() {
            return Err(Error::malformed(
                "annotation /Path entries must be finite numbers",
            ));
        }
        Ok(number)
    }

    fn path_segment(&self, value: &Object) -> Result<AnnotationPathSegment> {
        let resolved = self.resolve_shallow(Some(value))?.unwrap_or(Object::Null);
        let Object::Array(items) = resolved else {
            return Err(Error::malformed(
                "an annotation /Path segment must be an array",
            ));
        };
        let Some(first) = items.first() else {
            return Err(Error::malformed(
                "an annotation /Path segment must start with an operator",
            ));
        };
        let operator = match self.resolve_shallow(Some(first))?.unwrap_or(Object::Null) {
            Object::Integer(value) => value,
            Object::Real(value) if value.is_finite() && value % 1.0 == 0.0 => value as i64,
            _ => {
                return Err(Error::malformed(
                    "an annotation /Path operator must be 0, 1 or 2",
                ));
            }
        };
        let coordinates = match operator {
            0 | 1 => 2,
            2 => 6,
            _ => {
                return Err(Error::malformed(
                    "an annotation /Path operator must be 0, 1 or 2",
                ));
            }
        };
        if items.len() != coordinates + 1 {
            return Err(Error::malformed(
                "an annotation /Path segment has the wrong number of entries",
            ));
        }
        match operator {
            0 => Ok(AnnotationPathSegment::Move(
                self.path_number(&items[1])?,
                self.path_number(&items[2])?,
            )),
            1 => Ok(AnnotationPathSegment::Line(
                self.path_number(&items[1])?,
                self.path_number(&items[2])?,
            )),
            _ => Ok(AnnotationPathSegment::Curve(
                self.path_number(&items[1])?,
                self.path_number(&items[2])?,
                self.path_number(&items[3])?,
                self.path_number(&items[4])?,
                self.path_number(&items[5])?,
                self.path_number(&items[6])?,
            )),
        }
    }

    fn annotation_path(&self, dict: &Dictionary) -> Result<Vec<AnnotationPathSegment>> {
        let Some(value) = dict.get(b"Path") else {
            return Ok(Vec::new());
        };
        let items = match self.resolve_shallow(Some(value))? {
            None | Some(Object::Null) => return Ok(Vec::new()),
            Some(Object::Array(items)) => items,
            Some(_) => return Err(Error::malformed("an annotation /Path must be an array")),
        };
        if items.len() > MAX_PATH_SEGMENTS {
            return Err(Error::TooMany {
                what: "annotation path segments",
                limit: MAX_PATH_SEGMENTS,
            });
        }
        let mut path = Vec::with_capacity(items.len());
        for item in &items {
            path.push(self.path_segment(item)?);
        }
        Ok(path)
    }

    /// The `/Path` geometry of a page's `/Ink`, `/Polygon` and `/PolyLine`
    /// annotations, in `/Annots` order (§12.5.6.9, §12.5.6.13).
    ///
    /// An annotation whose `/Path` is absent or null contributes an empty
    /// path; annotations of other subtypes are skipped. Every segment must be
    /// an array holding operator `0` (move), `1` (line) or `2` (cubic curve)
    /// with its finite coordinates. More than 4096 segments is refused with
    /// [`Error::TooMany`], and malformed arrays, operators or coordinates are
    /// refused as malformed.
    pub fn page_annotation_paths(&self, index: usize) -> Result<Vec<AnnotationPathAnnotation>> {
        let mut out = Vec::new();
        for (id, dict) in self.annotation_dicts(index)? {
            if !is_path_subtype(dict.subtype()) {
                continue;
            }
            let path = self.annotation_path(&dict)?;
            out.push(AnnotationPathAnnotation {
                id,
                subtype: String::from(dict.subtype()),
                path,
            });
        }
        Ok(out)
    }
}

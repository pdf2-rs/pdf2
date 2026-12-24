//! Annotation `/QuadPoints` geometry authoring (§12.5.2 Table 164).

use alloc::vec::Vec;

use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::Object;

const MAX_QUAD_POINTS: usize = 4096;

impl MutableDocument {
    /// Set or clear one annotation's `/QuadPoints` quadrilateral coordinates
    /// (§12.5.2 Table 164).
    ///
    /// Each quad is four `(x, y)` corners, so the point count must be a
    /// non-empty multiple of four and every coordinate finite; `None` removes
    /// `/QuadPoints`. Validation happens before the overlay changes.
    pub fn set_page_annotation_quad_points(
        &mut self,
        index: usize,
        annotation_index: usize,
        points: Option<&[(f64, f64)]>,
    ) -> Result<()> {
        let values = match points {
            None => None,
            Some(points) => {
                if points.is_empty() {
                    return Err(Error::malformed(
                        "annotation /QuadPoints must hold at least one quad",
                    ));
                }
                if points.len() > MAX_QUAD_POINTS {
                    return Err(Error::TooMany {
                        what: "annotation /QuadPoints coordinates",
                        limit: MAX_QUAD_POINTS,
                    });
                }
                if !points.len().is_multiple_of(4) {
                    return Err(Error::malformed(
                        "annotation /QuadPoints must hold four corners per quad",
                    ));
                }
                let mut values = Vec::with_capacity(points.len() * 2);
                for &(x, y) in points {
                    if !x.is_finite() || !y.is_finite() {
                        return Err(Error::malformed(
                            "annotation /QuadPoints coordinates must be finite",
                        ));
                    }
                    values.push(Object::Real(x));
                    values.push(Object::Real(y));
                }
                Some(Object::Array(values))
            }
        };
        self.update_annotation(index, annotation_index, |dict| match &values {
            Some(values) => {
                dict.insert("QuadPoints", values.clone());
            }
            None => {
                dict.remove(b"QuadPoints");
            }
        })
    }
}

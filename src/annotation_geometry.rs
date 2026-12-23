//! Annotation path geometry read model (§12.5.6.13–§12.5.6.15).
//!
//! `/InkList` and `/Vertices` hold page-space coordinate arrays; the authoring
//! API writes them and this reader exposes them with the same bounded,
//! resolve-on-demand rules as the rest of the annotation model.

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};
use crate::page::Rect;

/// Most coordinate pairs one annotation may carry.
const MAX_POINTS: usize = 4096;

/// One annotation's path geometry, in page `/Annots` order.
#[derive(Debug, Clone, PartialEq)]
pub struct AnnotationGeometry {
    /// The annotation object id, when it is indirect.
    pub id: Option<ObjectId>,
    /// The `/Subtype` name.
    pub subtype: String,
    /// The annotation rectangle in page user space.
    pub rect: Rect,
    /// `/InkList` strokes as coordinate pairs; empty for non-ink annotations.
    pub ink_paths: Vec<Vec<(f64, f64)>>,
    /// `/Vertices` coordinate pairs; empty when absent.
    pub vertices: Vec<(f64, f64)>,
}

impl Document {
    fn geometry_numbers(&self, value: &Object, budget: &mut usize) -> Result<Vec<f64>> {
        let resolved = self.resolve_shallow(Some(value))?.unwrap_or(Object::Null);
        let Object::Array(items) = resolved else {
            return Err(Error::malformed("annotation geometry must be an array"));
        };
        if items.len() > *budget {
            return Err(Error::TooMany {
                what: "annotation points",
                limit: MAX_POINTS,
            });
        }
        *budget -= items.len();
        let mut numbers = Vec::with_capacity(items.len());
        for item in &items {
            let value = self.resolve_shallow(Some(item))?.unwrap_or(Object::Null);
            let number = match value {
                Object::Integer(value) => value as f64,
                Object::Real(value) if value.is_finite() => value,
                _ => {
                    return Err(Error::malformed(
                        "annotation geometry entries must be finite numbers",
                    ));
                }
            };
            if !number.is_finite() {
                return Err(Error::malformed(
                    "annotation geometry entries must be finite numbers",
                ));
            }
            numbers.push(number);
        }
        Ok(numbers)
    }

    fn geometry_pairs(&self, numbers: &[f64]) -> Result<Vec<(f64, f64)>> {
        if !numbers.len().is_multiple_of(2) {
            return Err(Error::malformed(
                "annotation geometry needs coordinate pairs",
            ));
        }
        Ok(numbers
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| (pair[0], pair[1]))
            .collect())
    }

    /// The path geometry of one page's annotations (§12.5), in `/Annots` order.
    ///
    /// `/InkList` strokes are returned in `ink_paths` and `/Vertices` in
    /// `vertices`; both are empty when the entry is absent. Malformed
    /// coordinate arrays are refused, and more than 4096 coordinate pairs per
    /// annotation is refused with [`Error::TooMany`].
    pub fn annotation_geometry(&self, page_index: usize) -> Result<Vec<AnnotationGeometry>> {
        let _ = self.page(page_index)?;
        let mut out = Vec::new();
        for (id, dict) in self.annotation_dicts(page_index)? {
            let Some(subtype) = dict.get(b"Subtype") else {
                continue;
            };
            let Some(subtype) = self.resolve_shallow(Some(subtype))? else {
                continue;
            };
            let Some(subtype_name) = subtype.as_name() else {
                continue;
            };
            let subtype = crate::caps::bytes(subtype_name)?;
            let Some(rect_value) = dict.get(b"Rect") else {
                continue;
            };
            let rect = crate::navigate::rect_from_array(self, rect_value)?;
            let mut budget = MAX_POINTS * 2;
            let mut ink_paths = Vec::new();
            if let Some(value) = dict.get(b"InkList") {
                let resolved;
                let value = if matches!(value, Object::Reference(_)) {
                    resolved = self.resolve_shallow(Some(value))?.unwrap_or(Object::Null);
                    &resolved
                } else {
                    value
                };
                let paths = match value {
                    // A null entry is equivalent to an absent one (7.3.9).
                    Object::Null => &[][..],
                    Object::Array(paths) => paths.as_slice(),
                    _ => return Err(Error::malformed("/InkList must be an array")),
                };
                if paths.len() > MAX_POINTS {
                    return Err(Error::TooMany {
                        what: "annotation points",
                        limit: MAX_POINTS,
                    });
                }
                for path in paths {
                    let numbers = self.geometry_numbers(path, &mut budget)?;
                    ink_paths.push(self.geometry_pairs(&numbers)?);
                }
            }
            let mut vertices = Vec::new();
            if let Some(value) = dict.get(b"Vertices") {
                let resolved;
                let value = if matches!(value, Object::Reference(_)) {
                    resolved = self.resolve_shallow(Some(value))?.unwrap_or(Object::Null);
                    &resolved
                } else {
                    value
                };
                if !matches!(value, Object::Null) {
                    let numbers = self.geometry_numbers(value, &mut budget)?;
                    vertices = self.geometry_pairs(&numbers)?;
                }
            }
            out.push(AnnotationGeometry {
                id,
                subtype,
                rect,
                ink_paths,
                vertices,
            });
        }
        Ok(out)
    }
}

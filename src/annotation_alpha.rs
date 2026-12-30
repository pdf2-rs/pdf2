//! Common annotation `/ca` non-stroking constant opacity (§12.5.2 Table 166).
//!
//! PDF 2.0 defines the annotation dictionary `/ca` entry as the non-stroking
//! constant opacity applied to an annotation's appearance. It is exposed
//! through a parallel [`AnnotationAlphaDetail`] type so the existing
//! [`AnnotationDetail`](crate::AnnotationDetail) keeps its shape.

use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

/// One annotation's `/ca` non-stroking constant opacity (§12.5.2 Table 166).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnnotationAlphaDetail {
    /// The annotation object id, when it is indirect.
    pub id: Option<ObjectId>,
    /// The `/ca` non-stroking constant opacity in `0..=1`; `1.0` when absent
    /// or null.
    pub alpha: f64,
}

impl Document {
    /// The `/ca` non-stroking constant opacities of page `index`'s
    /// annotations, in `/Annots` order (§12.5.2 Table 166).
    ///
    /// An annotation without `/ca`, or with an explicit `null`, contributes
    /// `1.0`. A present `/ca` must resolve to a finite number in `0..=1`;
    /// another type, a non-finite real and an out-of-range value are refused
    /// as malformed.
    pub fn page_annotation_alpha_details(
        &self,
        index: usize,
    ) -> Result<Vec<AnnotationAlphaDetail>> {
        let entries = self.annotation_dicts(index)?;
        let mut out = Vec::with_capacity(entries.len());
        for (id, dict) in entries {
            out.push(AnnotationAlphaDetail {
                id,
                alpha: self.annotation_alpha(&dict)?,
            });
        }
        Ok(out)
    }

    fn annotation_alpha(&self, dict: &Dictionary) -> Result<f64> {
        let Some(value) = dict.get(b"ca") else {
            return Ok(1.0);
        };
        let alpha = match self.resolve_shallow(Some(value))? {
            None | Some(Object::Null) => return Ok(1.0),
            Some(Object::Integer(value)) => value as f64,
            Some(Object::Real(value)) => value,
            Some(_) => return Err(Error::malformed("an annotation /ca must be a number")),
        };
        if !alpha.is_finite() {
            return Err(Error::malformed(
                "an annotation /ca must be a finite number",
            ));
        }
        if !(0.0..=1.0).contains(&alpha) {
            return Err(Error::malformed("an annotation /ca must be in 0..=1"));
        }
        Ok(alpha)
    }
}

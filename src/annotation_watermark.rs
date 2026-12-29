//! Watermark annotation details (§12.5.6.22, Tables 190–191).
//!
//! [`Document::watermark_annotations`] reads each `/Subtype /Watermark`
//! annotation's `/FixedPrint` dictionary and reports whether an `/AP`
//! appearance dictionary is present. Authoring lives in
//! [`MutableDocument::add_watermark_annotation`](crate::MutableDocument::add_watermark_annotation).

use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page::Rect;

/// Default `/FixedPrint /Matrix` when `/FixedPrint` or `/Matrix` is absent.
const IDENTITY_MATRIX: [f64; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// One `/Watermark` annotation's `/FixedPrint` entries and appearance presence
/// (§12.5.6.22, Tables 190–191).
#[derive(Debug, Clone, PartialEq)]
pub struct WatermarkAnnotation {
    /// The annotation object id, when it is indirect.
    pub id: Option<ObjectId>,
    /// The annotation rectangle in page user space.
    pub rect: Rect,
    /// `/FixedPrint /Matrix`, defaulting to the identity matrix
    /// `[1, 0, 0, 1, 0, 0]` when `/FixedPrint` or `/Matrix` is absent.
    pub matrix: [f64; 6],
    /// `/FixedPrint /H`, the horizontal translation in default user space
    /// units, defaulting to `0` when absent.
    pub horizontal: f64,
    /// `/FixedPrint /V`, the vertical translation in default user space
    /// units, defaulting to `0` when absent.
    pub vertical: f64,
    /// Whether the annotation carries an `/AP` appearance dictionary.
    pub has_appearance: bool,
}

/// Properties for [`MutableDocument::add_watermark_annotation`](crate::MutableDocument::add_watermark_annotation)
/// (§12.5.6.22, Tables 190–191).
#[derive(Debug, Clone, PartialEq)]
pub struct WatermarkProperties {
    /// `/FixedPrint /Matrix`, six finite numbers; defaults to the identity
    /// matrix.
    pub matrix: [f64; 6],
    /// `/FixedPrint /H` horizontal translation; defaults to `0`.
    pub horizontal: f64,
    /// `/FixedPrint /V` vertical translation; defaults to `0`.
    pub vertical: f64,
    /// `/CA` constant opacity in `0..=1`; defaults to `1`.
    pub opacity: f64,
}

impl Default for WatermarkProperties {
    fn default() -> Self {
        Self {
            matrix: IDENTITY_MATRIX,
            horizontal: 0.0,
            vertical: 0.0,
            opacity: 1.0,
        }
    }
}

impl Document {
    fn fixed_print_matrix(&self, dict: &Dictionary) -> Result<[f64; 6]> {
        const WHAT: &str = "a Watermark /FixedPrint /Matrix must hold six finite numbers";
        let Some(value) = dict.get(b"Matrix") else {
            return Ok(IDENTITY_MATRIX);
        };
        match self.resolve_shallow(Some(value))? {
            None | Some(Object::Null) => Ok(IDENTITY_MATRIX),
            Some(Object::Array(items)) => {
                if items.len() != 6 {
                    return Err(Error::malformed(WHAT));
                }
                let mut matrix = [0.0; 6];
                for (slot, item) in matrix.iter_mut().zip(&items) {
                    *slot = match self.resolve_shallow(Some(item))? {
                        Some(Object::Integer(number)) => number as f64,
                        Some(Object::Real(number)) if number.is_finite() => number,
                        _ => return Err(Error::malformed(WHAT)),
                    };
                }
                Ok(matrix)
            }
            _ => Err(Error::malformed(WHAT)),
        }
    }

    fn fixed_print_number(&self, dict: &Dictionary, key: &[u8], what: &'static str) -> Result<f64> {
        let Some(value) = dict.get(key) else {
            return Ok(0.0);
        };
        match self.resolve_shallow(Some(value))? {
            None | Some(Object::Null) => Ok(0.0),
            Some(Object::Integer(number)) => Ok(number as f64),
            Some(Object::Real(number)) if number.is_finite() => Ok(number),
            _ => Err(Error::malformed(what)),
        }
    }

    /// Read every `/Watermark` annotation on page `index`, in `/Annots` order.
    ///
    /// Non-`Watermark` annotations are skipped. Each entry carries the
    /// `/FixedPrint` dictionary's `/Matrix`, `/H` and `/V` (the identity matrix
    /// and `0` per Table 191 when absent or `null`) and whether `/AP` is
    /// present. A non-dictionary `/FixedPrint`, a `/Matrix` that is not six
    /// finite numbers, a non-numeric or non-finite `/H` or `/V`, and a
    /// non-dictionary `/AP` are refused as malformed.
    pub fn watermark_annotations(&self, index: usize) -> Result<Vec<WatermarkAnnotation>> {
        let mut out = Vec::new();
        for (id, dict) in self.annotation_dicts(index)? {
            let subtype = dict
                .get(b"Subtype")
                .and_then(|value| self.resolve_shallow(Some(value)).ok().flatten())
                .and_then(|value| value.as_name().map(|name| name.to_vec()))
                .unwrap_or_default();
            if subtype.as_slice() != b"Watermark" {
                continue;
            }
            let rect = match dict.get(b"Rect") {
                Some(value) => crate::navigate::rect_from_array(self, value)?,
                None => continue,
            };
            let (matrix, horizontal, vertical) = match dict.get(b"FixedPrint") {
                None => (IDENTITY_MATRIX, 0.0, 0.0),
                Some(value) => match self.resolve_shallow(Some(value))? {
                    None | Some(Object::Null) => (IDENTITY_MATRIX, 0.0, 0.0),
                    Some(Object::Dictionary(fixed)) => (
                        self.fixed_print_matrix(&fixed)?,
                        self.fixed_print_number(
                            &fixed,
                            b"H",
                            "a Watermark /FixedPrint /H must be a finite number",
                        )?,
                        self.fixed_print_number(
                            &fixed,
                            b"V",
                            "a Watermark /FixedPrint /V must be a finite number",
                        )?,
                    ),
                    _ => {
                        return Err(Error::malformed(
                            "a Watermark /FixedPrint must be a dictionary",
                        ));
                    }
                },
            };
            let has_appearance = match dict.get(b"AP") {
                None => false,
                Some(value) => match self.resolve_shallow(Some(value))? {
                    None | Some(Object::Null) => false,
                    Some(Object::Dictionary(_)) => true,
                    _ => {
                        return Err(Error::malformed(
                            "a Watermark annotation /AP must be a dictionary",
                        ));
                    }
                },
            };
            out.push(WatermarkAnnotation {
                id,
                rect,
                matrix,
                horizontal,
                vertical,
                has_appearance,
            });
        }
        Ok(out)
    }
}

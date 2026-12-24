//! Annotation appearance characteristics `/MK` reading (§12.5.2 Table 164).

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::Object;

/// One annotation's modelled `/MK` appearance characteristics (§12.5.2
/// Table 164): rotation, border colour, background colour and caption.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AnnotationAppearanceCharacteristics {
    /// `/MK /R`, rotation in degrees clockwise, a multiple of 90.
    pub rotation: Option<i64>,
    /// `/MK /BC`, border colour components (0, 1, 3 or 4, each in `0..=1`).
    pub border_color: Option<Vec<f64>>,
    /// `/MK /BG`, background colour components (0, 1, 3 or 4, each in `0..=1`).
    pub background_color: Option<Vec<f64>>,
    /// `/MK /CA`, the caption string.
    pub caption: Option<String>,
}

pub(crate) fn validate_color(color: &[f64]) -> Result<()> {
    if !matches!(color.len(), 0 | 1 | 3 | 4) {
        return Err(Error::malformed(
            "an annotation /MK colour needs 0, 1, 3 or 4 components",
        ));
    }
    for component in color {
        if !component.is_finite() || !(0.0..=1.0).contains(component) {
            return Err(Error::malformed(
                "annotation colour components must be in 0..=1",
            ));
        }
    }
    Ok(())
}

fn color_from_document(document: &Document, value: Option<&Object>) -> Result<Option<Vec<f64>>> {
    let Some(value) = value else {
        return Ok(None);
    };
    let resolved = document.resolve_shallow(Some(value))?;
    let Some(Object::Array(items)) = resolved else {
        return match resolved {
            None | Some(Object::Null) => Ok(None),
            _ => Err(Error::malformed(
                "an annotation /MK colour must be an array",
            )),
        };
    };
    let mut out = Vec::with_capacity(items.len());
    for item in &items {
        let resolved = document.resolve_shallow(Some(item))?;
        let component = resolved
            .as_ref()
            .and_then(Object::as_real)
            .ok_or_else(|| Error::malformed("an annotation /MK colour entry must be a number"))?;
        out.push(component);
    }
    validate_color(&out)?;
    Ok(Some(out))
}

impl Document {
    /// The `/MK` appearance characteristics of the page's annotations, `None`
    /// when an annotation has no `/MK` dictionary, in `/Annots` order.
    pub fn page_annotation_appearance_characteristics(
        &self,
        index: usize,
    ) -> Result<Vec<Option<AnnotationAppearanceCharacteristics>>> {
        let mut out = Vec::new();
        for (_, dict) in self.annotation_dicts(index)? {
            let Some(value) = dict.get(b"MK") else {
                out.push(None);
                continue;
            };
            let resolved = self.resolve_shallow(Some(value))?;
            let mk = match resolved {
                None | Some(Object::Null) => {
                    out.push(None);
                    continue;
                }
                Some(Object::Dictionary(mk)) => mk,
                _ => return Err(Error::malformed("annotation /MK must be a dictionary")),
            };
            let rotation = match mk.get(b"R") {
                None => None,
                Some(value) => match self.resolve_shallow(Some(value))? {
                    None | Some(Object::Null) => None,
                    Some(Object::Integer(angle)) => {
                        if !angle.rem_euclid(90).eq(&0) {
                            return Err(Error::malformed(
                                "annotation /MK /R must be a multiple of 90",
                            ));
                        }
                        Some(angle)
                    }
                    _ => {
                        return Err(Error::malformed("annotation /MK /R must be an integer"));
                    }
                },
            };
            let border_color = color_from_document(self, mk.get(b"BC"))?;
            let background_color = color_from_document(self, mk.get(b"BG"))?;
            let caption = match mk.get(b"CA") {
                None => None,
                Some(value) => match self.resolve_shallow(Some(value))? {
                    None | Some(Object::Null) => None,
                    Some(Object::String(text)) => Some(crate::caps::text(&text)?),
                    _ => {
                        return Err(Error::malformed("annotation /MK /CA must be a string"));
                    }
                },
            };
            out.push(Some(AnnotationAppearanceCharacteristics {
                rotation,
                border_color,
                background_color,
                caption,
            }));
        }
        Ok(out)
    }
}

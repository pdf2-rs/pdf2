//! Annotation blend mode, interior colour, border style and border effect
//! authoring (§12.5.2 Table 164, §12.5.3 Table 166, §12.5.4 Table 167,
//! §11.3.4).

use alloc::vec::Vec;

use super::authoring_text::name_object;
use crate::annotation_style::{
    AnnotationBorderEffect, AnnotationBorderStyle, BLEND_MODES, BORDER_EFFECT_STYLES, BORDER_STYLES,
};
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

const MAX_DASH_ENTRIES: usize = 4096;

fn validate_color(color: [f64; 3]) -> Result<()> {
    for component in color {
        if !component.is_finite() || !(0.0..=1.0).contains(&component) {
            return Err(Error::malformed(
                "annotation colour components must be in 0..=1",
            ));
        }
    }
    Ok(())
}

impl MutableDocument {
    /// Set or clear one annotation's `/BM` blend mode (§12.5.2 Table 164,
    /// §11.3.4).
    ///
    /// The mode must be one of the 16 standard blend mode names (`Normal`,
    /// `Multiply`, `Screen`, ... `Luminosity`); `None` removes `/BM`.
    pub fn set_page_annotation_blend_mode(
        &mut self,
        index: usize,
        annotation_index: usize,
        mode: Option<&str>,
    ) -> Result<()> {
        let object = match mode {
            Some(value) => {
                if !BLEND_MODES.contains(&value) {
                    return Err(Error::malformed("unknown annotation blend mode"));
                }
                Some(name_object(
                    value,
                    "an annotation blend mode must not be empty",
                )?)
            }
            None => None,
        };
        self.update_annotation(index, annotation_index, |dict| match &object {
            Some(value) => {
                dict.insert("BM", value.clone());
            }
            None => {
                dict.remove(b"BM");
            }
        })
    }

    /// Set or clear one annotation's `/IC` interior colour (§12.5.2 Table 164).
    ///
    /// Components must be finite and in `0..=1`; the colour is written as a
    /// three-element `/DeviceRGB` array. `None` removes `/IC`.
    pub fn set_page_annotation_interior_color(
        &mut self,
        index: usize,
        annotation_index: usize,
        color: Option<[f64; 3]>,
    ) -> Result<()> {
        if let Some(color) = color {
            validate_color(color)?;
        }
        self.update_annotation(index, annotation_index, |dict| match color {
            Some(color) => {
                dict.insert(
                    "IC",
                    Object::Array(alloc::vec![
                        Object::Real(color[0]),
                        Object::Real(color[1]),
                        Object::Real(color[2]),
                    ]),
                );
            }
            None => {
                dict.remove(b"IC");
            }
        })
    }

    /// Set or clear one annotation's `/BS` border style dictionary (§12.5.3
    /// Table 166).
    ///
    /// The width must be finite and non-negative, the style one of `S`, `D`,
    /// `B`, `I` or `U`, and a dash pattern must have an even number of
    /// non-negative finite entries. `None` removes `/BS`; validation happens
    /// before the annotation changes.
    pub fn set_page_annotation_border_style(
        &mut self,
        index: usize,
        annotation_index: usize,
        style: Option<&AnnotationBorderStyle>,
    ) -> Result<()> {
        let object = match style {
            Some(style) => {
                if !style.width.is_finite() || style.width < 0.0 {
                    return Err(Error::malformed(
                        "annotation border width must be non-negative",
                    ));
                }
                if !BORDER_STYLES.contains(&style.style.as_str()) {
                    return Err(Error::malformed("unknown annotation border style"));
                }
                if style.dashes.len() > MAX_DASH_ENTRIES {
                    return Err(Error::TooMany {
                        what: "annotation border dash entries",
                        limit: MAX_DASH_ENTRIES,
                    });
                }
                if !style.dashes.len().is_multiple_of(2) {
                    return Err(Error::malformed(
                        "annotation border dash pattern needs an even number of entries",
                    ));
                }
                if style
                    .dashes
                    .iter()
                    .any(|entry| !entry.is_finite() || *entry < 0.0)
                {
                    return Err(Error::malformed(
                        "annotation border dash entries must be non-negative",
                    ));
                }
                let mut dict = Dictionary::new();
                dict.insert("W", Object::Real(style.width));
                dict.insert("S", Object::name(style.style.as_str()));
                if !style.dashes.is_empty() {
                    dict.insert(
                        "D",
                        Object::Array(
                            style
                                .dashes
                                .iter()
                                .map(|entry| Object::Real(*entry))
                                .collect::<Vec<_>>(),
                        ),
                    );
                }
                Some(Object::Dictionary(dict))
            }
            None => None,
        };
        self.update_annotation(index, annotation_index, |dict| match &object {
            Some(value) => {
                dict.insert("BS", value.clone());
            }
            None => {
                dict.remove(b"BS");
            }
        })
    }

    /// Set one annotation's `/BE` border effect dictionary (§12.5.4 Table 167).
    ///
    /// The style must be `S` (no effect) or `C` (cloudy), and the cloud
    /// intensity must be finite and in `0..=2`. `/S` is always written; `/I`
    /// is written when the style is `C` or the intensity is non-zero, and is
    /// omitted for the default no-effect border (`S` with intensity `0`).
    /// Validation happens before the annotation changes and unrelated keys are
    /// preserved.
    pub fn set_page_annotation_border_effect(
        &mut self,
        index: usize,
        annotation_index: usize,
        effect: &AnnotationBorderEffect,
    ) -> Result<()> {
        if !BORDER_EFFECT_STYLES.contains(&effect.style.as_str()) {
            return Err(Error::malformed("unknown annotation border effect style"));
        }
        if !effect.intensity.is_finite() || !(0.0..=2.0).contains(&effect.intensity) {
            return Err(Error::malformed(
                "annotation border effect intensity must be in 0..=2",
            ));
        }
        let mut dict = Dictionary::new();
        dict.insert("S", Object::name(effect.style.as_str()));
        if effect.style == "C" || effect.intensity != 0.0 {
            dict.insert("I", Object::Real(effect.intensity));
        }
        self.update_annotation(index, annotation_index, |annotation| {
            annotation.insert("BE", Object::Dictionary(dict));
        })
    }

    /// Remove one annotation's `/BE` border effect dictionary (§12.5.4
    /// Table 167).
    ///
    /// Validation of the page and annotation target happens before anything
    /// changes; unrelated keys are preserved.
    pub fn clear_page_annotation_border_effect(
        &mut self,
        index: usize,
        annotation_index: usize,
    ) -> Result<()> {
        self.update_annotation(index, annotation_index, |annotation| {
            annotation.remove(b"BE");
        })
    }

    /// Set or clear one annotation's `/RD` rectangle differences array.
    ///
    /// The four values must be finite; `None` removes `/RD`.
    pub fn set_page_annotation_rect_differences(
        &mut self,
        index: usize,
        annotation_index: usize,
        differences: Option<[f64; 4]>,
    ) -> Result<()> {
        if let Some(values) = differences
            && values.iter().any(|value| !value.is_finite())
        {
            return Err(Error::malformed(
                "annotation /RD entries must be finite numbers",
            ));
        }
        self.update_annotation(index, annotation_index, |dict| match differences {
            Some(values) => {
                dict.insert(
                    "RD",
                    Object::Array(values.iter().map(|value| Object::Real(*value)).collect()),
                );
            }
            None => {
                dict.remove(b"RD");
            }
        })
    }
}

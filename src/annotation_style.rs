//! Annotation blend modes, interior colours, border styles and border effects
//! (§12.5.2 Table 164, §12.5.3 Table 166, §12.5.4 Table 167, §11.3.4).

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::Object;

/// Standard blend modes accepted by an annotation's `/BM` entry (§11.3.4).
pub const BLEND_MODES: [&str; 16] = [
    "Normal",
    "Multiply",
    "Screen",
    "Overlay",
    "Darken",
    "Lighten",
    "ColorDodge",
    "ColorBurn",
    "HardLight",
    "SoftLight",
    "Difference",
    "Exclusion",
    "Hue",
    "Saturation",
    "Color",
    "Luminosity",
];

/// Border style names accepted by `/BS /S` (§12.5.3 Table 166).
pub const BORDER_STYLES: [&str; 5] = ["S", "D", "B", "I", "U"];

/// Border effect style names accepted by `/BE /S` (§12.5.4 Table 167).
pub const BORDER_EFFECT_STYLES: [&str; 2] = ["S", "C"];

/// An annotation's `/BE` border effect dictionary (§12.5.4, Table 167).
///
/// `/S` defaults to `S` (no effect) and `/I` defaults to `0.0`.
#[derive(Debug, Clone, PartialEq)]
pub struct AnnotationBorderEffect {
    /// `/S`, `S` (no effect) or `C` (cloudy).
    pub style: String,
    /// `/I`, the cloud intensity in `0.0..=2.0`; meaningful only for `C`.
    pub intensity: f64,
}

impl Default for AnnotationBorderEffect {
    fn default() -> Self {
        Self {
            style: String::from("S"),
            intensity: 0.0,
        }
    }
}

/// An annotation's `/BS` border style dictionary (§12.5.3, Table 166).
///
/// `/W` defaults to `1.0`, `/S` defaults to `S` (solid) and `/D` defaults to
/// an empty dash array when omitted.
#[derive(Debug, Clone, PartialEq)]
pub struct AnnotationBorderStyle {
    /// `/W`, the border width in points.
    pub width: f64,
    /// `/S`, one of `S` (solid), `D` (dashed), `B` (beveled), `I` (inset) or
    /// `U` (underline).
    pub style: String,
    /// `/D`, the dash pattern; empty for a solid line.
    pub dashes: Vec<f64>,
}

impl Default for AnnotationBorderStyle {
    fn default() -> Self {
        Self {
            width: 1.0,
            style: String::from("S"),
            dashes: Vec::new(),
        }
    }
}

impl Document {
    /// The `/BM` blend modes of the page's annotations, `None` when absent.
    ///
    /// A `/BM` array reads as its first recognized standard blend mode name;
    /// an unknown name reads as `None`.
    pub fn page_annotation_blend_modes(&self, index: usize) -> Result<Vec<Option<String>>> {
        let mut out = Vec::new();
        for (_, dict) in self.annotation_dicts(index)? {
            let mode = match dict.get(b"BM") {
                None => None,
                Some(value) => {
                    let resolved;
                    let value = if matches!(value, Object::Reference(_)) {
                        resolved = self.resolve_shallow(Some(value))?.unwrap_or(Object::Null);
                        &resolved
                    } else {
                        value
                    };
                    match value {
                        Object::Name(name) => self.blend_name(name),
                        Object::Array(items) => {
                            let mut found = None;
                            for item in items.iter().take(4096) {
                                let name = match item {
                                    Object::Reference(id) => self.with_object(*id, |object| {
                                        Ok(object.as_name().and_then(|name| self.blend_name(name)))
                                    })?,
                                    other => other.as_name().and_then(|name| self.blend_name(name)),
                                };
                                if name.is_some() {
                                    found = name;
                                    break;
                                }
                            }
                            found
                        }
                        Object::Null => None,
                        _ => {
                            return Err(Error::malformed("annotation /BM must be a name or array"));
                        }
                    }
                }
            };
            out.push(mode);
        }
        Ok(out)
    }

    fn blend_name(&self, name: &[u8]) -> Option<String> {
        let name = String::from_utf8_lossy(name);
        BLEND_MODES
            .contains(&name.as_ref())
            .then(|| String::from(name.as_ref()))
    }

    /// The `/IC` interior colour arrays of the page's annotations.
    ///
    /// An annotation without `/IC` contributes an empty vector.
    pub fn page_annotation_interior_colours(&self, index: usize) -> Result<Vec<Vec<f64>>> {
        let mut out = Vec::new();
        for (_, dict) in self.annotation_dicts(index)? {
            out.push(self.annotation_numbers(&dict, b"IC")?);
        }
        Ok(out)
    }

    /// The `/RD` rectangle differences of the page's annotations, `None` when absent.
    ///
    /// A present `/RD` must be an array of exactly four finite numbers; a
    /// malformed array or a missing annotation entry is refused.
    pub fn page_annotation_rect_differences(&self, index: usize) -> Result<Vec<Option<[f64; 4]>>> {
        let mut out = Vec::new();
        for (_, dict) in self.annotation_dicts(index)? {
            let Some(value) = dict.get(b"RD") else {
                out.push(None);
                continue;
            };
            let resolved = self.resolve_shallow(Some(value))?;
            let items = match resolved {
                Some(Object::Array(items)) => items,
                Some(Object::Null) | None => {
                    out.push(None);
                    continue;
                }
                _ => return Err(Error::malformed("annotation /RD must be an array")),
            };
            if items.len() != 4 {
                return Err(Error::malformed(
                    "annotation /RD must have exactly four numbers",
                ));
            }
            let mut numbers = [0.0_f64; 4];
            for (index, item) in items.iter().enumerate() {
                let resolved = self.resolve_shallow(Some(item))?;
                numbers[index] = match resolved {
                    Some(Object::Integer(value)) => value as f64,
                    Some(Object::Real(value)) if value.is_finite() => value,
                    _ => {
                        return Err(Error::malformed(
                            "annotation /RD entries must be finite numbers",
                        ));
                    }
                };
            }
            out.push(Some(numbers));
        }
        Ok(out)
    }

    /// The `/BS` border styles of the page's annotations, `None` when absent.
    ///
    /// Missing `/W`, `/S` or `/D` take the Table 166 defaults; an unknown `/S`
    /// name is refused as malformed.
    pub fn page_annotation_border_styles(
        &self,
        index: usize,
    ) -> Result<Vec<Option<AnnotationBorderStyle>>> {
        let mut out = Vec::new();
        for (_, dict) in self.annotation_dicts(index)? {
            let Some(value) = dict.get(b"BS") else {
                out.push(None);
                continue;
            };
            // A null entry is equivalent to an absent one (7.3.9): `/BS null`
            // takes the default border and `/BS /W null` the Table 166 width.
            let bs = match self.resolve_shallow(Some(value))? {
                Some(Object::Dictionary(bs)) => bs,
                None | Some(Object::Null) => {
                    out.push(None);
                    continue;
                }
                Some(_) => {
                    return Err(Error::malformed("annotation /BS must be a dictionary"));
                }
            };
            let width = match bs.get(b"W") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    None | Some(Object::Null) => 1.0,
                    Some(value) => value
                        .as_real()
                        .filter(|width| width.is_finite() && *width >= 0.0)
                        .ok_or_else(|| {
                            Error::malformed("annotation /BS /W must be non-negative")
                        })?,
                },
                None => 1.0,
            };
            let style = match bs.get(b"S") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::Name(name)) => {
                        let style = String::from_utf8_lossy(&name).into_owned();
                        if !BORDER_STYLES.contains(&style.as_str()) {
                            return Err(Error::malformed("unknown annotation /BS /S style"));
                        }
                        style
                    }
                    Some(Object::Null) | None => String::from("S"),
                    _ => return Err(Error::malformed("annotation /BS /S must be a name")),
                },
                None => String::from("S"),
            };
            let dashes = match bs.get(b"D") {
                Some(value) => self.annotation_dashes(value)?,
                None => Vec::new(),
            };
            out.push(Some(AnnotationBorderStyle {
                width,
                style,
                dashes,
            }));
        }
        Ok(out)
    }

    /// The `/BE` border effects of the page's annotations, `None` when absent.
    ///
    /// A missing `/S` defaults to `S` and a missing `/I` to `0.0`; `/BE null`
    /// and an indirect reference to null read as absent. A non-dictionary
    /// `/BE`, a non-name or unknown `/S`, and a non-numeric, non-finite or
    /// out-of-range `/I` are refused as malformed.
    pub fn page_annotation_border_effects(
        &self,
        index: usize,
    ) -> Result<Vec<Option<AnnotationBorderEffect>>> {
        let mut out = Vec::new();
        for (_, dict) in self.annotation_dicts(index)? {
            let Some(value) = dict.get(b"BE") else {
                out.push(None);
                continue;
            };
            let be = match self.resolve_shallow(Some(value))? {
                Some(Object::Dictionary(be)) => be,
                None | Some(Object::Null) => {
                    out.push(None);
                    continue;
                }
                Some(_) => {
                    return Err(Error::malformed("annotation /BE must be a dictionary"));
                }
            };
            let style = match be.get(b"S") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::Name(name)) => {
                        let style = crate::caps::bytes(&name)?;
                        if !BORDER_EFFECT_STYLES.contains(&style.as_str()) {
                            return Err(Error::malformed("unknown annotation /BE /S style"));
                        }
                        style
                    }
                    Some(Object::Null) | None => String::from("S"),
                    _ => return Err(Error::malformed("annotation /BE /S must be a name")),
                },
                None => String::from("S"),
            };
            let intensity = match be.get(b"I") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    None | Some(Object::Null) => 0.0,
                    Some(value) => value
                        .as_real()
                        .filter(|value| value.is_finite() && (0.0..=2.0).contains(value))
                        .ok_or_else(|| Error::malformed("annotation /BE /I must be in 0..=2"))?,
                },
                None => 0.0,
            };
            out.push(Some(AnnotationBorderEffect { style, intensity }));
        }
        Ok(out)
    }

    /// The `/AS` appearance state names of the page's annotations, `None` when
    /// absent (§12.5.2 Table 166).
    ///
    /// A present `/AS` must be a name object; `/AS null` reads as absent and
    /// any other value is refused as malformed. The name is returned even when
    /// the annotation's `/AP /N` is a direct appearance stream or does not
    /// define the named state; those are renderer concerns.
    pub fn page_annotation_appearance_states(&self, index: usize) -> Result<Vec<Option<String>>> {
        let entries = self.annotation_dicts(index)?;
        let mut out = Vec::with_capacity(entries.len());
        for (_, dict) in entries {
            let state = crate::annotation_review::annotation_name(
                self,
                &dict,
                b"AS",
                "an annotation /AS must be a name",
            )?;
            out.push(state);
        }
        Ok(out)
    }
}

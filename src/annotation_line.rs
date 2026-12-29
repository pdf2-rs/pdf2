//! Line annotation geometry and caption details (§12.5.6.7, Table 178).

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page::Rect;

/// Caption positions accepted by a line annotation's `/CP` entry.
pub const LINE_CAPTION_POSITIONS: [&str; 2] = ["Inline", "Top"];

/// One `/Line` annotation's geometry and Table 178 caption properties.
#[derive(Debug, Clone, PartialEq)]
pub struct LineAnnotation {
    /// The annotation object id, when it is indirect.
    pub id: Option<ObjectId>,
    /// The annotation rectangle in page user space.
    pub rect: Rect,
    /// The `/L` starting point `(x, y)` in default user space.
    pub start: (f64, f64),
    /// The `/L` ending point `(x, y)` in default user space.
    pub end: (f64, f64),
    /// The `/LL` leader line length, when present.
    pub leader_length: Option<f64>,
    /// The `/LLE` leader line extension, when present.
    pub leader_extension: Option<f64>,
    /// The `/LLO` leader line offset, when present.
    pub leader_offset: Option<f64>,
    /// The `/Cap` caption flag, defaulting to `false` when absent.
    pub caption: bool,
    /// The `/CP` caption position (`Inline` or `Top`), when present.
    pub caption_position: Option<String>,
    /// The `/CO` caption offset `[horizontal, vertical]`, when present.
    pub caption_offset: Option<[f64; 2]>,
}

/// The editable `/L`, `/LL`, `/LLE`, `/LLO`, `/Cap`, `/CP` and `/CO` entries
/// of a line annotation.
#[derive(Debug, Clone, PartialEq)]
pub struct LineAnnotationProperties {
    /// `/L` starting point `(x, y)` in default user space.
    pub start: (f64, f64),
    /// `/L` ending point `(x, y)` in default user space.
    pub end: (f64, f64),
    /// `/LL` leader line length; `None` removes it.
    pub leader_length: Option<f64>,
    /// `/LLE` leader line extension; `None` removes it.
    pub leader_extension: Option<f64>,
    /// `/LLO` leader line offset; `None` removes it.
    pub leader_offset: Option<f64>,
    /// `/Cap` caption flag; `None` removes it (default `false`).
    pub caption: Option<bool>,
    /// `/CP` caption position (`Inline` or `Top`); `None` removes it.
    pub caption_position: Option<String>,
    /// `/CO` caption offset `[horizontal, vertical]`; `None` removes it.
    pub caption_offset: Option<[f64; 2]>,
}

impl Document {
    fn line_number(
        &self,
        dict: &Dictionary,
        key: &[u8],
        what: &'static str,
    ) -> Result<Option<f64>> {
        let Some(value) = dict.get(key) else {
            return Ok(None);
        };
        match self.resolve_shallow(Some(value))? {
            None | Some(Object::Null) => Ok(None),
            Some(Object::Integer(number)) => Ok(Some(number as f64)),
            Some(Object::Real(number)) if number.is_finite() => Ok(Some(number)),
            _ => Err(Error::malformed(what)),
        }
    }

    fn line_rect(&self, dict: &Dictionary) -> Result<Rect> {
        let Some(value) = dict.get(b"Rect") else {
            return Err(Error::malformed(
                "a Line annotation /Rect must hold four numbers",
            ));
        };
        crate::navigate::rect_from_array(self, value)
    }

    fn line_endpoints(&self, dict: &Dictionary) -> Result<((f64, f64), (f64, f64))> {
        const WHAT: &str = "a Line annotation /L must hold four finite numbers";
        let Some(value) = dict.get(b"L") else {
            return Err(Error::malformed(WHAT));
        };
        let Some(Object::Array(items)) = self.resolve_shallow(Some(value))? else {
            return Err(Error::malformed(WHAT));
        };
        if items.len() != 4 {
            return Err(Error::malformed(WHAT));
        }
        let mut coordinates = [0.0; 4];
        for (slot, item) in coordinates.iter_mut().zip(&items) {
            *slot = match self.resolve_shallow(Some(item))? {
                Some(Object::Integer(number)) => number as f64,
                Some(Object::Real(number)) if number.is_finite() => number,
                _ => return Err(Error::malformed(WHAT)),
            };
        }
        Ok((
            (coordinates[0], coordinates[1]),
            (coordinates[2], coordinates[3]),
        ))
    }

    /// Read every `/Line` annotation on page `index`, in `/Annots` order.
    ///
    /// Each entry carries the `/L` endpoints and the Table 178 options
    /// `/LL`, `/LLE`, `/LLO`, `/Cap`, `/CP` and `/CO`. A malformed shape, a
    /// non-finite number, an unknown `/CP` name, a negative `/LLE` or `/LLO`,
    /// or `/LLE` without `/LL` is refused as malformed.
    pub fn page_line_annotations(&self, index: usize) -> Result<Vec<LineAnnotation>> {
        let mut out = Vec::new();
        for (id, dict) in self.annotation_dicts(index)? {
            let Some(value) = dict.get(b"Subtype") else {
                continue;
            };
            let Some(subtype) = self.resolve_shallow(Some(value))? else {
                continue;
            };
            let Some(name) = subtype.as_name() else {
                continue;
            };
            if name != b"Line".as_slice() {
                continue;
            }
            let rect = self.line_rect(&dict)?;
            let (start, end) = self.line_endpoints(&dict)?;
            let leader_length = self.line_number(
                &dict,
                b"LL",
                "a Line annotation /LL must be a finite number",
            )?;
            let leader_extension = self.line_number(
                &dict,
                b"LLE",
                "a Line annotation /LLE must be a finite number",
            )?;
            let leader_offset = self.line_number(
                &dict,
                b"LLO",
                "a Line annotation /LLO must be a finite number",
            )?;
            if let Some(extension) = leader_extension {
                if extension < 0.0 {
                    return Err(Error::malformed(
                        "a Line annotation /LLE must be non-negative",
                    ));
                }
                if leader_length.is_none() {
                    return Err(Error::malformed("a Line annotation /LLE requires /LL"));
                }
            }
            if let Some(offset) = leader_offset
                && offset < 0.0
            {
                return Err(Error::malformed(
                    "a Line annotation /LLO must be non-negative",
                ));
            }
            let caption = match dict.get(b"Cap") {
                None => false,
                Some(value) => match self.resolve_shallow(Some(value))? {
                    None | Some(Object::Null) => false,
                    Some(Object::Boolean(flag)) => flag,
                    _ => return Err(Error::malformed("a Line annotation /Cap must be a boolean")),
                },
            };
            let caption_position = match dict.get(b"CP") {
                None => None,
                Some(value) => match self.resolve_shallow(Some(value))? {
                    None | Some(Object::Null) => None,
                    Some(Object::Name(name)) => {
                        let name = crate::caps::bytes(&name)?;
                        if !LINE_CAPTION_POSITIONS.contains(&name.as_str()) {
                            return Err(Error::malformed(
                                "a Line annotation /CP must be Inline or Top",
                            ));
                        }
                        Some(name)
                    }
                    _ => return Err(Error::malformed("a Line annotation /CP must be a name")),
                },
            };
            let caption_offset = match dict.get(b"CO") {
                None => None,
                Some(value) => match self.resolve_shallow(Some(value))? {
                    None | Some(Object::Null) => None,
                    Some(Object::Array(items)) => {
                        if items.len() != 2 {
                            return Err(Error::malformed(
                                "a Line annotation /CO must hold two finite numbers",
                            ));
                        }
                        let mut offset = [0.0; 2];
                        for (slot, item) in offset.iter_mut().zip(&items) {
                            *slot = match self.resolve_shallow(Some(item))? {
                                Some(Object::Integer(number)) => number as f64,
                                Some(Object::Real(number)) if number.is_finite() => number,
                                _ => {
                                    return Err(Error::malformed(
                                        "a Line annotation /CO must hold two finite numbers",
                                    ));
                                }
                            };
                        }
                        Some(offset)
                    }
                    _ => {
                        return Err(Error::malformed(
                            "a Line annotation /CO must hold two finite numbers",
                        ));
                    }
                },
            };
            out.push(LineAnnotation {
                id,
                rect,
                start,
                end,
                leader_length,
                leader_extension,
                leader_offset,
                caption,
                caption_position,
                caption_offset,
            });
        }
        Ok(out)
    }
}

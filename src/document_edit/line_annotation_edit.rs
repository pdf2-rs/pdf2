//! Line annotation geometry and caption authoring (`/L`, `/LL`, `/LLE`, `/LLO`,
//! `/Cap`, `/CP`, `/CO`).

use alloc::vec;

use super::authoring_text::name_object;
use crate::annotation_line::{LINE_CAPTION_POSITIONS, LineAnnotationProperties};
use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::Object;

impl MutableDocument {
    /// Replace the geometry and Table 178 caption entries of one `/Line`
    /// annotation.
    ///
    /// `/L` is always written from `start` and `end`; every option is written
    /// when present and its key removed when `None`. Coordinates and numbers
    /// must be finite, `/LLE` and `/LLO` must be non-negative, `/LLE` requires
    /// `/LL`, `/CP` must be `Inline` or `Top`, and the endpoints must differ.
    /// Non-`Line` targets and invalid values are refused before the annotation
    /// changes, and unrelated keys are preserved.
    pub fn set_page_annotation_line_properties(
        &mut self,
        index: usize,
        annotation_index: usize,
        properties: &LineAnnotationProperties,
    ) -> Result<()> {
        if ![
            properties.start.0,
            properties.start.1,
            properties.end.0,
            properties.end.1,
        ]
        .iter()
        .all(|value| value.is_finite())
        {
            return Err(Error::malformed(
                "line annotation coordinates must be finite",
            ));
        }
        if properties.start == properties.end {
            return Err(Error::malformed("line annotation endpoints must differ"));
        }
        if let Some(value) = properties.leader_length
            && !value.is_finite()
        {
            return Err(Error::malformed(
                "a Line annotation /LL must be a finite number",
            ));
        }
        if let Some(value) = properties.leader_extension
            && (!value.is_finite() || value < 0.0)
        {
            return Err(Error::malformed(
                "a Line annotation /LLE must be non-negative",
            ));
        }
        if properties.leader_extension.is_some() && properties.leader_length.is_none() {
            return Err(Error::malformed("a Line annotation /LLE requires /LL"));
        }
        if let Some(value) = properties.leader_offset
            && (!value.is_finite() || value < 0.0)
        {
            return Err(Error::malformed(
                "a Line annotation /LLO must be non-negative",
            ));
        }
        if let Some(position) = &properties.caption_position
            && !LINE_CAPTION_POSITIONS.contains(&position.as_str())
        {
            return Err(Error::malformed(
                "a Line annotation /CP must be Inline or Top",
            ));
        }
        if let Some(offset) = properties.caption_offset
            && offset.iter().any(|value| !value.is_finite())
        {
            return Err(Error::malformed(
                "a Line annotation /CO offset must be finite",
            ));
        }
        let caption_position = match &properties.caption_position {
            Some(position) => Some(name_object(
                position,
                "a Line annotation /CP must not be empty",
            )?),
            None => None,
        };
        let subtype_is_line = {
            let (_, page_dict) = self.editable_page(index)?;
            let items = self.page_annotations(&page_dict)?;
            let entry = items.get(annotation_index).cloned();
            let dict = match entry {
                Some(Object::Reference(id)) => self.get_object(id)?.as_dict().cloned(),
                Some(Object::Dictionary(dict)) => Some(dict),
                _ => None,
            };
            let subtype = match dict.as_ref().and_then(|dict| dict.get(b"Subtype")).cloned() {
                Some(value) => ObjectSource::resolve(self, Some(&value))?,
                None => None,
            };
            subtype
                .and_then(|value| value.as_name().map(|name| name.to_vec()))
                .as_deref()
                == Some(&b"Line"[..])
        };
        if !subtype_is_line {
            return Err(Error::malformed(
                "the selected annotation is not a Line annotation",
            ));
        }
        let geometry = vec![
            Object::Real(properties.start.0),
            Object::Real(properties.start.1),
            Object::Real(properties.end.0),
            Object::Real(properties.end.1),
        ];
        self.update_annotation(index, annotation_index, |dict| {
            dict.insert("L", Object::Array(geometry.clone()));
            match properties.leader_length {
                Some(value) => {
                    dict.insert("LL", Object::Real(value));
                }
                None => {
                    dict.remove(b"LL");
                }
            }
            match properties.leader_extension {
                Some(value) => {
                    dict.insert("LLE", Object::Real(value));
                }
                None => {
                    dict.remove(b"LLE");
                }
            }
            match properties.leader_offset {
                Some(value) => {
                    dict.insert("LLO", Object::Real(value));
                }
                None => {
                    dict.remove(b"LLO");
                }
            }
            match properties.caption {
                Some(flag) => {
                    dict.insert("Cap", Object::Boolean(flag));
                }
                None => {
                    dict.remove(b"Cap");
                }
            }
            match &caption_position {
                Some(value) => {
                    dict.insert("CP", value.clone());
                }
                None => {
                    dict.remove(b"CP");
                }
            }
            match properties.caption_offset {
                Some([horizontal, vertical]) => {
                    dict.insert(
                        "CO",
                        Object::Array(vec![Object::Real(horizontal), Object::Real(vertical)]),
                    );
                }
                None => {
                    dict.remove(b"CO");
                }
            }
        })
    }
}

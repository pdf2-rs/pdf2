//! Redact annotation detail authoring (`/OverlayText`, `/DA`, `/Q`, `/IC`,
//! `/Repeat`).

use alloc::vec::Vec;

use crate::annotation_redact::RedactProperties;
use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Object, PdfString};

impl MutableDocument {
    /// Replace the editable `/OverlayText`, `/DA`, `/Q`, `/IC` and `/Repeat`
    /// entries of one `/Redact` annotation. Every field is replaced by its
    /// supplied value; absent values remove the entry. Validation happens
    /// before mutation and unrelated annotation keys are preserved.
    pub fn set_redact_annotation(
        &mut self,
        index: usize,
        annotation_index: usize,
        properties: &RedactProperties,
    ) -> Result<()> {
        if let Some(text) = &properties.overlay_text {
            if text.is_empty() {
                return Err(Error::malformed(
                    "a redaction overlay text must not be empty",
                ));
            }
            crate::caps::check_text(text)?;
        }
        if let Some(da) = &properties.default_appearance {
            crate::caps::check_text(da)?;
        }
        if let Some(q) = properties.quadding
            && !(0..=2).contains(&q)
        {
            return Err(Error::malformed("a Redact /Q must be 0, 1 or 2"));
        }
        if !properties.fill_color.is_empty() {
            if properties.fill_color.len() != 3 {
                return Err(Error::malformed(
                    "a Redact /IC colour needs three components",
                ));
            }
            if properties
                .fill_color
                .iter()
                .any(|component| !component.is_finite() || !(0.0..=1.0).contains(component))
            {
                return Err(Error::malformed(
                    "annotation colour components must be in 0..=1",
                ));
            }
        }
        let overlay_text = properties
            .overlay_text
            .as_ref()
            .map(|text| pdf_string(text));
        let default_appearance = properties
            .default_appearance
            .as_ref()
            .map(|text| pdf_string(text));
        let fill_color = if properties.fill_color.is_empty() {
            None
        } else {
            Some(Object::Array(
                properties
                    .fill_color
                    .iter()
                    .map(|component| Object::Real(*component))
                    .collect(),
            ))
        };
        let subtype_is_redact = {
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
                == Some(&b"Redact"[..])
        };
        if !subtype_is_redact {
            return Err(Error::malformed(
                "the selected annotation is not a Redact annotation",
            ));
        }
        self.update_annotation(index, annotation_index, |dict| {
            match overlay_text {
                Some(value) => {
                    dict.insert("OverlayText", value);
                }
                None => {
                    dict.remove(b"OverlayText");
                }
            }
            match default_appearance {
                Some(value) => {
                    dict.insert("DA", value);
                }
                None => {
                    dict.remove(b"DA");
                }
            }
            match properties.quadding {
                Some(value) => {
                    dict.insert("Q", Object::Integer(value));
                }
                None => {
                    dict.remove(b"Q");
                }
            }
            match fill_color {
                Some(value) => {
                    dict.insert("IC", value);
                }
                None => {
                    dict.remove(b"IC");
                }
            }
            match properties.repeat {
                Some(flag) => {
                    dict.insert("Repeat", Object::Boolean(flag));
                }
                None => {
                    dict.remove(b"Repeat");
                }
            }
        })
    }
}

fn pdf_string(text: &str) -> Object {
    let mut string = PdfString::literal(Vec::new());
    string.set_text_value(text);
    Object::String(string)
}

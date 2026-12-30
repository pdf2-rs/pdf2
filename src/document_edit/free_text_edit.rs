//! FreeText annotation detail authoring (`/DA`, `/Q`, `/IT`, `/CL`, `/LE`).

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use super::authoring_text::name_object;
use crate::annotation_free_text::FreeTextProperties;
use crate::annotation_line_ends::{LINE_ENDINGS, LineEndings};
use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, PdfString};

/// Maximum number of `/CL` callout points writable, matching the reader's
/// 4096-coordinate cap (`annotation_numbers`).
const MAX_CALLOUT_POINTS: usize = 2048;

fn require_free_text(edit: &MutableDocument, index: usize, annotation_index: usize) -> Result<()> {
    let (_, page_dict) = edit.editable_page(index)?;
    let items = edit.page_annotations(&page_dict)?;
    let entry = items.get(annotation_index).cloned();
    let dict = match entry {
        Some(Object::Reference(id)) => edit.get_object(id)?.as_dict().cloned(),
        Some(Object::Dictionary(dict)) => Some(dict),
        _ => None,
    };
    let subtype = match dict.as_ref().and_then(|dict| dict.get(b"Subtype")).cloned() {
        Some(value) => ObjectSource::resolve(edit, Some(&value))?,
        None => None,
    };
    if subtype
        .and_then(|value| value.as_name().map(|name| name.to_vec()))
        .as_deref()
        != Some(&b"FreeText"[..])
    {
        return Err(Error::malformed(
            "the selected annotation is not a FreeText annotation",
        ));
    }
    Ok(())
}

fn validate_line_endings(endings: &LineEndings) -> Result<()> {
    for style in [&endings.start, &endings.end] {
        if !LINE_ENDINGS.contains(&style.as_str()) {
            return Err(Error::form(format!(
                "`{style}` is not a standard annotation line ending"
            )));
        }
    }
    Ok(())
}

impl MutableDocument {
    /// Whether an annotation entry is a `/FreeText` annotation.
    fn annotation_is_freetext(&self, entry: &Object) -> Result<bool> {
        let dict = match entry {
            Object::Reference(id) => self.get_object(*id)?.as_dict().cloned(),
            Object::Dictionary(dict) => Some(dict.clone()),
            _ => None,
        };
        let subtype = match dict.as_ref().and_then(|dict| dict.get(b"Subtype")).cloned() {
            Some(value) => ObjectSource::resolve(self, Some(&value))?,
            None => None,
        };
        Ok(subtype
            .and_then(|value| value.as_name().map(|name| name.to_vec()))
            .as_deref()
            == Some(&b"FreeText"[..]))
    }

    /// Find the `/Annots` position of the `free_text_index`-th `/FreeText`
    /// annotation on a page's annotation list.
    fn free_text_annotation_position(
        &self,
        page_dict: &Dictionary,
        free_text_index: usize,
    ) -> Result<Option<usize>> {
        let items = self.page_annotations(page_dict)?;
        let mut ordinal = 0usize;
        for (position, entry) in items.iter().enumerate() {
            if self.annotation_is_freetext(entry)? {
                if ordinal == free_text_index {
                    return Ok(Some(position));
                }
                ordinal += 1;
            }
        }
        Ok(None)
    }

    /// Set or clear the `/DS` default style string of one `/FreeText`
    /// annotation (Table 174).
    ///
    /// `free_text_index` is the zero-based position among the page's
    /// `/FreeText` annotations in `/Annots` order, matching
    /// [`crate::Document::free_text_annotations`] and
    /// [`crate::Document::free_text_default_styles`], not the raw `/Annots` entry
    /// index. `None` removes `/DS`; the text is bounded by the crate's text
    /// cap before the annotation changes. Every other entry, including
    /// `/DA`, `/Q`, `/IT` and `/CL`, is preserved.
    pub fn set_free_text_default_style(
        &mut self,
        index: usize,
        free_text_index: usize,
        style: Option<&str>,
    ) -> Result<()> {
        if let Some(style) = style {
            crate::caps::check_text(style)?;
        }
        let (_, page_dict) = self.editable_page(index)?;
        let Some(annotation_index) =
            self.free_text_annotation_position(&page_dict, free_text_index)?
        else {
            return Err(Error::malformed(
                "FreeText index is past the last FreeText annotation",
            ));
        };
        let style = style.map(|text| {
            let mut string = PdfString::literal(Vec::new());
            string.set_text_value(text);
            Object::String(string)
        });
        self.update_annotation(index, annotation_index, |dict| match &style {
            Some(value) => {
                dict.insert("DS", value.clone());
            }
            None => {
                dict.remove(b"DS");
            }
        })
    }

    /// Replace the editable `/DA`, `/Q`, `/IT` and `/CL` entries of one
    /// `/FreeText` annotation. Every field is replaced by its supplied value;
    /// absent values remove the entry. Validation happens before mutation.
    ///
    /// A callout is either empty (removing `/CL`) or has two to 2048 points
    /// (at most 4096 coordinates, matching the reader cap) with finite
    /// coordinates; more points are refused with [`Error::TooMany`] without
    /// changing the annotation.
    pub fn set_free_text_annotation(
        &mut self,
        index: usize,
        annotation_index: usize,
        properties: &FreeTextProperties,
    ) -> Result<()> {
        if let Some(da) = &properties.default_appearance {
            crate::caps::check_text(da)?;
        }
        if let Some(q) = properties.quadding
            && !(0..=2).contains(&q)
        {
            return Err(Error::malformed("a FreeText /Q must be 0, 1 or 2"));
        }
        if let Some(intent) = &properties.intent {
            crate::caps::check_text(intent)?;
        }
        if properties.callout.len() > MAX_CALLOUT_POINTS {
            return Err(Error::TooMany {
                what: "FreeText callout points",
                limit: MAX_CALLOUT_POINTS,
            });
        }
        if properties
            .callout
            .iter()
            .any(|(x, y)| !x.is_finite() || !y.is_finite())
        {
            return Err(Error::malformed(
                "FreeText callout coordinates must be finite",
            ));
        }
        if !properties.callout.is_empty() && properties.callout.len() < 2 {
            return Err(Error::malformed(
                "a FreeText callout needs at least two points",
            ));
        }
        let intent = match &properties.intent {
            Some(text) => Some(name_object(text, "a FreeText intent must not be empty")?),
            None => None,
        };
        let da = match &properties.default_appearance {
            Some(text) => {
                let mut string = PdfString::literal(Vec::new());
                string.set_text_value(text);
                Some(Object::String(string))
            }
            None => None,
        };
        let mut callout = Vec::with_capacity(properties.callout.len() * 2);
        for (x, y) in &properties.callout {
            callout.push(Object::Real(*x));
            callout.push(Object::Real(*y));
        }
        let subtype_is_freetext = {
            let (_, page_dict) = self.editable_page(index)?;
            let items = self.page_annotations(&page_dict)?;
            match items.get(annotation_index) {
                Some(entry) => self.annotation_is_freetext(entry)?,
                None => false,
            }
        };
        if !subtype_is_freetext {
            return Err(Error::malformed(
                "the selected annotation is not a FreeText annotation",
            ));
        }
        self.update_annotation(index, annotation_index, |dict| {
            match da {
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
            match &intent {
                Some(value) => {
                    dict.insert("IT", value.clone());
                }
                None => {
                    dict.remove(b"IT");
                }
            }
            if callout.is_empty() {
                dict.remove(b"CL");
            } else {
                dict.insert("CL", Object::Array(callout.clone()));
            }
        })
    }

    /// Set one `/FreeText` annotation's `/LE` callout line endings
    /// (§12.5.6.6 Table 174 / §12.5.4 Table 176).
    ///
    /// `annotation_index` is the annotation's position in the page's
    /// `/Annots` array, matching [`Self::set_free_text_annotation`]. Both
    /// styles must name entries of [`LINE_ENDINGS`]; validation, including the
    /// FreeText target check, happens before mutation, and `/DA`, `/Q`, `/IT`,
    /// `/CL` and unrelated keys are preserved.
    pub fn set_free_text_callout_line_endings(
        &mut self,
        index: usize,
        annotation_index: usize,
        endings: &LineEndings,
    ) -> Result<()> {
        validate_line_endings(endings)?;
        require_free_text(self, index, annotation_index)?;
        self.update_annotation(index, annotation_index, |dict| {
            dict.insert(
                "LE",
                Object::Array(vec![
                    Object::name(endings.start.as_str()),
                    Object::name(endings.end.as_str()),
                ]),
            );
        })
    }

    /// Remove one `/FreeText` annotation's `/LE` callout line endings.
    ///
    /// `annotation_index` is the annotation's position in the page's
    /// `/Annots` array. The target must be a `/FreeText` annotation; other
    /// keys are preserved and refusals leave the document unchanged.
    pub fn clear_free_text_callout_line_endings(
        &mut self,
        index: usize,
        annotation_index: usize,
    ) -> Result<()> {
        require_free_text(self, index, annotation_index)?;
        self.update_annotation(index, annotation_index, |dict| {
            dict.remove(b"LE");
        })
    }
}

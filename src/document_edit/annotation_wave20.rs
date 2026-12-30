//! Caret and Redact annotation authoring with generated appearances.

use super::annotation_appearance::free_text_appearance;
use super::annotation_author::{base_annotation, color_array, validate_color, validate_rect};
use crate::annotation_caret::CARET_SYMBOLS;
use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, PdfString};
use crate::page::Rect;
use alloc::format;
use alloc::vec::Vec;

impl MutableDocument {
    /// Add a `/Caret` annotation over `rect` with a drawn caret appearance.
    ///
    /// The annotation carries `/Contents` when given and a generated `/AP /N`
    /// Form XObject drawing a caret mark in `color`. Rectangle and colour are
    /// validated before the page changes.
    pub fn add_caret_annotation(
        &mut self,
        index: usize,
        rect: Rect,
        color: [f64; 3],
        contents: Option<&str>,
    ) -> Result<ObjectId> {
        let rect = validate_rect(rect)?;
        validate_color(color)?;
        let annot = base_annotation("Caret", rect, color, contents)?;
        let stroke = 1.5_f64
            .min(rect.width().min(rect.height()) * 0.25)
            .max(0.25);
        let margin = rect.width().min(rect.height()) * 0.2;
        let content = format!(
            "q\n{:.4} {:.4} {:.4} RG\n{:.4} w\n{:.4} {:.4} m\n{:.4} {:.4} l\n{:.4} {:.4} l\nS\nQ\n",
            color[0],
            color[1],
            color[2],
            stroke,
            margin,
            margin,
            rect.width() * 0.5,
            rect.height() - margin,
            rect.width() - margin,
            margin,
        )
        .into_bytes();
        self.form_annotation(
            index,
            annot,
            rect.width(),
            rect.height(),
            content,
            Dictionary::new(),
        )
    }

    /// Add a `/Redact` annotation over `rect`, optionally carrying
    /// `/OverlayText` and drawing that text on a filled box.
    ///
    /// `fill` is written to `/IC` and fills the generated `/AP /N` box;
    /// `overlay_text` (when present) becomes `/OverlayText` with a Helvetica
    /// `/DA` and is drawn in a contrasting colour inside the box. Empty,
    /// non-finite or oversized inputs are refused before the page changes.
    pub fn add_redact_annotation(
        &mut self,
        index: usize,
        rect: Rect,
        fill: [f64; 3],
        overlay_text: Option<&str>,
    ) -> Result<ObjectId> {
        let rect = validate_rect(rect)?;
        validate_color(fill)?;
        if let Some(text) = overlay_text {
            if text.is_empty() {
                return Err(Error::malformed(
                    "a redaction overlay text must not be empty",
                ));
            }
            crate::caps::check_text(text)?;
        }
        let mut annot = base_annotation("Redact", rect, fill, None)?;
        annot.insert("IC", color_array(fill));
        if let Some(text) = overlay_text {
            let mut string = PdfString::literal(Vec::new());
            string.set_text_value(text);
            annot.insert("OverlayText", Object::String(string));
            let luminance = 0.2126 * fill[0] + 0.7152 * fill[1] + 0.0722 * fill[2];
            let text_color = if luminance > 0.5 {
                [0.0, 0.0, 0.0]
            } else {
                [1.0, 1.0, 1.0]
            };
            let mut da = PdfString::literal(Vec::new());
            da.set_text_value(&format!(
                "/Helv 12 Tf {:.4} {:.4} {:.4} rg",
                text_color[0], text_color[1], text_color[2]
            ));
            annot.insert("DA", Object::String(da));
            annot.insert("Q", Object::Integer(0));
        }
        let mut content = format!(
            "q\n{:.4} {:.4} {:.4} rg\n0 0 {:.4} {:.4} re\nf\nQ\n",
            fill[0],
            fill[1],
            fill[2],
            rect.width(),
            rect.height()
        )
        .into_bytes();
        let mut resources = Dictionary::new();
        if let Some(text) = overlay_text {
            let luminance = 0.2126 * fill[0] + 0.7152 * fill[1] + 0.0722 * fill[2];
            let text_color = if luminance > 0.5 {
                [0.0, 0.0, 0.0]
            } else {
                [1.0, 1.0, 1.0]
            };
            let (text_content, text_resources) =
                free_text_appearance(self, rect.width(), rect.height(), text, 12.0, text_color)?;
            content.extend_from_slice(&text_content);
            resources = text_resources;
        }
        self.form_annotation(
            index,
            annot,
            rect.width(),
            rect.height(),
            content,
            resources,
        )
    }

    /// Set or clear one `/Caret` annotation's `/Sy` symbol (§12.5.6.5 Table
    /// 176).
    ///
    /// `symbol` must be `P` (paragraph) or `None`; `None` removes `/Sy` so
    /// the default no-symbol behaviour applies. Unknown names, non-`Caret`
    /// targets and missing targets are refused before the annotation changes,
    /// and unrelated keys are preserved.
    pub fn set_page_annotation_caret_symbol(
        &mut self,
        index: usize,
        annotation_index: usize,
        symbol: Option<&str>,
    ) -> Result<()> {
        if let Some(name) = symbol
            && !CARET_SYMBOLS.contains(&name)
        {
            return Err(Error::malformed("a Caret annotation /Sy must be P or None"));
        }
        let subtype_is_caret = {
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
                == Some(&b"Caret"[..])
        };
        if !subtype_is_caret {
            return Err(Error::malformed(
                "the selected annotation is not a Caret annotation",
            ));
        }
        self.update_annotation(index, annotation_index, |dict| match symbol {
            Some(name) => {
                dict.insert("Sy", Object::name(name));
            }
            None => {
                dict.remove(b"Sy");
            }
        })
    }
}

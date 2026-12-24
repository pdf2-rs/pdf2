//! Caret and Redact annotation authoring with generated appearances.

use super::annotation_appearance::free_text_appearance;
use super::annotation_author::{base_annotation, color_array, validate_color, validate_rect};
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
}

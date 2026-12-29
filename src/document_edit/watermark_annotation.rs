//! Authoring `/Watermark` annotations with `/FixedPrint` and a generated
//! normal appearance (§12.5.6.22, Tables 190–191).

use alloc::format;
use alloc::vec::Vec;

use super::annotation_appearance::{helvetica_resources, rgb, win_ansi_bytes};
use super::annotation_author::{base_annotation, validate_color, validate_rect};
use crate::annotation_watermark::WatermarkProperties;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, PdfString};
use crate::page::Rect;
use crate::unicode_font::{GlyphSink, build_fonts, needs_unicode, write_text_line};

fn validate_text(text: &str) -> Result<()> {
    if text.is_empty() {
        return Err(Error::malformed("a watermark text must not be empty"));
    }
    crate::caps::check_text(text)?;
    if text.chars().any(char::is_control) {
        return Err(Error::malformed(
            "a watermark text must not contain control characters",
        ));
    }
    Ok(())
}

fn validate_properties(properties: &WatermarkProperties) -> Result<()> {
    if properties.matrix.iter().any(|value| !value.is_finite()) {
        return Err(Error::malformed(
            "a watermark /FixedPrint /Matrix must hold six finite numbers",
        ));
    }
    if !properties.horizontal.is_finite() || !properties.vertical.is_finite() {
        return Err(Error::malformed(
            "watermark /FixedPrint /H and /V must be finite numbers",
        ));
    }
    if !properties.opacity.is_finite() || !(0.0..=1.0).contains(&properties.opacity) {
        return Err(Error::malformed("annotation /CA must be in 0..=1"));
    }
    Ok(())
}

/// A watermark appearance: the text centred in `color` and scaled to fill the
/// box, using Helvetica for WinAnsi text and the bundled Unicode Type 3 font
/// otherwise.
fn watermark_appearance<S: GlyphSink>(
    sink: &mut S,
    width: f64,
    height: f64,
    text: &str,
    color: [f64; 3],
) -> Result<(Vec<u8>, Dictionary)> {
    let chars = text.chars().count().max(1);
    #[allow(clippy::cast_precision_loss)]
    let font_size = (height * 0.42)
        .min(width / (chars as f64 * 0.62))
        .clamp(4.0, 144.0);
    if needs_unicode(text) {
        let fonts = build_fonts(sink, &[text])?;
        let text_width = crate::unicode_font::text_width(text, font_size);
        let x = ((width - text_width) * 0.5).max(1.0);
        let y = ((height - font_size) * 0.5).max(1.0);
        let mut content = format!("q\n{} rg\n", rgb(color)).into_bytes();
        write_text_line(&mut content, &fonts, text, x, y, font_size, false);
        content.extend_from_slice(b"Q\n");
        return Ok((content, fonts.resources()));
    }
    #[allow(clippy::cast_precision_loss)]
    let text_width = chars as f64 * font_size * 0.52;
    let x = ((width - text_width) * 0.5).max(1.0);
    let y = ((height - font_size) * 0.5).max(1.0);
    let mut content = format!(
        "q\n{} rg\nBT\n/Helv {:.4} Tf\n1 0 0 1 {:.4} {:.4} Tm\n",
        rgb(color),
        font_size,
        x,
        y,
    )
    .into_bytes();
    let string = PdfString::literal(win_ansi_bytes(text));
    Object::String(string).write_to(&mut content);
    content.extend_from_slice(b" Tj\nET\nQ\n");
    Ok((content, helvetica_resources()))
}

impl MutableDocument {
    /// Add a `/Watermark` annotation drawing `text` in `color` over `rect`,
    /// with `/FixedPrint` from `properties` and a generated `/AP /N` text
    /// appearance at `properties.opacity` (`/CA`).
    ///
    /// The annotation is appended to the page's `/Annots` array. Refuses an
    /// empty, control-containing or over-long text, a non-finite or
    /// non-positive rectangle, a colour outside `0..=1`, a non-finite
    /// `/FixedPrint` matrix or translation, an opacity outside `0..=1`, and a
    /// full `/Annots` array; every refusal leaves the document unchanged.
    pub fn add_watermark_annotation(
        &mut self,
        index: usize,
        rect: Rect,
        text: &str,
        color: [f64; 3],
        properties: &WatermarkProperties,
    ) -> Result<ObjectId> {
        let rect = validate_rect(rect)?;
        validate_color(color)?;
        validate_text(text)?;
        validate_properties(properties)?;
        self.atomic(|edit| {
            let (content, resources) =
                watermark_appearance(edit, rect.width(), rect.height(), text, color)?;
            let mut annot = base_annotation("Watermark", rect, color, Some(text))?;
            annot.insert("CA", Object::Real(properties.opacity));
            let mut fixed = Dictionary::new();
            fixed.insert(
                "Matrix",
                Object::Array(
                    properties
                        .matrix
                        .iter()
                        .map(|value| Object::Real(*value))
                        .collect(),
                ),
            );
            fixed.insert("H", Object::Real(properties.horizontal));
            fixed.insert("V", Object::Real(properties.vertical));
            annot.insert("FixedPrint", Object::Dictionary(fixed));
            edit.form_annotation(
                index,
                annot,
                rect.width(),
                rect.height(),
                content,
                resources,
            )
        })
    }
}

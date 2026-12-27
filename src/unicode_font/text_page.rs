//! Validation, resources and content shared by the new-document and editing
//! text-page authors.

use alloc::vec::Vec;

use crate::caps;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page::Rect;

use super::fonts::GlyphSink;
use super::{
    TextLine, build_fonts, needs_unicode, win_ansi_bytes, write_text_line, write_win_ansi_line,
};

/// The built-in Type 1 Helvetica face used for WinAnsi-only lines.
pub(crate) fn helvetica_font() -> Dictionary {
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("Font"));
    dict.insert("Subtype", Object::name("Type1"));
    dict.insert("BaseFont", Object::name("Helvetica"));
    dict.insert("Encoding", Object::name("WinAnsiEncoding"));
    dict
}

/// Validate a text page's media box and lines before any object is added.
pub(crate) fn validate(media_box: Rect, lines: &[TextLine]) -> Result<()> {
    if !media_box.x0.is_finite()
        || !media_box.y0.is_finite()
        || !media_box.x1.is_finite()
        || !media_box.y1.is_finite()
        || media_box.x1 <= media_box.x0
        || media_box.y1 <= media_box.y0
    {
        return Err(Error::malformed(
            "page media box must be finite and positive",
        ));
    }
    for line in lines {
        if !line.x.is_finite() || !line.y.is_finite() {
            return Err(Error::malformed("text line coordinates must be finite"));
        }
        if !line.font_size.is_finite() || line.font_size <= 0.0 {
            return Err(Error::malformed("text line font size must be positive"));
        }
        caps::check_text(&line.text)?;
    }
    Ok(())
}

fn unicode_line(line: &TextLine) -> bool {
    !line.text.is_empty() && (needs_unicode(&line.text) || win_ansi_bytes(&line.text).is_none())
}

/// Build the content stream and resources for a text page's lines.
///
/// WinAnsi-only lines use a Helvetica `/F1` resource; other non-empty lines
/// are drawn with generated Type 3 fonts from the bundled Unifont table,
/// carrying `/ActualText` so extraction returns the logical text.
pub(crate) fn build<S: GlyphSink>(
    sink: &mut S,
    lines: &[TextLine],
) -> Result<(Vec<u8>, Dictionary)> {
    let texts: Vec<&str> = lines
        .iter()
        .filter(|line| unicode_line(line))
        .map(|line| line.text.as_str())
        .collect();
    let fonts = build_fonts(sink, &texts)?;
    let has_win_ansi = lines
        .iter()
        .any(|line| !line.text.is_empty() && !unicode_line(line));
    let mut resources = fonts.resources();
    if has_win_ansi {
        let font: ObjectId = sink.ensure_helvetica()?;
        let mut font_entries = match resources.remove(b"Font") {
            Some(Object::Dictionary(entries)) => entries,
            _ => Dictionary::new(),
        };
        font_entries.insert("F1", Object::reference(font));
        resources.insert("Font", Object::Dictionary(font_entries));
    }
    let mut content = Vec::new();
    for line in lines {
        if line.text.is_empty() {
            continue;
        }
        if unicode_line(line) {
            write_text_line(
                &mut content,
                &fonts,
                &line.text,
                line.x,
                line.y,
                line.font_size,
                true,
            );
        } else {
            write_win_ansi_line(&mut content, &line.text, line.x, line.y, line.font_size);
        }
    }
    Ok((content, resources))
}

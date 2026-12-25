//! Unicode text authoring with the bundled GNU Unifont glyph table.
//!
//! The core library's built-in appearance text has always used the standard
//! Helvetica face and `WinAnsiEncoding`, which can only draw Latin text. This
//! module shapes Arabic and Devanagari with bundled Noto OpenType fonts and
//! embeds them as Type0/Identity-H fonts. Other Unicode characters retain the
//! Type 3 bitmap fallback from GNU Unifont, including supplementary planes.
//! `/ToUnicode` and `/ActualText` carry the original text for extraction and
//! search.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::encoding::Encoding;
use crate::error::{Error, Result};
use crate::object::{Object, PdfString};

mod cid;
mod fonts;
mod glyphs;
mod mapping;
mod paint;
mod run;
mod shape;

pub(crate) use fonts::{FontSet, GlyphSink, write_text_line};
pub(crate) use run::{char_width, text_width, wrap_text};

/// One line of Unicode text placed on a new document page.
///
/// `x` and `y` are points from the page's lower-left corner; `y` is the
/// baseline. `font_size` is the em size in points. Lines are drawn in the
/// printed order.
#[derive(Debug, Clone, PartialEq)]
pub struct TextLine {
    /// UTF-8 text of the line.
    pub text: String,
    /// Horizontal origin in points.
    pub x: f64,
    /// Baseline height in points.
    pub y: f64,
    /// Font size in points.
    pub font_size: f64,
}

/// Whether the bundled glyph table is compiled into this build.
pub(crate) const fn table_available() -> bool {
    cfg!(feature = "std")
}

/// The error a no_std build reports when Unicode text needs the bundled table.
pub(crate) fn unsupported_unicode() -> Error {
    Error::Unsupported {
        what: "Unicode text authoring without the bundled Unicode glyph table",
    }
}

/// Build shaped OpenType and fallback Type 3 fonts using `sink` for their objects.
pub(crate) fn build_fonts<S: GlyphSink>(sink: &mut S, texts: &[&str]) -> Result<FontSet> {
    if texts
        .iter()
        .any(|text| text.chars().any(shape::is_emoji_modifier))
    {
        return Err(Error::Unsupported {
            what: "emoji modifier sequences without a shaped emoji font",
        });
    }
    if texts.iter().any(|text| run::has_multiword_arabic(text)) {
        return Err(Error::Unsupported {
            what: "multiword Arabic RTL authoring without a lossless logical-text representation",
        });
    }
    if !table_available() && texts.iter().any(|text| run::requires_bitmap(text)) {
        return Err(unsupported_unicode());
    }
    FontSet::build(sink, texts)
}

/// Encode `text` as single-byte WinAnsi for the built-in Helvetica face, or
/// return `None` when a character has no WinAnsi byte.
pub(crate) fn win_ansi_bytes(text: &str) -> Option<Vec<u8>> {
    let encoding = Encoding::win_ansi();
    let mut out = Vec::with_capacity(text.len());
    for character in text.chars() {
        if character == '\n' || character == '\r' {
            return None;
        }
        let mut code = None;
        for candidate in 0_u16..=255 {
            #[allow(clippy::cast_possible_truncation)]
            let byte = candidate as u8;
            if encoding.character(byte) == Some(character) {
                code = Some(byte);
                break;
            }
        }
        out.push(code?);
    }
    Some(out)
}

/// Whether every character in `text` is representable in WinAnsi.
pub(crate) fn is_win_ansi(text: &str) -> bool {
    win_ansi_bytes(text).is_some()
}

/// Whether `text` needs the bundled Unicode font (line breaks are allowed).
pub(crate) fn needs_unicode(text: &str) -> bool {
    text.chars().any(|character| {
        !matches!(character, '\r' | '\n') && !is_win_ansi(character.encode_utf8(&mut [0; 4]))
    })
}

/// Append one Helvetica WinAnsi text line for a `DocumentBuilder` text page.
pub(crate) fn write_win_ansi_line(content: &mut Vec<u8>, text: &str, x: f64, y: f64, size: f64) {
    let Some(bytes) = win_ansi_bytes(text) else {
        return;
    };
    content
        .extend_from_slice(format!("BT\n/F1 {size:.4} Tf\n1 0 0 1 {x:.4} {y:.4} Tm\n").as_bytes());
    let string = PdfString::literal(bytes);
    Object::String(string).write_to(content);
    content.extend_from_slice(b" Tj\nET\n");
}

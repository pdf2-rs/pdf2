//! Generated `/AP /N` Form XObject streams for authored annotations.
//!
//! Every appearance uses a local box from `(0, 0)` to `(width, height)` and no
//! `/Matrix`, so the renderer's `/BBox`-onto-`/Rect` placement maps it one to
//! one. Content is capped so a hostile or enormous annotation cannot grow the
//! saved update without bound.

use core::fmt::Write as _;

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::annotation_text::wrap_lines;
use crate::encoding::Encoding;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, PdfString, Stream};
use crate::unicode_font::{
    GlyphSink, build_fonts, needs_unicode, wrap_text as wrap_unicode, write_text_line,
};

/// Largest generated appearance content stream accepted.
pub(super) const MAX_APPEARANCE_BYTES: usize = 1 << 20;

/// Which markup appearance to draw inside the annotation rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MarkupKind {
    /// A translucent fill over the whole quadrilateral.
    Highlight,
    /// A line under the text.
    Underline,
    /// A line through the text.
    StrikeOut,
    /// A wavy line under the text.
    Squiggly,
}

/// Build a Form XObject stream around `content`.
pub(super) fn form_stream(
    width: f64,
    height: f64,
    content: Vec<u8>,
    resources: Dictionary,
) -> Result<Stream> {
    if content.len() > MAX_APPEARANCE_BYTES {
        return Err(Error::TooMany {
            what: "annotation appearance bytes",
            limit: MAX_APPEARANCE_BYTES,
        });
    }
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("XObject"));
    dict.insert("Subtype", Object::name("Form"));
    dict.insert("FormType", Object::Integer(1));
    dict.insert(
        "BBox",
        Object::Array(vec![
            Object::Real(0.0),
            Object::Real(0.0),
            Object::Real(width),
            Object::Real(height),
        ]),
    );
    dict.insert("Resources", Object::Dictionary(resources));
    dict.insert("Length", Object::Integer(content.len() as i64));
    Ok(Stream::new(dict, content))
}

/// `r g b` formatted for a content-stream colour operator.
pub(super) fn rgb(color: [f64; 3]) -> String {
    format!("{:.4} {:.4} {:.4}", color[0], color[1], color[2])
}

/// Highlight or underline/strike-out content plus its optional alpha state.
pub(super) fn markup_appearance(
    kind: MarkupKind,
    width: f64,
    height: f64,
    color: [f64; 3],
) -> (Vec<u8>, Dictionary) {
    match kind {
        MarkupKind::Highlight => {
            let mut state = Dictionary::new();
            state.insert("ca", Object::Real(0.35));
            state.insert("CA", Object::Real(0.35));
            let mut states = Dictionary::new();
            states.insert("GS0", Object::Dictionary(state));
            let mut resources = Dictionary::new();
            resources.insert("ExtGState", Object::Dictionary(states));
            let content = format!(
                "q\n/GS0 gs\n{} rg\n0 0 {:.4} {:.4} re\nf\nQ\n",
                rgb(color),
                width,
                height
            )
            .into_bytes();
            (content, resources)
        }
        MarkupKind::Underline | MarkupKind::StrikeOut => {
            let thickness = (height * 0.08)
                .clamp(0.75, 4.0)
                .min((height * 0.5).max(0.1));
            let y = if kind == MarkupKind::Underline {
                (thickness * 0.5).min(height * 0.1)
            } else {
                height * 0.5
            };
            let content = format!(
                "q\n{} RG\n{:.4} w\n0 {:.4} m\n{:.4} {:.4} l\nS\nQ\n",
                rgb(color),
                thickness,
                y,
                width,
                y
            )
            .into_bytes();
            (content, Dictionary::new())
        }
        MarkupKind::Squiggly => {
            let thickness = (height * 0.08)
                .clamp(0.75, 4.0)
                .min((height * 0.5).max(0.1));
            let baseline = (thickness * 0.5).min(height * 0.1);
            let amplitude = (height * 0.08).clamp(0.5, 2.5);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let segments = ((width / 4.0).clamp(1.0, 511.0) as usize + 1).clamp(2, 512);
            #[allow(clippy::cast_precision_loss)]
            let step = width / segments as f64;
            let mut content = format!(
                "q\n{} RG\n{:.4} w\n0 {:.4} m\n",
                rgb(color),
                thickness,
                baseline
            )
            .into_bytes();
            for segment in 1..=segments {
                #[allow(clippy::cast_precision_loss)]
                let x = step * segment as f64;
                let y = if segment % 2 == 1 {
                    baseline + amplitude
                } else {
                    baseline
                };
                content.extend_from_slice(format!("{x:.4} {y:.4} l\n").as_bytes());
            }
            content.extend_from_slice(b"S\nQ\n");
            (content, Dictionary::new())
        }
    }
}

/// A sticky-note icon: a filled sheet with a darker folded top-right corner.
pub(super) fn note_appearance(width: f64, height: f64, color: [f64; 3]) -> Vec<u8> {
    let fold = width.min(height) * 0.25;
    let dark = [color[0] * 0.65, color[1] * 0.65, color[2] * 0.65];
    format!(
        "q\n{} rg\n0 0 m\n{:.4} 0 l\n{:.4} {:.4} l\n{:.4} {:.4} l\n0 {:.4} l\nh\nf\n\
         {} rg\n{:.4} {:.4} m\n{:.4} {:.4} l\n{:.4} {:.4} l\nh\nf\nQ\n",
        rgb(color),
        width,
        width,
        height - fold,
        width - fold,
        height,
        height,
        rgb(dark),
        width,
        height - fold,
        width - fold,
        height - fold,
        width - fold,
        height,
    )
    .into_bytes()
}

pub(super) fn helvetica_resources() -> Dictionary {
    let mut font = Dictionary::new();
    font.insert("Type", Object::name("Font"));
    font.insert("Subtype", Object::name("Type1"));
    font.insert("BaseFont", Object::name("Helvetica"));
    font.insert("Encoding", Object::name("WinAnsiEncoding"));
    let mut fonts = Dictionary::new();
    fonts.insert("Helv", Object::Dictionary(font));
    let mut resources = Dictionary::new();
    resources.insert("Font", Object::Dictionary(fonts));
    resources
}

/// Single-byte WinAnsi codes for Helvetica text, replacing unmapped characters
/// with `?` rather than mis-encoding them.
pub(super) fn win_ansi_bytes(text: &str) -> Vec<u8> {
    let encoding = Encoding::win_ansi();
    let mut out = Vec::with_capacity(text.len());
    for character in text.chars() {
        let mut code = b'?';
        for candidate in 0_u16..=255 {
            #[allow(clippy::cast_possible_truncation)]
            let byte = candidate as u8;
            if encoding.character(byte) == Some(character) {
                code = byte;
                break;
            }
        }
        out.push(code);
    }
    out
}

/// Free-text appearance using Helvetica for WinAnsi text and the bundled
/// Unicode Type 3 font otherwise.
pub(super) fn free_text_appearance<S: GlyphSink>(
    sink: &mut S,
    width: f64,
    height: f64,
    text: &str,
    font_size: f64,
    color: [f64; 3],
) -> Result<(Vec<u8>, Dictionary)> {
    let pad = 2.0;
    let usable = (width - 2.0 * pad).max(1.0);
    let leading = font_size * 1.2;
    if needs_unicode(text) {
        let fonts = build_fonts(sink, &[text])?;
        let mut content = format!("q\n{} rg\n", rgb(color)).into_bytes();
        let mut y = (height - pad - font_size).max(0.0);
        for line in wrap_unicode(text, font_size, usable) {
            if y + font_size <= 0.0 {
                break;
            }
            write_text_line(&mut content, &fonts, &line, pad, y, font_size, false);
            y -= leading;
        }
        content.extend_from_slice(b"Q\n");
        return Ok((content, fonts.resources()));
    }
    let char_width = (font_size * 0.5).max(0.1);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let max_chars = ((usable / char_width) as usize).max(1);
    let lines = wrap_lines(text, max_chars);
    let mut y = (height - pad - font_size).max(0.0);
    let mut content = format!("q\nBT\n/Helv {:.4} Tf\n{} rg\n", font_size, rgb(color)).into_bytes();
    for line in lines {
        if y + font_size <= 0.0 {
            break;
        }
        content.extend_from_slice(format!("1 0 0 1 {:.4} {:.4} Tm\n", pad, y).as_bytes());
        if !line.is_empty() {
            let string = PdfString::literal(win_ansi_bytes(&line));
            Object::String(string).write_to(&mut content);
            content.extend_from_slice(b" Tj\n");
        }
        y -= leading;
    }
    content.extend_from_slice(b"ET\nQ\n");
    Ok((content, helvetica_resources()))
}

/// A square or ellipse stroked with `stroke` and optionally filled.
pub(super) fn shape_appearance(
    ellipse: bool,
    width: f64,
    height: f64,
    stroke: [f64; 3],
    fill: Option<[f64; 3]>,
    stroke_width: f64,
) -> Vec<u8> {
    let half = stroke_width / 2.0;
    let inset = if half * 2.0 < width.min(height) {
        half
    } else {
        0.0
    };
    let mut content = String::from("q\n");
    if let Some(fill) = fill {
        let _ = writeln!(&mut content, "{} rg", rgb(fill));
    }
    let _ = writeln!(&mut content, "{} RG", rgb(stroke));
    let _ = writeln!(&mut content, "{:.4} w", stroke_width);
    if ellipse {
        let cx = width * 0.5;
        let cy = height * 0.5;
        let rx = (width * 0.5 - inset).max(0.01);
        let ry = (height * 0.5 - inset).max(0.01);
        let k = 0.552_284_749_830_793_6;
        let _ = write!(
            &mut content,
            "{:.4} {:.4} m\n\
             {:.4} {:.4} {:.4} {:.4} {:.4} {:.4} c\n\
             {:.4} {:.4} {:.4} {:.4} {:.4} {:.4} c\n\
             {:.4} {:.4} {:.4} {:.4} {:.4} {:.4} c\n\
             {:.4} {:.4} {:.4} {:.4} {:.4} {:.4} c\nh\n",
            cx - rx,
            cy,
            cx - rx,
            cy + k * ry,
            cx - k * rx,
            cy + ry,
            cx,
            cy + ry,
            cx + k * rx,
            cy + ry,
            cx + rx,
            cy + k * ry,
            cx + rx,
            cy,
            cx + rx,
            cy - k * ry,
            cx + k * rx,
            cy - ry,
            cx,
            cy - ry,
            cx - k * rx,
            cy - ry,
            cx - rx,
            cy - k * ry,
            cx - rx,
            cy,
        );
    } else {
        let x = inset;
        let y = inset;
        let rw = (width - 2.0 * inset).max(0.01);
        let rh = (height - 2.0 * inset).max(0.01);
        let _ = writeln!(&mut content, "{:.4} {:.4} {:.4} {:.4} re", x, y, rw, rh);
    }
    if fill.is_some() {
        content.push_str("B\n");
    } else {
        content.push_str("S\n");
    }
    content.push_str("Q\n");
    content.into_bytes()
}

/// A line appearance drawing from `(x0, y0)` to `(x1, y1)` in local space.
pub(super) fn line_appearance(
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    color: [f64; 3],
    stroke_width: f64,
) -> Vec<u8> {
    format!(
        "q\n{} RG\n{:.4} w\n1 J\n1 j\n{:.4} {:.4} m\n{:.4} {:.4} l\nS\nQ\n",
        rgb(color),
        stroke_width,
        x0,
        y0,
        x1,
        y1
    )
    .into_bytes()
}

/// File-attachment icon: a sheet of paper with a folded corner and ruled lines.
pub(super) fn file_attachment_appearance(width: f64, height: f64, color: [f64; 3]) -> Vec<u8> {
    let fold = width.min(height) * 0.28;
    let dark = [color[0] * 0.7, color[1] * 0.7, color[2] * 0.7];
    let mut content = format!(
        "q\n{} rg\n0 0 m\n{:.4} 0 l\n{:.4} {:.4} l\n{:.4} {:.4} l\n0 {:.4} l\nh\nf\n\
         {} rg\n{:.4} {:.4} m\n{:.4} {:.4} l\n{:.4} {:.4} l\nh\nf\n\
         {} RG\n{:.4} w\n",
        rgb(color),
        width,
        width,
        height - fold,
        width - fold,
        height,
        height,
        rgb(dark),
        width,
        height - fold,
        width - fold,
        height - fold,
        width - fold,
        height,
        rgb(dark),
        (height * 0.05).clamp(0.5, 2.0),
    )
    .into_bytes();
    let inset = width * 0.15;
    for step in 0..3 {
        let y = height * (0.62 - 0.16 * f64::from(step));
        if y <= fold * 0.5 {
            break;
        }
        content.extend_from_slice(
            format!(
                "{:.4} {:.4} m\n{:.4} {:.4} l\nS\n",
                inset,
                y,
                width - inset,
                y
            )
            .as_bytes(),
        );
    }
    content.extend_from_slice(b"Q\n");
    content
}

/// A stamp appearance: a double-ruled frame with the label centred.
pub(super) fn stamp_appearance<S: GlyphSink>(
    sink: &mut S,
    width: f64,
    height: f64,
    label: &str,
    color: [f64; 3],
) -> Result<(Vec<u8>, Dictionary)> {
    let chars = label.chars().count().max(1);
    #[allow(clippy::cast_precision_loss)]
    let mut font_size = (height * 0.32)
        .min(width / (chars as f64 * 0.62))
        .clamp(4.0, 72.0);
    let stroke = (height * 0.03).clamp(0.75, 4.0);
    let frame = format!(
        "q\n{} RG\n{:.4} w\n{:.4} {:.4} {:.4} {:.4} re\nS\n{:.4} {:.4} {:.4} {:.4} re\nS\n",
        rgb(color),
        stroke,
        stroke * 1.5,
        stroke * 1.5,
        width - stroke * 3.0,
        height - stroke * 3.0,
        stroke * 4.0,
        stroke * 4.0,
        width - stroke * 8.0,
        height - stroke * 8.0,
    );
    if needs_unicode(label) {
        let fonts = build_fonts(sink, &[label])?;
        let text_width = crate::unicode_font::text_width(label, font_size);
        if text_width > (width - 2.0 * stroke * 4.0).max(1.0) {
            font_size = (font_size * (width - 2.0 * stroke * 4.0) / text_width).max(4.0);
        }
        let text_width = crate::unicode_font::text_width(label, font_size);
        let x = ((width - text_width) * 0.5).max(2.0);
        let y = ((height - font_size * 0.875) * 0.5).max(1.0);
        let mut content = format!("{frame}{} rg\n", rgb(color)).into_bytes();
        write_text_line(&mut content, &fonts, label, x, y, font_size, false);
        content.extend_from_slice(b"Q\n");
        return Ok((content, fonts.resources()));
    }
    #[allow(clippy::cast_precision_loss)]
    {
        font_size = (height * 0.32)
            .min(width / (chars as f64 * 0.62))
            .clamp(4.0, 72.0);
    }
    let text_width = chars as f64 * font_size * 0.52;
    let x = ((width - text_width) * 0.5).max(2.0);
    let y = ((height - font_size) * 0.5).max(1.0);
    let mut content = format!(
        "{frame}{} rg\nBT\n/Helv {:.4} Tf\n1 0 0 1 {:.4} {:.4} Tm\n",
        rgb(color),
        font_size,
        x,
        y,
    )
    .into_bytes();
    let string = PdfString::literal(win_ansi_bytes(label));
    Object::String(string).write_to(&mut content);
    content.extend_from_slice(b" Tj\nET\nQ\n");
    Ok((content, helvetica_resources()))
}

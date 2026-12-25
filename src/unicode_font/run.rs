//! Script itemisation and OpenType shaping for authored Unicode text.
//!
//! Arabic and Devanagari use their bundled Noto fonts and HarfRust's OpenType
//! shaper. Other scripts retain the bitmap fallback in `shape.rs`. HarfRust
//! clusters are UTF-8 byte offsets, which lets the PDF font writer map a
//! ligature glyph back to its complete source sequence.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use harfrust::{Buffer, ClusterLevel, Direction, Font, Script, ShapeOptions, ShaperFont};

use super::glyphs::{EM_UNITS, advance_units, glyph_or_replacement};
use super::shape::{Cluster, is_ignorable, is_rtl, is_zero_width, shape_line};

/// A bundled OpenType font and the script it shapes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum OpenTypeScript {
    Arabic,
    Devanagari,
}

impl OpenTypeScript {
    pub(crate) fn resource_name(self) -> &'static str {
        match self {
            Self::Arabic => "Pdf2NaskhArabic",
            Self::Devanagari => "Pdf2SansDevanagari",
        }
    }

    pub(crate) fn base_font(self) -> &'static str {
        match self {
            Self::Arabic => "NotoNaskhArabic-Regular",
            Self::Devanagari => "NotoSansDevanagari-Regular",
        }
    }

    pub(crate) fn data(self) -> &'static [u8] {
        match self {
            Self::Arabic => include_bytes!("NotoNaskhArabic-Regular.ttf"),
            Self::Devanagari => include_bytes!("NotoSansDevanagari-Regular.ttf"),
        }
    }

    fn script(self) -> Script {
        match self {
            Self::Arabic => Script::ARABIC,
            Self::Devanagari => Script::DEVANAGARI,
        }
    }

    fn direction(self) -> Direction {
        match self {
            Self::Arabic => Direction::RightToLeft,
            Self::Devanagari => Direction::LeftToRight,
        }
    }
}

/// One glyph produced by OpenType substitution and positioning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PositionedGlyph {
    pub(crate) gid: u16,
    pub(crate) cluster: u32,
    pub(crate) advance: i32,
    pub(crate) width: i32,
    pub(crate) x_offset: i32,
    pub(crate) y_offset: i32,
}

/// A visual-order glyph run in one bundled OpenType font.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OpenTypeRun {
    pub(crate) script: OpenTypeScript,
    pub(crate) text: String,
    pub(crate) upem: i32,
    pub(crate) glyphs: Vec<PositionedGlyph>,
}

impl OpenTypeRun {
    /// The source sequence represented by one output glyph's cluster.
    pub(crate) fn source(&self, glyph_index: usize) -> &str {
        let Some(glyph) = self.glyphs.get(glyph_index) else {
            return "";
        };
        let start = usize::try_from(glyph.cluster).unwrap_or(usize::MAX);
        if start >= self.text.len() || !self.text.is_char_boundary(start) {
            return "";
        }
        let end = self
            .glyphs
            .iter()
            .map(|item| usize::try_from(item.cluster).unwrap_or(usize::MAX))
            .filter(|&cluster| cluster > start && cluster <= self.text.len())
            .min()
            .unwrap_or(self.text.len());
        if self.text.is_char_boundary(end) {
            &self.text[start..end]
        } else {
            ""
        }
    }

    /// A `/ToUnicode` destination for every emitted GID.
    pub(crate) fn mappings(&self) -> Vec<(u16, String)> {
        super::mapping::mappings(self)
    }

    fn width_units(&self) -> f64 {
        let advance: i64 = self
            .glyphs
            .iter()
            .map(|glyph| i64::from(glyph.advance))
            .sum();
        #[allow(clippy::cast_precision_loss)]
        {
            advance as f64 * EM_UNITS as f64 / f64::from(self.upem)
        }
    }
}

/// Either OpenType glyphs or the existing bitmap clusters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RunKind {
    Bitmap(Vec<Cluster>),
    OpenType(OpenTypeRun),
}

/// One script run in painting order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ShapedRun {
    pub(crate) kind: RunKind,
}

impl ShapedRun {
    pub(crate) fn width_units(&self) -> f64 {
        match &self.kind {
            RunKind::Bitmap(clusters) => {
                #[allow(clippy::cast_precision_loss)]
                {
                    clusters.iter().map(Cluster::width).sum::<i64>() as f64
                }
            }
            RunKind::OpenType(run) => run.width_units(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    Arabic,
    Devanagari,
    Neutral,
    Other,
}

impl Class {
    fn open_type(self) -> Option<OpenTypeScript> {
        match self {
            Self::Arabic => Some(OpenTypeScript::Arabic),
            Self::Devanagari => Some(OpenTypeScript::Devanagari),
            Self::Neutral | Self::Other => None,
        }
    }
}

fn class(character: char) -> Class {
    let code = u32::from(character);
    if matches!(code, 0x0600..=0x06FF | 0x0750..=0x077F | 0x0870..=0x089F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF | 0x1EE00..=0x1EEFF)
    {
        Class::Arabic
    } else if matches!(code, 0x0900..=0x097F | 0xA8E0..=0xA8FF | 0x11B00..=0x11BFF) {
        Class::Devanagari
    } else if character.is_whitespace()
        || is_ignorable(character)
        || character.is_ascii_punctuation()
        || character.is_ascii_digit()
        || matches!(code, 0x2000..=0x206F | 0x20A0..=0x20CF)
    {
        Class::Neutral
    } else {
        Class::Other
    }
}

fn resolved_classes(text: &str) -> Vec<Class> {
    let mut classes: Vec<Class> = text.chars().map(class).collect();
    let mut index = 0;
    while index < classes.len() {
        if classes[index] != Class::Neutral {
            index += 1;
            continue;
        }
        let start = index;
        while index < classes.len() && classes[index] == Class::Neutral {
            index += 1;
        }
        let previous = classes[..start]
            .iter()
            .rev()
            .copied()
            .find(|class| *class != Class::Neutral);
        let next = classes[index..]
            .iter()
            .copied()
            .find(|class| *class != Class::Neutral);
        let resolved = match (previous, next) {
            (Some(prev), Some(next)) if prev == next => prev,
            (Some(prev), _) if prev.open_type().is_some() => prev,
            (_, Some(next)) if next.open_type().is_some() => next,
            _ => Class::Other,
        };
        classes[start..index].fill(resolved);
    }
    classes
}

/// Whether this build needs the std-only bitmap table for any part of `text`.
pub(crate) fn requires_bitmap(text: &str) -> bool {
    let classes = resolved_classes(text);
    text.chars().zip(classes).any(|(character, class)| {
        class == Class::Other && !is_ignorable(character) && character != '\r' && character != '\n'
    })
}

/// Whether `text` contains more than one whitespace-separated Arabic word.
/// Multiword RTL is refused before authoring because the available PDF marked-
/// content representations do not preserve its logical order in all readers.
pub(crate) fn has_multiword_arabic(text: &str) -> bool {
    text.split_whitespace()
        .filter(|word| {
            word.chars()
                .any(|character| class(character) == Class::Arabic && character.is_alphabetic())
        })
        .count()
        > 1
}

pub(crate) fn shape_open_type(text: &str, script: OpenTypeScript) -> OpenTypeRun {
    let font = Font::new(script.data(), 0).expect("bundled Noto font must parse");
    let shaper = ShaperFont::new(&font);
    let mut buffer = Buffer::new();
    buffer.push_str(text);
    buffer.set_script(Some(script.script()));
    buffer.set_direction(script.direction());
    buffer.set_cluster_level(ClusterLevel::MonotoneGraphemes);
    harfrust::shape(&shaper, &mut buffer, ShapeOptions::new())
        .expect("bundled Noto font must shape its script");
    let glyphs = buffer
        .glyph_infos()
        .iter()
        .zip(buffer.glyph_positions())
        .map(|(info, position)| PositionedGlyph {
            gid: u16::try_from(info.glyph_id).expect("TrueType glyph id fits in 16 bits"),
            cluster: info.cluster,
            advance: position.x_advance,
            width: shaper.glyph_h_advance(harfrust::GlyphId::new(info.glyph_id)),
            x_offset: position.x_offset,
            y_offset: position.y_offset,
        })
        .collect();
    OpenTypeRun {
        script,
        text: text.to_string(),
        upem: i32::from(font.units_per_em()),
        glyphs,
    }
}

/// Shape and itemise one line, then order script runs by their base direction.
pub(crate) fn shape_runs(text: &str) -> Vec<ShapedRun> {
    let classes = resolved_classes(text);
    let mut runs: Vec<ShapedRun> = Vec::new();
    let mut class_index = 0;
    let mut run_start = 0;
    let mut indices = text.char_indices().peekable();
    while indices.next().is_some() {
        let class = classes[class_index];
        class_index += 1;
        if indices
            .peek()
            .is_some_and(|_| classes[class_index] == class)
        {
            continue;
        }
        let end = indices.peek().map_or(text.len(), |(next, _)| *next);
        let source = &text[run_start..end];
        let kind = match class.open_type() {
            Some(script) => RunKind::OpenType(shape_open_type(source, script)),
            None => RunKind::Bitmap(shape_line(source)),
        };
        runs.push(ShapedRun { kind });
        run_start = end;
    }
    let base_rtl = text
        .chars()
        .find(|character| character.is_alphabetic())
        .is_some_and(is_rtl);
    if base_rtl {
        runs.reverse();
    }
    runs
}

/// Width of one character in points at `font_size`.
pub(crate) fn char_width(character: char, font_size: f64) -> f64 {
    if is_zero_width(character) || is_ignorable(character) {
        return 0.0;
    }
    if class(character).open_type().is_some() {
        let mut buffer = [0; 4];
        return text_width(character.encode_utf8(&mut buffer), font_size);
    }
    glyph_or_replacement(character).map_or(0.0, |glyph| {
        #[allow(clippy::cast_precision_loss)]
        {
            advance_units(glyph) as f64 * font_size / EM_UNITS as f64
        }
    })
}

/// Width of `text` in PDF font units, excluding line breaks.
pub(crate) fn text_width_units(text: &str) -> f64 {
    shape_runs(text).iter().map(ShapedRun::width_units).sum()
}

/// Width of `text` in points at `font_size`.
pub(crate) fn text_width(text: &str, font_size: f64) -> f64 {
    text_width_units(text) * font_size / EM_UNITS as f64
}

/// Wrap `text` into lines at most `max_width` points wide.
pub(crate) fn wrap_text(text: &str, font_size: f64, max_width: f64) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let paragraph = paragraph.strip_suffix('\r').unwrap_or(paragraph);
        if paragraph.is_empty() {
            lines.push(String::new());
            continue;
        }
        let mut current = String::new();
        let mut current_width = 0.0;
        for character in paragraph.chars() {
            if character == '\r' {
                continue;
            }
            let advance = char_width(character, font_size);
            if !current.is_empty()
                && max_width > 0.0
                && current_width + advance > max_width
                && !is_zero_width(character)
                && !is_ignorable(character)
            {
                if let Some(space) = current.rfind(' ') {
                    let tail = current[space + 1..].to_string();
                    current.truncate(space);
                    lines.push(core::mem::take(&mut current));
                    current = tail;
                    current_width = text_width(&current, font_size);
                } else {
                    lines.push(core::mem::take(&mut current));
                    current_width = 0.0;
                }
            }
            current.push(character);
            current_width += advance;
        }
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::{OpenTypeScript, RunKind, has_multiword_arabic, shape_open_type, shape_runs};

    #[test]
    fn multiword_arabic_detection_includes_punctuation_and_excludes_one_word() {
        assert!(!has_multiword_arabic("مرحبا"));
        assert!(!has_multiword_arabic("مرحبا!"));
        assert!(has_multiword_arabic("مرحبا بالعالم"));
        assert!(has_multiword_arabic("مرحبا بالعالم!"));
        assert!(has_multiword_arabic("ب ت"));
        assert!(!has_multiword_arabic("नमस्ते दुनिया"));
    }

    #[test]
    fn arabic_uses_contextual_opentype_glyphs() {
        let isolated = shape_open_type("ب", OpenTypeScript::Arabic);
        let joined = shape_open_type("بت", OpenTypeScript::Arabic);
        assert!(joined.glyphs.len() >= 2);
        assert!(
            joined
                .glyphs
                .iter()
                .any(|glyph| glyph.gid != isolated.glyphs[0].gid)
        );
        let mapped: std::collections::BTreeSet<u16> =
            joined.mappings().into_iter().map(|(gid, _)| gid).collect();
        assert!(
            joined
                .glyphs
                .iter()
                .all(|glyph| mapped.contains(&glyph.gid))
        );
        for index in 0..joined.glyphs.len() {
            assert!(!joined.source(index).is_empty());
        }
    }

    #[test]
    fn devanagari_conjuncts_use_shaped_glyphs_and_complete_mappings() {
        let run = shape_open_type("नमस्ते", OpenTypeScript::Devanagari);
        let base_sa = shape_open_type("स", OpenTypeScript::Devanagari);
        assert!(run.glyphs.iter().any(|glyph| glyph.gid == 256));
        assert!(run.glyphs.iter().any(|glyph| glyph.gid == 71));
        assert!(
            !run.glyphs
                .iter()
                .any(|glyph| glyph.gid == base_sa.glyphs[0].gid)
        );
        let mapped: std::collections::BTreeSet<u16> =
            run.mappings().into_iter().map(|(gid, _)| gid).collect();
        assert!(run.glyphs.iter().all(|glyph| mapped.contains(&glyph.gid)));

        let ligature = shape_open_type("क्ष", OpenTypeScript::Devanagari);
        assert_eq!(ligature.glyphs.len(), 1);
        assert_eq!(ligature.mappings()[0].1, "क्ष");
        assert!(
            shape_runs("नमस्ते")
                .iter()
                .any(|run| matches!(run.kind, RunKind::OpenType(_)))
        );
    }
}

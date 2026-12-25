//! Line shaping for the bundled bitmap font: cluster marks, basic Arabic
//! joining and simple right-to-left run reversal.
//!
//! The bundled table has isolated glyphs, not OpenType features. Arabic
//! letters therefore use the Unicode presentation forms the table carries;
//! scripts that need richer shaping still render their base letters.

use alloc::borrow::ToOwned;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::glyphs::{advance_units, glyph, glyph_or_replacement};

/// One glyph placed on a line, with the Unicode character it came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ShapedGlyph {
    /// Code point whose bitmap to draw (may be an Arabic presentation form).
    pub(crate) glyph: char,
    /// Original Unicode character for `/ToUnicode` and `/ActualText`.
    pub(crate) source: char,
    /// Advance in font units; zero for combining marks.
    pub(crate) advance: i64,
}

/// A base glyph and any combining marks drawn over it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Cluster {
    pub(crate) base: ShapedGlyph,
    pub(crate) marks: Vec<ShapedGlyph>,
}

impl Cluster {
    pub(crate) fn width(&self) -> i64 {
        self.base.advance
    }
}

/// Whether a character is a format control or variation selector that must
/// not be drawn or mapped to a placeholder glyph.
pub(crate) fn is_ignorable(character: char) -> bool {
    let code = u32::from(character);
    character == '\u{200B}'
        || character == '\u{200C}'
        || character == '\u{200D}'
        || character == '\u{FEFF}'
        || (0xFE00..=0xFE0F).contains(&code)
        || (0xE0100..=0xE01EF).contains(&code)
        || is_format_control(character)
}

/// Whether a character is an emoji skin-tone modifier.
pub(crate) fn is_emoji_modifier(character: char) -> bool {
    (0x1F3FB..=0x1F3FF).contains(&u32::from(character))
}

/// Whether a character is a zero-advance combining mark.
pub(crate) fn is_zero_width(character: char) -> bool {
    let code = u32::from(character);
    is_emoji_modifier(character)
        || (0x0300..=0x036F).contains(&code)
        || (0x0483..=0x0489).contains(&code)
        || (0x0591..=0x05BD).contains(&code)
        || (0x05BF..=0x05C7).contains(&code)
        || (0x0610..=0x061A).contains(&code)
        || (0x064B..=0x065F).contains(&code)
        || (0x0670..=0x0670).contains(&code)
        || (0x06D6..=0x06ED).contains(&code)
        || (0x0711..=0x0711).contains(&code)
        || (0x0730..=0x074A).contains(&code)
        || (0x07A6..=0x07B0).contains(&code)
        || (0x0900..=0x0903).contains(&code)
        || (0x093A..=0x094F).contains(&code)
        || (0x0951..=0x0957).contains(&code)
        || (0x0962..=0x0963).contains(&code)
        || (0x0981..=0x0983).contains(&code)
        || (0x09BC..=0x09CD).contains(&code)
        || (0x0A00..=0x0A03).contains(&code)
        || (0x0A3C..=0x0A51).contains(&code)
        || (0x0A70..=0x0A71).contains(&code)
        || (0x0B82..=0x0B82).contains(&code)
        || (0x0BC0..=0x0BCD).contains(&code)
        || (0x0E31..=0x0E31).contains(&code)
        || (0x0E34..=0x0E3A).contains(&code)
        || (0x0E47..=0x0E4E).contains(&code)
        || (0x0EB1..=0x0EB1).contains(&code)
        || (0x0EB4..=0x0EBC).contains(&code)
        || (0x0EC8..=0x0ECD).contains(&code)
        || (0x102B..=0x103E).contains(&code)
        || (0x1AB0..=0x1AFF).contains(&code)
        || (0x1DC0..=0x1DFF).contains(&code)
        || (0x20D0..=0x20FF).contains(&code)
        || (0xFE20..=0xFE2F).contains(&code)
}

/// Whether `character` belongs to a right-to-left script block.
pub(crate) fn is_rtl(character: char) -> bool {
    let code = u32::from(character);
    (0x0590..=0x08FF).contains(&code)
        || (0xFB1D..=0xFDFF).contains(&code)
        || (0xFE70..=0xFEFF).contains(&code)
        || (0x10800..=0x10FFF).contains(&code)
        || (0x1E800..=0x1EFFF).contains(&code)
}

/// Arabic contextual forms: `(isolated, final, initial, medial)`.
///
/// The final and initial slots that equal the base letter mean the letter
/// cannot join on that side. This covers the Arabic block's joining letters;
/// the additional Persian/Urdu letters use the same presentation forms.
fn arabic_forms(character: char) -> Option<(char, char, char, char)> {
    let forms = match character {
        '\u{0621}' => ('\u{FE80}', '\u{0621}', '\u{0621}', '\u{0621}'),
        '\u{0622}' => ('\u{FE81}', '\u{FE82}', '\u{0622}', '\u{0622}'),
        '\u{0623}' => ('\u{FE83}', '\u{FE84}', '\u{0623}', '\u{0623}'),
        '\u{0624}' => ('\u{FE85}', '\u{FE86}', '\u{0624}', '\u{0624}'),
        '\u{0625}' => ('\u{FE87}', '\u{FE88}', '\u{0625}', '\u{0625}'),
        '\u{0626}' => ('\u{FE89}', '\u{FE8A}', '\u{FE8B}', '\u{FE8C}'),
        '\u{0627}' => ('\u{FE8D}', '\u{FE8E}', '\u{0627}', '\u{0627}'),
        '\u{0628}' => ('\u{FE8F}', '\u{FE90}', '\u{FE91}', '\u{FE92}'),
        '\u{0629}' => ('\u{FE93}', '\u{FE94}', '\u{0629}', '\u{0629}'),
        '\u{062A}' => ('\u{FE95}', '\u{FE96}', '\u{FE97}', '\u{FE98}'),
        '\u{062B}' => ('\u{FE99}', '\u{FE9A}', '\u{FE9B}', '\u{FE9C}'),
        '\u{062C}' => ('\u{FE9D}', '\u{FE9E}', '\u{FE9F}', '\u{FEA0}'),
        '\u{062D}' => ('\u{FEA1}', '\u{FEA2}', '\u{FEA3}', '\u{FEA4}'),
        '\u{062E}' => ('\u{FEA5}', '\u{FEA6}', '\u{FEA7}', '\u{FEA8}'),
        '\u{062F}' => ('\u{FEA9}', '\u{FEAA}', '\u{062F}', '\u{062F}'),
        '\u{0630}' => ('\u{FEAB}', '\u{FEAC}', '\u{0630}', '\u{0630}'),
        '\u{0631}' => ('\u{FEAD}', '\u{FEAE}', '\u{0631}', '\u{0631}'),
        '\u{0632}' => ('\u{FEAF}', '\u{FEB0}', '\u{0632}', '\u{0632}'),
        '\u{0633}' => ('\u{FEB1}', '\u{FEB2}', '\u{FEB3}', '\u{FEB4}'),
        '\u{0634}' => ('\u{FEB5}', '\u{FEB6}', '\u{FEB7}', '\u{FEB8}'),
        '\u{0635}' => ('\u{FEB9}', '\u{FEBA}', '\u{FEBB}', '\u{FEBC}'),
        '\u{0636}' => ('\u{FEBD}', '\u{FEBE}', '\u{FEBF}', '\u{FEC0}'),
        '\u{0637}' => ('\u{FEC1}', '\u{FEC2}', '\u{FEC3}', '\u{FEC4}'),
        '\u{0638}' => ('\u{FEC5}', '\u{FEC6}', '\u{FEC7}', '\u{FEC8}'),
        '\u{0639}' => ('\u{FEC9}', '\u{FECA}', '\u{FECB}', '\u{FECC}'),
        '\u{063A}' => ('\u{FECD}', '\u{FECE}', '\u{FECF}', '\u{FED0}'),
        '\u{0641}' => ('\u{FED1}', '\u{FED2}', '\u{FED3}', '\u{FED4}'),
        '\u{0642}' => ('\u{FED5}', '\u{FED6}', '\u{FED7}', '\u{FED8}'),
        '\u{0643}' => ('\u{FED9}', '\u{FEDA}', '\u{FEDB}', '\u{FEDC}'),
        '\u{0644}' => ('\u{FEDD}', '\u{FEDE}', '\u{FEDF}', '\u{FEE0}'),
        '\u{0645}' => ('\u{FEE1}', '\u{FEE2}', '\u{FEE3}', '\u{FEE4}'),
        '\u{0646}' => ('\u{FEE5}', '\u{FEE6}', '\u{FEE7}', '\u{FEE8}'),
        '\u{0647}' => ('\u{FEE9}', '\u{FEEA}', '\u{FEEB}', '\u{FEEC}'),
        '\u{0648}' => ('\u{FEED}', '\u{FEEE}', '\u{0648}', '\u{0648}'),
        '\u{0649}' => ('\u{FEEF}', '\u{FEF0}', '\u{FBE8}', '\u{FBE9}'),
        '\u{064A}' => ('\u{FEF1}', '\u{FEF2}', '\u{FEF3}', '\u{FEF4}'),
        '\u{067E}' => ('\u{FB56}', '\u{FB57}', '\u{FB58}', '\u{FB59}'),
        '\u{0686}' => ('\u{FB7A}', '\u{FB7B}', '\u{FB7C}', '\u{FB7D}'),
        '\u{0698}' => ('\u{FB8A}', '\u{FB8B}', '\u{0698}', '\u{0698}'),
        '\u{06A9}' => ('\u{FB8E}', '\u{FB8F}', '\u{FB90}', '\u{FB91}'),
        '\u{06AF}' => ('\u{FB92}', '\u{FB93}', '\u{FB94}', '\u{FB95}'),
        '\u{06CC}' => ('\u{FBFC}', '\u{FBFD}', '\u{FBFE}', '\u{FBFF}'),
        _ => return None,
    };
    Some(forms)
}

fn can_join_previous(character: char) -> bool {
    arabic_forms(character).is_some_and(|(_, fin, _, _)| fin != character)
}

fn can_join_next(character: char) -> bool {
    arabic_forms(character).is_some_and(|(_, _, init, _)| init != character)
}

/// Build the glyph clusters for one line of text.
pub(crate) fn shape_line(text: &str) -> Vec<Cluster> {
    let chars: Vec<char> = text.chars().collect();
    let mut clusters: Vec<Cluster> = Vec::new();
    for (index, &character) in chars.iter().enumerate() {
        if character == '\n' || character == '\r' || is_ignorable(character) {
            continue;
        }
        if is_zero_width(character) {
            let mark = ShapedGlyph {
                glyph: character,
                source: character,
                advance: 0,
            };
            if let Some(cluster) = clusters.last_mut() {
                cluster.marks.push(mark);
            } else {
                clusters.push(Cluster {
                    base: mark,
                    marks: Vec::new(),
                });
            }
            continue;
        }
        let mut chosen = character;
        if let Some((isolated, final_form, initial, medial)) = arabic_forms(character) {
            let previous = previous_base(&chars, index);
            let next = next_base(&chars, index);
            let joins_before = previous.is_some_and(can_join_next) && can_join_previous(character);
            let joins_after = next.is_some_and(can_join_previous) && can_join_next(character);
            let form = match (joins_before, joins_after) {
                (true, true) => medial,
                (true, false) => final_form,
                (false, true) => initial,
                (false, false) => isolated,
            };
            if glyph(form).is_some() {
                chosen = form;
            }
        }
        let glyph = glyph_or_replacement(chosen);
        let Some(glyph) = glyph else { continue };
        let advance = advance_units(glyph);
        clusters.push(Cluster {
            base: ShapedGlyph {
                glyph: chosen,
                source: character,
                advance,
            },
            marks: Vec::new(),
        });
    }
    reorder_bidi(clusters)
}

fn is_format_control(character: char) -> bool {
    matches!(
        character,
        '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{00AD}'
    )
}

fn previous_base(chars: &[char], index: usize) -> Option<char> {
    chars[..index]
        .iter()
        .rev()
        .copied()
        .find(|&character| !is_zero_width(character) && !is_ignorable(character))
}

fn next_base(chars: &[char], index: usize) -> Option<char> {
    chars[index + 1..]
        .iter()
        .copied()
        .find(|character| !is_zero_width(*character) && !is_ignorable(*character))
}

fn reorder_bidi(clusters: Vec<Cluster>) -> Vec<Cluster> {
    if clusters.is_empty() {
        return clusters;
    }
    let base_rtl = clusters
        .iter()
        .find(|cluster| cluster.base.source.is_alphabetic())
        .is_some_and(|cluster| is_rtl(cluster.base.source));
    let mut runs: Vec<(bool, Vec<Cluster>)> = Vec::new();
    let mut last_rtl = base_rtl;
    for cluster in clusters {
        let rtl = if is_rtl(cluster.base.source) {
            last_rtl = true;
            true
        } else if cluster.base.source.is_alphabetic() {
            last_rtl = false;
            false
        } else {
            last_rtl
        };
        match runs.last_mut() {
            Some((run_rtl, run)) if *run_rtl == rtl => run.push(cluster),
            _ => runs.push((rtl, vec![cluster])),
        }
    }
    if base_rtl {
        runs.reverse();
    }
    let mut out = Vec::new();
    for (rtl, mut run) in runs {
        if rtl {
            run.reverse();
        }
        out.extend(run);
    }
    out
}

/// Width of one character in points at `font_size`.
pub(crate) fn char_width(character: char, font_size: f64) -> f64 {
    if is_zero_width(character) || is_ignorable(character) {
        return 0.0;
    }
    glyph(character)
        .or_else(|| crate::unicode_font::glyphs::glyph_or_replacement(character))
        .map_or(0.0, |glyph| {
            #[allow(clippy::cast_precision_loss)]
            {
                advance_units(glyph) as f64 * font_size
                    / crate::unicode_font::glyphs::EM_UNITS as f64
            }
        })
}

/// Width of `text` in PDF font units, excluding line breaks.
pub(crate) fn text_width_units(text: &str) -> i64 {
    shape_line(text).iter().map(Cluster::width).sum()
}

/// Width of `text` in points at `font_size`.
pub(crate) fn text_width(text: &str, font_size: f64) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    {
        text_width_units(text) as f64 * font_size / super::glyphs::EM_UNITS as f64
    }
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
        let mut current_width = 0.0_f64;
        for character in paragraph.chars() {
            if character == '\r' {
                continue;
            }
            let advance = if is_zero_width(character) || is_ignorable(character) {
                0.0
            } else {
                super::glyphs::glyph(character)
                    .or_else(|| super::glyphs::glyph(super::glyphs::REPLACEMENT))
                    .map_or(0.0, |glyph| {
                        #[allow(clippy::cast_precision_loss)]
                        {
                            advance_units(glyph) as f64 * font_size / super::glyphs::EM_UNITS as f64
                        }
                    })
            };
            if !current.is_empty() && max_width > 0.0 && current_width + advance > max_width {
                if let Some(space) = current.rfind(' ') {
                    let tail = current[space + 1..].to_owned();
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
    use super::{is_ignorable, is_zero_width, shape_line};

    #[test]
    fn zero_width_joiners_and_variation_selectors_are_not_glyphs() {
        let clusters = shape_line("ب\u{200D}ت a\u{200B}b\u{FE0F}");
        assert_eq!(clusters.len(), 5, "{clusters:?}");
        assert!(
            clusters
                .iter()
                .all(|cluster| !is_ignorable(cluster.base.source))
        );
        assert!(
            clusters
                .iter()
                .all(|cluster| cluster.marks.iter().all(|mark| !is_ignorable(mark.source)))
        );
    }

    #[test]
    fn supplementary_selectors_are_ignored_and_modifiers_join_the_base() {
        for code in 0xE0100..=0xE01EF {
            assert!(is_ignorable(char::from_u32(code).unwrap()));
        }
        for code in 0x1F3FB..=0x1F3FF {
            assert!(is_zero_width(char::from_u32(code).unwrap()));
        }

        let clusters = shape_line("😀\u{1F3FD}\u{E0100}");
        assert_eq!(clusters.len(), 1, "{clusters:?}");
        assert_eq!(clusters[0].base.source, '😀');
        assert_eq!(clusters[0].marks.len(), 1, "{clusters:?}");
        assert_eq!(clusters[0].marks[0].source, '\u{1F3FD}');
        assert_eq!(clusters[0].marks[0].advance, 0);
        assert_eq!(clusters[0].width(), clusters[0].base.advance);
    }
}

//! Simple-font encodings: code → character mapping (§9.6, §D.2).
//!
//! Text extraction and rendering both need the same mapping, so it lives here
//! instead of inside the content-stream interpreter: `StandardEncoding`,
//! `WinAnsiEncoding`, a font's `/Encoding` name or dictionary with
//! `/BaseEncoding` and `/Differences`, and glyph-name lookup for the
//! differences array.

use alloc::vec;
use alloc::vec::Vec;

use crate::error::{Error, Result};
use crate::object::Object;

/// A simple font's code → character table, one entry per byte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Encoding {
    table: Vec<Option<char>>,
}

impl Default for Encoding {
    fn default() -> Self {
        Self::standard()
    }
}

impl Encoding {
    fn from_table(table: Vec<Option<char>>) -> Self {
        Self { table }
    }

    /// `StandardEncoding`: ASCII with the two quote glyphs in their Adobe
    /// positions (§D.2).
    pub fn standard() -> Self {
        Self::from_table(standard_encoding())
    }

    /// `WinAnsiEncoding`: Latin-1 with the Windows-1252 punctuation block.
    pub fn win_ansi() -> Self {
        Self::from_table(win_ansi_encoding())
    }

    /// A base encoding by its `/Encoding` name; unknown names fall back to
    /// `StandardEncoding`.
    pub fn from_name(name: &[u8]) -> Self {
        Self::from_table(base_encoding(name))
    }

    /// Build the encoding of a font dictionary's `/Encoding` entry.
    ///
    /// `None` means the font has no `/Encoding` and gets `StandardEncoding`.
    /// Indirect values must be resolved by the caller; `/Differences` arrays
    /// must be resolved too and can be applied with
    /// [`Encoding::apply_differences`].
    pub fn from_object(object: Option<&Object>) -> Result<Self> {
        match object {
            None | Some(Object::Null) => Ok(Self::standard()),
            Some(Object::Name(name)) => Ok(Self::from_name(name)),
            Some(Object::Dictionary(dict)) => {
                let mut encoding = match dict.get(b"BaseEncoding") {
                    Some(Object::Name(base)) => Self::from_name(base),
                    _ => Self::standard(),
                };
                if let Some(Object::Array(items)) = dict.get(b"Differences") {
                    encoding.apply_differences(items)?;
                }
                Ok(encoding)
            }
            Some(_) => Err(Error::Malformed {
                what: "/Encoding must be a name or a dictionary",
                offset: None,
            }),
        }
    }

    /// Apply a `/Differences` array: code numbers followed by glyph names.
    pub fn apply_differences(&mut self, items: &[Object]) -> Result<()> {
        if items.len() > 4096 {
            return Err(Error::TooMany {
                what: "/Differences entries",
                limit: 4096,
            });
        }
        let mut code = 0_usize;
        for item in items {
            match item {
                Object::Integer(value) => {
                    code = usize::try_from(*value).map_err(|_| Error::Malformed {
                        what: "/Differences code must be a non-negative integer",
                        offset: None,
                    })?;
                }
                Object::Name(glyph) => {
                    if code < self.table.len() {
                        self.table[code] = glyph_name_character(glyph);
                    }
                    code += 1;
                }
                _ => {
                    return Err(Error::Malformed {
                        what: "/Differences entries must be integers or names",
                        offset: None,
                    });
                }
            }
        }
        Ok(())
    }

    /// The character for `code`, when the encoding maps it.
    pub fn character(&self, code: u8) -> Option<char> {
        self.table.get(usize::from(code)).copied().flatten()
    }

    /// How many codes the encoding maps, for tests and diagnostics.
    pub fn len(&self) -> usize {
        self.table
            .iter()
            .filter(|character| character.is_some())
            .count()
    }

    /// Whether the encoding maps no codes at all.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// The character a glyph name stands for, for `/Differences` arrays.
///
/// Covers Latin punctuation and accented letters; unknown names are skipped
/// rather than guessed.
pub fn glyph_name_character(name: &[u8]) -> Option<char> {
    glyph_name_character_lookup(name)
}

/// The code point `byte` stands for in PDFDocEncoding (Annex D, Table D.2),
/// or `None` when the encoding does not define it.
///
/// PDFDocEncoding is PDF's own text encoding for string objects — form field
/// values, metadata, annotation content. The table is byte-level: unlike the
/// font encodings above it is not a reading of glyph codes but a mapping of
/// the string's own bytes.
pub fn pdfdoc_character(byte: u8) -> Option<char> {
    match byte {
        // The control range 0x09–0x0D and 0x20–0x7E, and 0xA1–0xFF outside
        // the soft hyphen, are the characters with those code points.
        0x09 | 0x0a | 0x0d | 0x20..=0x7e => Some(char::from(byte)),
        0xa1..=0xff if byte != 0xad => Some(char::from(byte)),
        // The eight accent marks the table places in the control range.
        0x18 => Some('\u{02D8}'),
        0x19 => Some('\u{02C7}'),
        0x1a => Some('\u{02C6}'),
        0x1b => Some('\u{02D9}'),
        0x1c => Some('\u{02DD}'),
        0x1d => Some('\u{02DB}'),
        0x1e => Some('\u{02DA}'),
        0x1f => Some('\u{02DC}'),
        // The punctuation and ligature block 0x80–0x9E, and the euro sign.
        0x80 => Some('\u{2022}'),
        0x81 => Some('\u{2020}'),
        0x82 => Some('\u{2021}'),
        0x83 => Some('\u{2026}'),
        0x84 => Some('\u{2014}'),
        0x85 => Some('\u{2013}'),
        0x86 => Some('\u{0192}'),
        0x87 => Some('\u{2044}'),
        0x88 => Some('\u{2039}'),
        0x89 => Some('\u{203A}'),
        0x8a => Some('\u{2212}'),
        0x8b => Some('\u{2030}'),
        0x8c => Some('\u{201E}'),
        0x8d => Some('\u{201C}'),
        0x8e => Some('\u{201D}'),
        0x8f => Some('\u{2018}'),
        0x90 => Some('\u{2019}'),
        0x91 => Some('\u{201A}'),
        0x92 => Some('\u{2122}'),
        0x93 => Some('\u{FB01}'),
        0x94 => Some('\u{FB02}'),
        0x95 => Some('\u{0141}'),
        0x96 => Some('\u{0152}'),
        0x97 => Some('\u{0160}'),
        0x98 => Some('\u{0178}'),
        0x99 => Some('\u{017D}'),
        0x9a => Some('\u{0131}'),
        0x9b => Some('\u{0142}'),
        0x9c => Some('\u{0153}'),
        0x9d => Some('\u{0161}'),
        0x9e => Some('\u{017E}'),
        0xa0 => Some('\u{20AC}'),
        _ => None,
    }
}

/// The code point a character is written as in PDFDocEncoding, if there is
/// one: `None` when the character has no single-byte form.
///
/// The Table D.2 block is not the identity — 0x80 stands for U+2022, not
/// U+0080 — so the table is searched rather than the byte assumed.
pub fn pdfdoc_code_point(character: char) -> Option<u8> {
    (0x00_u8..=0xFF).find(|byte| pdfdoc_character(*byte) == Some(character))
}

/// Decode PDF string bytes as text: PDFDocEncoding unless the bytes are
/// UTF-16BE behind a byte order mark (7.9.2).
///
/// The BOM rule is symmetric with [`crate::PdfString::text_value`] on the
/// write side: a string that starts with `FE FF` is read as UTF-16BE code
/// units, and anything else is read byte by byte through Table D.2. A unit
/// this Rust build cannot represent becomes U+FFFD, the replacement
/// character, rather than failing the read.
pub fn pdfdoc_decode(bytes: &[u8]) -> alloc::string::String {
    let mut text = alloc::string::String::with_capacity(bytes.len());
    if bytes.starts_with(&[0xFE, 0xFF]) {
        for unit in bytes[2..].chunks(2) {
            let unit = if unit.len() == 2 {
                u16::from_be_bytes([unit[0], unit[1]])
            } else {
                // A trailing odd byte is not a unit; it is dropped, the same
                // leniency a reader gives a truncated file.
                continue;
            };
            text.push(core::char::from_u32(u32::from(unit)).unwrap_or('\u{FFFD}'));
        }
        return text;
    }
    for &byte in bytes {
        match pdfdoc_character(byte) {
            Some(character) => text.push(character),
            None => text.push('\u{FFFD}'),
        }
    }
    text
}

/// Encode `text` as PDF string bytes: PDFDocEncoding when every character
/// has a byte for it, UTF-16BE behind a BOM otherwise (7.9.2.2).
///
/// A BOM-prefixed string is read back as UTF-16 by every conforming reader,
/// so this is the one encoding that survives arbitrary text; a string the
/// caller already wrote as UTF-16 itself keeps its bytes and gains a second
/// BOM only when it lacks one.
pub fn pdfdoc_encode(text: &str) -> alloc::vec::Vec<u8> {
    let mut bytes = alloc::vec::Vec::with_capacity(text.len());
    let mut plain = true;
    for character in text.chars() {
        match pdfdoc_code_point(character) {
            Some(byte) => bytes.push(byte),
            None => {
                plain = false;
                break;
            }
        }
    }
    if plain {
        return bytes;
    }
    let mut out = vec![0xFE, 0xFF];
    for unit in text.encode_utf16() {
        out.extend_from_slice(&unit.to_be_bytes());
    }
    out
}

/// The ASCII part of `StandardEncoding` (§D.2), which is what almost every
/// simple font uses for its codes 32–126.
fn standard_encoding() -> Vec<Option<char>> {
    let mut encoding = vec![None; 256];
    for code in 32_u8..=126 {
        encoding[usize::from(code)] = Some(char::from(code));
    }
    encoding[0x27] = Some('\u{2019}'); // quoteright
    encoding[0x60] = Some('\u{2018}'); // quoteleft
    encoding
}

/// `WinAnsiEncoding` is Latin-1 with the `0x80..=0x9F` range replaced by the
/// Windows-1252 punctuation block (§D.2).
fn win_ansi_encoding() -> Vec<Option<char>> {
    let mut encoding = vec![None; 256];
    for code in 0_u8..=255 {
        encoding[usize::from(code)] = match code {
            0x80 => Some('\u{20AC}'),
            0x82 => Some('\u{201A}'),
            0x83 => Some('\u{0192}'),
            0x84 => Some('\u{201E}'),
            0x85 => Some('\u{2026}'),
            0x86 => Some('\u{2020}'),
            0x87 => Some('\u{2021}'),
            0x88 => Some('\u{02C6}'),
            0x89 => Some('\u{2030}'),
            0x8A => Some('\u{0160}'),
            0x8B => Some('\u{2039}'),
            0x8C => Some('\u{0152}'),
            0x8E => Some('\u{017D}'),
            0x91 => Some('\u{2018}'),
            0x92 => Some('\u{2019}'),
            0x93 => Some('\u{201C}'),
            0x94 => Some('\u{201D}'),
            0x95 => Some('\u{2022}'),
            0x96 => Some('\u{2013}'),
            0x97 => Some('\u{2014}'),
            0x98 => Some('\u{02DC}'),
            0x99 => Some('\u{2122}'),
            0x9A => Some('\u{0161}'),
            0x9B => Some('\u{203A}'),
            0x9C => Some('\u{0153}'),
            0x9E => Some('\u{017E}'),
            0x9F => Some('\u{0178}'),
            0x81 | 0x8D | 0x8F | 0x90 | 0x9D => None,
            _ => Some(char::from(code)),
        };
    }
    encoding
}

/// `MacRomanEncoding` (Annex D.2): ASCII keeps its characters (including the
/// straight apostrophe, unlike StandardEncoding's quoteright), and the upper
/// half is the PDF Mac Roman table, which differs from Mac OS Roman in two
/// documented places: 0xCA is `space` and 0xDB is `currency` (U+00A4).
fn mac_roman_encoding() -> Vec<Option<char>> {
    const HIGH: [Option<char>; 128] = [
        Some('\u{00C4}'),
        Some('\u{00C5}'),
        Some('\u{00C7}'),
        Some('\u{00C9}'),
        Some('\u{00D1}'),
        Some('\u{00D6}'),
        Some('\u{00DC}'),
        Some('\u{00E1}'),
        Some('\u{00E0}'),
        Some('\u{00E2}'),
        Some('\u{00E4}'),
        Some('\u{00E3}'),
        Some('\u{00E5}'),
        Some('\u{00E7}'),
        Some('\u{00E9}'),
        Some('\u{00E8}'),
        Some('\u{00EA}'),
        Some('\u{00EB}'),
        Some('\u{00ED}'),
        Some('\u{00EC}'),
        Some('\u{00EE}'),
        Some('\u{00EF}'),
        Some('\u{00F1}'),
        Some('\u{00F3}'),
        Some('\u{00F2}'),
        Some('\u{00F4}'),
        Some('\u{00F6}'),
        Some('\u{00F5}'),
        Some('\u{00FA}'),
        Some('\u{00F9}'),
        Some('\u{00FB}'),
        Some('\u{00FC}'),
        Some('\u{2020}'),
        Some('\u{00B0}'),
        Some('\u{00A2}'),
        Some('\u{00A3}'),
        Some('\u{00A7}'),
        Some('\u{2022}'),
        Some('\u{00B6}'),
        Some('\u{00DF}'),
        Some('\u{00AE}'),
        Some('\u{00A9}'),
        Some('\u{2122}'),
        Some('\u{00B4}'),
        Some('\u{00A8}'),
        Some('\u{2260}'),
        Some('\u{00C6}'),
        Some('\u{00D8}'),
        Some('\u{221E}'),
        Some('\u{00B1}'),
        Some('\u{2264}'),
        Some('\u{2265}'),
        Some('\u{00A5}'),
        Some('\u{00B5}'),
        Some('\u{2202}'),
        Some('\u{2211}'),
        Some('\u{220F}'),
        Some('\u{03C0}'),
        Some('\u{222B}'),
        Some('\u{00AA}'),
        Some('\u{00BA}'),
        Some('\u{2126}'),
        Some('\u{00E6}'),
        Some('\u{00F8}'),
        Some('\u{00BF}'),
        Some('\u{00A1}'),
        Some('\u{00AC}'),
        Some('\u{221A}'),
        Some('\u{0192}'),
        Some('\u{2248}'),
        Some('\u{2206}'),
        Some('\u{00AB}'),
        Some('\u{00BB}'),
        Some('\u{2026}'),
        Some('\u{0020}'),
        Some('\u{00C0}'),
        Some('\u{00C3}'),
        Some('\u{00D5}'),
        Some('\u{0152}'),
        Some('\u{0153}'),
        Some('\u{2013}'),
        Some('\u{2014}'),
        Some('\u{201C}'),
        Some('\u{201D}'),
        Some('\u{2018}'),
        Some('\u{2019}'),
        Some('\u{00F7}'),
        Some('\u{25CA}'),
        Some('\u{00FF}'),
        Some('\u{0178}'),
        Some('\u{2044}'),
        Some('\u{00A4}'),
        Some('\u{2039}'),
        Some('\u{203A}'),
        Some('\u{FB01}'),
        Some('\u{FB02}'),
        Some('\u{2021}'),
        Some('\u{00B7}'),
        Some('\u{201A}'),
        Some('\u{201E}'),
        Some('\u{2030}'),
        Some('\u{00C2}'),
        Some('\u{00CA}'),
        Some('\u{00C1}'),
        Some('\u{00CB}'),
        Some('\u{00C8}'),
        Some('\u{00CD}'),
        Some('\u{00CE}'),
        Some('\u{00CF}'),
        Some('\u{00CC}'),
        Some('\u{00D3}'),
        Some('\u{00D4}'),
        Some('\u{F8FF}'),
        Some('\u{00D2}'),
        Some('\u{00DA}'),
        Some('\u{00DB}'),
        Some('\u{00D9}'),
        Some('\u{0131}'),
        Some('\u{02C6}'),
        Some('\u{02DC}'),
        Some('\u{00AF}'),
        Some('\u{02D8}'),
        Some('\u{02D9}'),
        Some('\u{02DA}'),
        Some('\u{00B8}'),
        Some('\u{02DD}'),
        Some('\u{02DB}'),
        Some('\u{02C7}'),
    ];
    let mut encoding = vec![None; 256];
    for code in 32_u8..=126 {
        encoding[usize::from(code)] = Some(char::from(code));
    }
    for (offset, character) in HIGH.iter().enumerate() {
        encoding[0x80 + offset] = *character;
    }
    encoding
}

fn base_encoding(name: &[u8]) -> Vec<Option<char>> {
    match name {
        b"WinAnsiEncoding" => win_ansi_encoding(),
        b"MacRomanEncoding" => mac_roman_encoding(),
        b"PDFDocEncoding" => (0_u16..=255)
            .map(|byte| pdfdoc_character(byte as u8))
            .collect(),
        b"StandardEncoding" => standard_encoding(),
        _ => standard_encoding(),
    }
}

/// Glyph names to characters, for `/Differences` arrays.
///
/// Covers the Latin punctuation and accented letters that real documents use;
/// anything else is skipped rather than guessed.
fn glyph_name_character_lookup(name: &[u8]) -> Option<char> {
    if name.len() == 1 {
        return Some(char::from(name[0]));
    }
    let name = core::str::from_utf8(name).ok()?;
    let named = match name {
        "space" => ' ',
        "exclam" => '!',
        "quotedbl" => '"',
        "numbersign" => '#',
        "dollar" => '$',
        "percent" => '%',
        "ampersand" => '&',
        "quotesingle" => '\'',
        "parenleft" => '(',
        "parenright" => ')',
        "asterisk" => '*',
        "plus" => '+',
        "comma" => ',',
        "hyphen" => '-',
        "period" => '.',
        "slash" => '/',
        "colon" => ':',
        "semicolon" => ';',
        "less" => '<',
        "equal" => '=',
        "greater" => '>',
        "question" => '?',
        "at" => '@',
        "bracketleft" => '[',
        "backslash" => '\\',
        "bracketright" => ']',
        "asciicircum" => '^',
        "underscore" => '_',
        "grave" => '`',
        "braceleft" => '{',
        "bar" => '|',
        "braceright" => '}',
        "asciitilde" => '~',
        "bullet" => '\u{2022}',
        "endash" => '\u{2013}',
        "emdash" => '\u{2014}',
        "quoteleft" => '\u{2018}',
        "quoteright" => '\u{2019}',
        "quotedblleft" => '\u{201C}',
        "quotedblright" => '\u{201D}',
        "ellipsis" => '\u{2026}',
        "dagger" => '\u{2020}',
        "daggerdbl" => '\u{2021}',
        "section" => '\u{00A7}',
        "paragraph" => '\u{00B6}',
        "degree" => '\u{00B0}',
        "plusminus" => '\u{00B1}',
        "multiply" => '\u{00D7}',
        "divide" => '\u{00F7}',
        "copyright" => '\u{00A9}',
        "registered" => '\u{00AE}',
        "trademark" => '\u{2122}',
        "eacute" => '\u{00E9}',
        "egrave" => '\u{00E8}',
        "agrave" => '\u{00E0}',
        "ccedilla" => '\u{00E7}',
        "udieresis" => '\u{00FC}',
        "odieresis" => '\u{00F6}',
        "adieresis" => '\u{00E4}',
        "germandbls" => '\u{00DF}',
        "fi" => '\u{FB01}',
        "fl" => '\u{FB02}',
        "zero" => '0',
        "one" => '1',
        "two" => '2',
        "three" => '3',
        "four" => '4',
        "five" => '5',
        "six" => '6',
        "seven" => '7',
        "eight" => '8',
        "nine" => '9',
        _ => {
            // `uniXXXX` and `uXXXX` names carry their code point directly.
            let hex = name
                .strip_prefix("uni")
                .or_else(|| name.strip_prefix('u'))?;
            return char::from_u32(u32::from_str_radix(hex, 16).ok()?);
        }
    };
    Some(named)
}

#[cfg(test)]
mod tests {
    use super::{Encoding, glyph_name_character, pdfdoc_character, pdfdoc_decode, pdfdoc_encode};
    use crate::object::Object;

    #[test]
    fn win_ansi_uses_latin1_outside_the_punctuation_block() {
        let encoding = Encoding::win_ansi();
        assert_eq!(encoding.character(b'A'), Some('A'));
        assert_eq!(encoding.character(0xE9), Some('\u{00E9}'), "e-acute");
        assert_eq!(encoding.character(0x80), Some('\u{20AC}'), "euro");
        assert_eq!(encoding.character(0x95), Some('\u{2022}'), "bullet");
        assert_eq!(encoding.character(0x81), None, "undefined in cp1252");
    }

    #[test]
    fn standard_encoding_is_ascii_with_the_two_quote_names_swapped() {
        let encoding = Encoding::standard();
        assert_eq!(encoding.character(b' '), Some(' '));
        assert_eq!(encoding.character(b'~'), Some('~'));
        assert_eq!(encoding.character(0x27), Some('\u{2019}'));
        assert_eq!(encoding.character(0x60), Some('\u{2018}'));
        assert_eq!(encoding.character(0x00), None);
    }

    #[test]
    fn glyph_names_resolve_to_characters() {
        assert_eq!(glyph_name_character(b"A"), Some('A'));
        assert_eq!(glyph_name_character(b"7"), Some('7'));
        assert_eq!(glyph_name_character(b"bullet"), Some('\u{2022}'));
        assert_eq!(glyph_name_character(b"eacute"), Some('\u{00E9}'));
        assert_eq!(glyph_name_character(b"uni20AC"), Some('\u{20AC}'));
        assert_eq!(glyph_name_character(b"u0041"), Some('A'));
        assert_eq!(glyph_name_character(b"nosuchglyph"), None);
    }

    #[test]
    fn a_font_without_encoding_gets_standard() {
        assert_eq!(
            Encoding::from_object(None).expect("default"),
            Encoding::standard()
        );
        assert_eq!(
            Encoding::from_object(Some(&Object::Name(b"WinAnsiEncoding".to_vec()))).expect("name"),
            Encoding::win_ansi()
        );
    }

    #[test]
    fn differences_replace_codes_and_advance() {
        let mut dict = crate::object::Dictionary::new();
        dict.insert("BaseEncoding", Object::name("WinAnsiEncoding"));
        dict.insert(
            "Differences",
            Object::array([
                Object::Integer(65),
                Object::name("bullet"),
                Object::name("eacute"),
            ]),
        );
        let encoding = Encoding::from_object(Some(&Object::Dictionary(dict))).expect("encoding");
        assert_eq!(encoding.character(65), Some('\u{2022}'));
        assert_eq!(encoding.character(66), Some('\u{00E9}'));
        assert_eq!(
            encoding.character(67),
            Some('C'),
            "unchanged by differences"
        );
        assert!(encoding.len() > 200);
    }

    #[test]
    fn a_bad_encoding_value_is_an_error() {
        assert!(Encoding::from_object(Some(&Object::Integer(1))).is_err());
    }

    #[test]
    fn an_oversized_differences_array_is_refused() {
        let items: Vec<Object> = (0..4097).map(|_| Object::Integer(65)).collect();
        let error = Encoding::win_ansi()
            .apply_differences(&items)
            .expect_err("oversized /Differences is refused");
        assert!(
            matches!(
                error,
                crate::Error::TooMany {
                    what: "/Differences entries",
                    limit: 4096
                }
            ),
            "{error:?}"
        );
    }

    #[test]
    fn mac_roman_covers_the_pdf_table_upper_half() {
        let encoding = Encoding::from_name(b"MacRomanEncoding");
        assert_eq!(encoding.character(0x27), Some('\''), "straight quotesingle");
        assert_eq!(encoding.character(0x7F), None, "undefined");
        assert_eq!(encoding.character(0x80), Some('\u{00C4}'), "Adieresis");
        assert_eq!(encoding.character(0xA5), Some('\u{2022}'), "bullet");
        assert_eq!(encoding.character(0xCA), Some(' '), "PDF Mac Roman space");
        assert_eq!(encoding.character(0xDB), Some('\u{00A4}'), "currency");
        assert_eq!(encoding.character(0xDE), Some('\u{FB01}'), "fi");
        assert_eq!(encoding.character(0xFF), Some('\u{02C7}'), "caron");
    }

    #[test]
    fn pdfdoc_encoding_name_uses_the_pdfdoc_table() {
        let encoding = Encoding::from_name(b"PDFDocEncoding");
        assert_eq!(encoding.character(0x18), Some('\u{02D8}'), "breve");
        assert_eq!(encoding.character(0x80), Some('\u{2022}'), "bullet");
        assert_eq!(encoding.character(0xA0), Some('\u{20AC}'), "euro");
        assert_eq!(encoding.character(0xAD), None, "soft hyphen is undefined");
    }

    #[test]
    fn pdfdoc_round_trips_through_the_table() {
        // ASCII and Latin-1 keep their bytes; the Table D.2 block maps.
        assert_eq!(pdfdoc_encode("Hello"), b"Hello");
        assert_eq!(pdfdoc_encode("café"), b"caf\xe9");
        assert_eq!(pdfdoc_character(0x80), Some('\u{2022}'));
        assert_eq!(pdfdoc_encode("\u{2022}"), vec![0x80]);
        assert_eq!(pdfdoc_decode(&[0x80]), "\u{2022}");
    }

    #[test]
    fn a_character_without_a_pdfdoc_byte_gains_a_utf16_bom() {
        let encoded = pdfdoc_encode("日本語");
        assert_eq!(&encoded[..2], &[0xFE, 0xFF], "the BOM comes first");
        assert_eq!(pdfdoc_decode(&encoded), "日本語");
        // A string that already carries a BOM is read as UTF-16BE.
        assert_eq!(pdfdoc_decode(&[0xFE, 0xFF, 0x00, 0x61]), "a");
    }
}

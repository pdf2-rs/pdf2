//! Simple-font encodings: code → character mapping (§9.6, §D.2).
//!
//! Text extraction and rendering both need the same mapping, so it lives here
//! instead of inside the content-stream interpreter: `StandardEncoding`,
//! `WinAnsiEncoding`, `MacRomanEncoding`, `MacExpertEncoding`, a font's
//! `/Encoding` name or dictionary with `/BaseEncoding` and `/Differences`,
//! and glyph-name lookup for the differences array.

#[path = "encoding/glyph_names.rs"]
mod glyph_names;

use alloc::vec;
use alloc::vec::Vec;
use core::hash::{Hash, Hasher};

use crate::encoding_tables;
use crate::error::{Error, Result};
use crate::object::Object;

#[derive(Debug, Clone)]
enum EncodingTable {
    Static(&'static [Option<char>; 256]),
    Owned(Vec<Option<char>>),
}

impl EncodingTable {
    fn as_slice(&self) -> &[Option<char>] {
        match self {
            Self::Static(table) => table.as_slice(),
            Self::Owned(table) => table,
        }
    }

    fn make_owned(&mut self) -> &mut Vec<Option<char>> {
        if let Self::Static(table) = self {
            *self = Self::Owned(table.to_vec());
        }
        match self {
            Self::Owned(table) => table,
            Self::Static(_) => unreachable!(),
        }
    }
}

/// A simple font's code → character table, one entry per byte.
#[derive(Clone)]
pub struct Encoding {
    table: EncodingTable,
    /// Whether every printable ASCII code `0x20..=0x7E` maps to itself.
    /// The common Latin-1 encodings do; `StandardEncoding` swaps the two
    /// quote codes, and an owned table from `/Differences` is not trusted
    /// without rechecking, so both report `false`.
    ascii_printable_identity: bool,
}

impl core::fmt::Debug for Encoding {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_struct("Encoding")
            .field("table", &self.table.as_slice())
            .finish()
    }
}

impl PartialEq for Encoding {
    fn eq(&self, other: &Self) -> bool {
        self.table.as_slice() == other.table.as_slice()
    }
}

impl Eq for Encoding {}

impl Hash for Encoding {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.table.as_slice().hash(state);
    }
}

impl Default for Encoding {
    fn default() -> Self {
        Self::standard()
    }
}

impl Encoding {
    /// `StandardEncoding`: ASCII with the two quote glyphs in their Adobe
    /// positions (§D.2).
    pub fn standard() -> Self {
        Self {
            table: EncodingTable::Static(&encoding_tables::STANDARD),
            ascii_printable_identity: false,
        }
    }

    /// `WinAnsiEncoding`: Latin-1 with the Windows-1252 punctuation block.
    pub fn win_ansi() -> Self {
        Self {
            table: EncodingTable::Static(&encoding_tables::WIN_ANSI),
            ascii_printable_identity: true,
        }
    }

    /// `MacExpertEncoding`: the expert character set for Type 1 expert
    /// fonts — small caps, old-style figures, inferiors, superiors and
    /// ligatures (§D.4).
    pub fn mac_expert() -> Self {
        Self {
            table: EncodingTable::Static(&encoding_tables::MAC_EXPERT),
            ascii_printable_identity: false,
        }
    }

    /// A base encoding by its `/Encoding` name; unknown names fall back to
    /// `StandardEncoding`.
    pub fn from_name(name: &[u8]) -> Self {
        let (table, ascii_printable_identity) = match name {
            b"WinAnsiEncoding" => (&encoding_tables::WIN_ANSI, true),
            b"MacRomanEncoding" => (&encoding_tables::MAC_ROMAN, true),
            b"MacExpertEncoding" => (&encoding_tables::MAC_EXPERT, false),
            b"PDFDocEncoding" => (&encoding_tables::PDFDOC, true),
            _ => (&encoding_tables::STANDARD, false),
        };
        Self {
            table: EncodingTable::Static(table),
            ascii_printable_identity,
        }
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
        self.ascii_printable_identity = false;
        let table = self.table.make_owned();
        for item in items {
            match item {
                Object::Integer(value) => {
                    code = usize::try_from(*value).map_err(|_| Error::Malformed {
                        what: "/Differences code must be a non-negative integer",
                        offset: None,
                    })?;
                }
                Object::Name(glyph) => {
                    if code < table.len() {
                        table[code] = glyph_name_character(glyph);
                    }
                    code = code.checked_add(1).ok_or(Error::Malformed {
                        what: "/Differences code overflow",
                        offset: None,
                    })?;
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
        self.table
            .as_slice()
            .get(usize::from(code))
            .copied()
            .flatten()
    }

    /// The full code → character table, indexed by the code byte.
    ///
    /// The table always has 256 entries, so a caller holding a `u8` code can
    /// index it directly instead of going through [`Encoding::character`] per
    /// byte of a shown string.
    pub(crate) fn table(&self) -> &[Option<char>] {
        self.table.as_slice()
    }

    /// Whether printable ASCII codes `0x20..=0x7E` all map to themselves.
    pub(crate) fn ascii_printable_identity(&self) -> bool {
        self.ascii_printable_identity
    }

    /// How many codes the encoding maps, for tests and diagnostics.
    pub fn len(&self) -> usize {
        self.table
            .as_slice()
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
pub const fn pdfdoc_character(byte: u8) -> Option<char> {
    match byte {
        // The control range 0x09–0x0D and 0x20–0x7E, and 0xA1–0xFF outside
        // the soft hyphen, are the characters with those code points.
        0x09 | 0x0a | 0x0d | 0x20..=0x7e => Some(byte as char),
        0xa1..=0xff if byte != 0xad => Some(byte as char),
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
/// UTF-16BE behind a byte order mark (7.9.2), or UTF-8 behind its BOM (PDF 2.0).
///
/// The BOM rule is symmetric with [`crate::PdfString::text_value`] on the
/// write side: a string that starts with `FE FF` is read as UTF-16BE code
/// units, `EF BB BF` is read as UTF-8 (ISO 32000-2, 7.9.2.2), and anything
/// else is read byte by byte through Table D.2. A unit this Rust build cannot
/// represent becomes U+FFFD, the replacement character, rather than failing
/// the read.
pub fn pdfdoc_decode(bytes: &[u8]) -> alloc::string::String {
    let mut text = alloc::string::String::with_capacity(bytes.len());
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return alloc::string::String::from_utf8_lossy(&bytes[3..]).into_owned();
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let units = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|unit| u16::from_be_bytes(*unit));
        for unit in core::char::decode_utf16(units) {
            text.push(unit.unwrap_or('\u{FFFD}'));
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

/// Glyph names to characters, for `/Differences` arrays.
///
/// Every single-character name in the Adobe Glyph List resolves through the
/// generated table; `fi`/`fl` keep their ligature code points. The Adobe Glyph
/// List algorithm is followed for the rest (§D.2): a suffix after the first
/// `.` names an alternate and is stripped, an underscore-joined name is resolved
/// component by component (`f_f_i` is `ffi`), and `uniXXXX`/`uXXXX` names carry
/// their code point directly. Unknown names are skipped rather than guessed.
fn glyph_name_character_lookup(name: &[u8]) -> Option<char> {
    if name.len() == 1 {
        return Some(char::from(name[0]));
    }
    let name = core::str::from_utf8(name).ok()?;
    let name = name.split('.').next().unwrap_or(name);
    if let Some(character) = decomposed_name(name) {
        return Some(character);
    }
    resolve_component(name)
}

/// Resolve one AGL name component: a literal ligature name, the generated
/// single-character table, or `uniXXXX`/`uXXXX`.
fn resolve_component(name: &str) -> Option<char> {
    if let Some(character) = literal_ligature(name) {
        return Some(character);
    }
    if let Some(character) = glyph_names::character(name) {
        return Some(character);
    }
    unicode_glyph_name(name)
}

/// The ligature code point for a glyph name, if it names one.
fn literal_ligature(name: &str) -> Option<char> {
    match name {
        "ff" => Some('\u{FB00}'),
        "fi" => Some('\u{FB01}'),
        "fl" => Some('\u{FB02}'),
        "ffi" => Some('\u{FB03}'),
        "ffl" => Some('\u{FB04}'),
        "longs" => Some('\u{017F}'),
        "longst" => Some('\u{FB05}'),
        "st" => Some('\u{FB06}'),
        _ => None,
    }
}

/// An underscore-joined name (`f_f_i`), resolved component by component into
/// the ligature character its concatenation names.
fn decomposed_name(name: &str) -> Option<char> {
    if !name.contains('_') {
        return None;
    }
    let mut joined = [0_u8; 16];
    let mut length = 0;
    for component in name.split('_') {
        let character = resolve_component(component)?;
        let mut encoded = [0_u8; 4];
        let encoded = character.encode_utf8(&mut encoded);
        if length + encoded.len() > joined.len() {
            return None;
        }
        joined[length..length + encoded.len()].copy_from_slice(encoded.as_bytes());
        length += encoded.len();
    }
    let joined = core::str::from_utf8(&joined[..length]).ok()?;
    literal_ligature(joined)
}

/// `uniXXXX` (one four-hex-digit group; multi-group names are sequences this
/// single-character table cannot hold) and `uXXXX`–`uXXXXXX` code points.
fn unicode_glyph_name(name: &str) -> Option<char> {
    if let Some(hex) = name.strip_prefix("uni") {
        if hex.len() != 4 {
            return None;
        }
        return char::from_u32(u32::from_str_radix(hex, 16).ok()?);
    }
    let hex = name.strip_prefix('u')?;
    if !(4..=6).contains(&hex.len()) {
        return None;
    }
    char::from_u32(u32::from_str_radix(hex, 16).ok()?)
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
        assert_eq!(encoding.character(0xA0), Some(' '), "nbspace is space");
        assert_eq!(encoding.character(0xAD), Some('-'), "sfthyphen is hyphen");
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
        assert_eq!(glyph_name_character(b"ff"), Some('\u{FB00}'));
        assert_eq!(glyph_name_character(b"ffi"), Some('\u{FB03}'));
        assert_eq!(glyph_name_character(b"ffl"), Some('\u{FB04}'));
        assert_eq!(glyph_name_character(b"st"), Some('\u{FB06}'));
        assert_eq!(glyph_name_character(b"longst"), Some('\u{FB05}'));
        assert_eq!(glyph_name_character(b"f_f_i"), Some('\u{FB03}'));
        assert_eq!(glyph_name_character(b"s_t"), Some('\u{FB06}'));
        assert_eq!(glyph_name_character(b"A.sc"), Some('A'));
        assert_eq!(glyph_name_character(b"uni0041.alt"), Some('A'));
        assert_eq!(glyph_name_character(b"u1F600"), Some('\u{1F600}'));
        assert_eq!(glyph_name_character(b"uni00660069"), None);
        assert_eq!(glyph_name_character(b"u041"), None);
        assert_eq!(glyph_name_character(b"f_x_i"), None);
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
    fn mac_expert_encoding_maps_the_annex_d4_table() {
        let encoding = Encoding::from_name(b"MacExpertEncoding");
        assert_eq!(encoding, Encoding::mac_expert());
        assert_eq!(encoding.character(0x20), Some(' '), "space");
        assert_eq!(encoding.character(0x21), Some('\u{F721}'), "exclamsmall");
        assert_eq!(encoding.character(0x2C), Some(','), "comma");
        assert_eq!(encoding.character(0x2F), Some('\u{2044}'), "fraction");
        assert_eq!(encoding.character(0x30), Some('\u{F730}'), "zerooldstyle");
        assert_eq!(encoding.character(0x47), Some('\u{00BC}'), "onequarter");
        assert_eq!(encoding.character(0x57), Some('\u{FB01}'), "fi");
        assert_eq!(encoding.character(0x61), Some('\u{F761}'), "Asmall");
        assert_eq!(encoding.character(0x7B), Some('\u{20A1}'), "colonmonetary");
        assert_eq!(encoding.character(0xDA), Some('\u{00B9}'), "onesuperior");
        assert_eq!(encoding.character(0xFB), Some('\u{F6FC}'), "Ringsmall");
        assert_eq!(encoding.character(0x00), None, "undefined");
        assert_eq!(encoding.character(0x41), None, "undefined capital A");
        assert_eq!(encoding.character(0xFF), None, "undefined last code");
    }

    #[test]
    fn mac_expert_differences_override_the_base_table() {
        let mut dict = crate::object::Dictionary::new();
        dict.insert("BaseEncoding", Object::name("MacExpertEncoding"));
        dict.insert(
            "Differences",
            Object::array([
                Object::Integer(0x20),
                Object::name("bullet"),
                Object::name("A"),
                Object::name("Asmall"),
            ]),
        );
        let encoding = Encoding::from_object(Some(&Object::Dictionary(dict))).expect("encoding");
        assert_eq!(encoding.character(0x20), Some('\u{2022}'), "bullet");
        assert_eq!(encoding.character(0x21), Some('A'), "capital A");
        assert_eq!(encoding.character(0x22), Some('\u{F761}'), "Asmall");
        assert_eq!(
            encoding.character(0x23),
            Some('\u{F7A2}'),
            "centoldstyle after the differences"
        );
        assert_eq!(encoding.character(0x30), Some('\u{F730}'), "zerooldstyle");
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

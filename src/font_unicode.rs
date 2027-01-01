//! Public read-only view of a page font's `/ToUnicode` CMap (§9.10.3).
//!
//! [`Document::page_font_unicode_map`] reads the `/ToUnicode` stream of one
//! page font resource and parses it into a [`FontUnicodeMap`]: the declared
//! `codespacerange` bounds plus the `bfchar`/`bfrange` code-to-text entries,
//! with text decoded from UTF-16BE (odd-length destinations as Latin-1).
//! The parse shares the extractor's bounded CMap reader: at most 1,048,576
//! mappings, 65,536 code space ranges, 16 MiB of mapped text and four bytes per
//! code, with malformed streams refused as [`Error::Malformed`] and over-cap
//! ones as [`Error::TooMany`] or [`Error::Malformed`].

use alloc::string::String;
use alloc::vec::Vec;

use crate::cmap::decode_support::{Lexer, Token, pack};
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::Object;
use crate::page_inventory::{check_entries, resolve, resolve_subdict};

/// A declared code space range: width in bytes, low bound, high bound.
type CodeSpaceRange = (u8, u32, u32);

/// One code space range declared by a `/ToUnicode` CMap's `begincodespacerange`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontCodeSpaceRange {
    /// The range's low bound, as a big-endian code value.
    pub low: u32,
    /// The range's high bound, as a big-endian code value.
    pub high: u32,
    /// The code width in bytes, from 1 to 4.
    pub code_bytes: u8,
}

/// One character code mapped to the Unicode text it stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontUnicodeEntry {
    /// The character code value, big-endian.
    pub code: u32,
    /// The code width in bytes, from 1 to 4.
    pub code_bytes: u8,
    /// The mapped Unicode text, decoded from UTF-16BE (or Latin-1 for an
    /// odd-length destination).
    pub text: String,
}

/// Bounded read-only model of a font's `/ToUnicode` mappings.
///
/// `codespace_ranges` holds the `begincodespacerange` entries in stream order.
/// `entries` holds the `bfchar` and `bfrange` mappings sorted by
/// `(code_bytes, code)` with one entry per code: a later declaration replaces
/// an earlier one, matching the crate's text extraction. A `bfrange` with a
/// single destination increments that destination's last byte per code, and an
/// array destination maps each code to its array entry, both as defined by
/// §9.10.3. Unmapped codes are absent rather than guessed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontUnicodeMap {
    /// The declared code space ranges, in stream order.
    pub codespace_ranges: Vec<FontCodeSpaceRange>,
    /// The code-to-text mappings, sorted by `(code_bytes, code)`.
    pub entries: Vec<FontUnicodeEntry>,
}

impl FontUnicodeMap {
    /// The text mapped for `code` at width `code_bytes`, when the CMap maps it.
    ///
    /// The width is part of the key: a two-byte code `0x0041` does not match a
    /// one-byte mapping of `0x41`.
    #[must_use]
    pub fn text(&self, code: u32, code_bytes: u8) -> Option<&str> {
        let key = (code_bytes, code);
        self.entries
            .binary_search_by_key(&key, |entry| (entry.code_bytes, entry.code))
            .ok()
            .map(|index| self.entries[index].text.as_str())
    }

    /// Build the public model from the extractor's parsed map and ranges.
    pub(crate) fn from_cmap(
        cmap: &crate::cmap::ToUnicode,
        codespaces: Vec<CodeSpaceRange>,
    ) -> Self {
        let codespace_ranges = codespaces
            .into_iter()
            .map(|(code_bytes, low, high)| FontCodeSpaceRange {
                low,
                high,
                code_bytes,
            })
            .collect();
        let entries = cmap
            .entries()
            .map(|(code_bytes, code, text)| FontUnicodeEntry {
                code,
                code_bytes,
                text: String::from(text),
            })
            .collect();
        Self {
            codespace_ranges,
            entries,
        }
    }
}

impl Document {
    /// Parse the `/ToUnicode` CMap of one page font resource.
    ///
    /// `resource_name` is the name in the page's effective `/Resources /Font`
    /// (for example `F1`, without the leading slash), covering both simple
    /// fonts and composite (`Type0`) fonts. The stream is decoded through the
    /// document's decryption and filter pipeline and bounded by
    /// [`Document::decoded_limit`].
    ///
    /// Returns `Ok(None)` when the page has no `/Font` resources, the name is
    /// absent or null, the font has no `/ToUnicode` entry, or `/ToUnicode` is
    /// not a stream (for example `/ToUnicode /Identity-H` names an encoding
    /// rather than a map, and is ignored as the text extractor ignores it).
    /// A decodable stream that is not a valid `/ToUnicode` CMap — unterminated
    /// sections, mismatched codespace widths, reversed `bfrange` bounds, a
    /// missing codespace, a mismatched `bfrange` array or an over-cap count —
    /// is refused with [`Error::Malformed`] or [`Error::TooMany`]. A filter or
    /// decoding failure propagates its own error, and so do a non-dictionary
    /// `/Resources /Font` or font entry, more than 4096 font entries, a cyclic
    /// or over-deep indirect reference and an out-of-range page index.
    ///
    /// # Errors
    ///
    /// [`Error::Malformed`], [`Error::TooMany`], [`Error::Limit`] and the
    /// stream decoder's errors for the conditions above.
    pub fn page_font_unicode_map(
        &self,
        index: usize,
        resource_name: &str,
    ) -> Result<Option<FontUnicodeMap>> {
        self.with_page(index, |page| {
            let Some(fonts) = resolve_subdict(
                self,
                page.resources.as_ref(),
                b"Font",
                "a page /Resources /Font dictionary",
            )?
            else {
                return Ok(None);
            };
            check_entries(fonts.len(), "page /Font resource entries")?;
            let Some(value) = fonts
                .iter()
                .find_map(|(name, value)| (name == resource_name.as_bytes()).then_some(value))
            else {
                return Ok(None);
            };
            let dict = match resolve(self, value)? {
                Object::Dictionary(dict) => dict,
                Object::Null => return Ok(None),
                _ => {
                    return Err(Error::malformed(
                        "a page /Resources /Font entry that is not a dictionary",
                    ));
                }
            };
            parse_to_unicode(self, dict.get(b"ToUnicode"))
        })
    }
}

/// Parse the font dictionary's `/ToUnicode` value when it names a stream.
fn parse_to_unicode(document: &Document, value: Option<&Object>) -> Result<Option<FontUnicodeMap>> {
    let Some(value) = value else {
        return Ok(None);
    };
    let data = match value {
        Object::Reference(id) => match document.get_object(*id)? {
            Object::Stream(_) => document.stream_data(*id)?,
            _ => return Ok(None),
        },
        Object::Stream(stream) => document.decode_stream(stream)?,
        _ => return Ok(None),
    };
    let map = crate::cmap::ToUnicode::parse(&data)?;
    let codespaces = codespace_ranges(&data)?;
    Ok(Some(FontUnicodeMap::from_cmap(&map, codespaces)))
}

/// Collect the `begincodespacerange` bounds from a CMap the parser accepted.
///
/// The main parse already validated every section, width and cap; walking the
/// same token stream with the same lexer recovers the declared bounds without
/// widening the extractor's compact map type.
fn codespace_ranges(data: &[u8]) -> Result<Vec<CodeSpaceRange>> {
    let mut ranges = Vec::new();
    let mut lexer = Lexer::new(data);
    while let Some(token) = lexer.next_token()? {
        if !matches!(token, Token::Keyword(keyword) if keyword == b"begincodespacerange") {
            continue;
        }
        loop {
            match lexer.next_token()? {
                None => return Err(Error::malformed("codespacerange without its end")),
                Some(Token::Keyword(keyword)) if keyword == b"endcodespacerange" => break,
                Some(Token::Hex { digits: low, len }) => {
                    let Some(Token::Hex {
                        digits: high,
                        len: high_len,
                    }) = lexer.next_token()?
                    else {
                        return Err(Error::malformed("codespacerange needs a second bound"));
                    };
                    if len != high_len || len == 0 || len > 4 {
                        return Err(Error::malformed(
                            "codespacerange bounds need one width of 1 to 4 bytes",
                        ));
                    }
                    let width = u8::try_from(len).map_err(|_| {
                        Error::malformed("codespacerange bounds need one width of 1 to 4 bytes")
                    })?;
                    ranges.push((width, pack(low), pack(high)));
                }
                Some(_) => return Err(Error::malformed("codespacerange needs a bound")),
            }
        }
    }
    Ok(ranges)
}

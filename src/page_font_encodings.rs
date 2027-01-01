//! Font `/Encoding` dictionary details (§9.6.3, §9.7.5 Table 120).
//!
//! [`Document::page_font_encodings`] reads the `/Encoding` entry of every font
//! in a page's effective `/Resources /Font`, in dictionary order: a
//! predefined encoding name, an encoding dictionary (`/Type /Encoding`,
//! `/BaseEncoding`, `/Differences`) or an embedded CMap stream (`/Type
//! /CMap`, `/CMapName`, `/CIDSystemInfo`, `/WMode`, `/UseCMap`).
//!
//! Reads are bounded like the other page resource readers: indirect reference
//! chains are followed with cycle detection, resource, dictionary and
//! `/Differences` arrays are capped at 4096 entries, and names and text are
//! capped at 4096 bytes. Absent or null entries are reported as `None`; a
//! wrong-typed present value is refused with [`Error::Malformed`] and an
//! over-cap value with [`Error::TooMany`].

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page_inventory::{check_entries, name_text, resolve, resolve_subdict};

/// The predefined base encodings an encoding dictionary may name in
/// `/BaseEncoding` (Table 114).
const BASE_ENCODINGS: [&[u8]; 3] = [
    b"MacRomanEncoding",
    b"MacExpertEncoding",
    b"WinAnsiEncoding",
];

/// One code and glyph name pair from a `/Encoding /Differences` array.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontEncodingDifference {
    /// Character code, `0..=255`.
    pub code: u8,
    /// Glyph name the code maps to, such as `bullet`.
    pub glyph: String,
}

/// A CMap stream's `/CIDSystemInfo` dictionary (§9.7.3 Table 118).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FontCMapSystemInfo {
    /// `/Registry` text string, such as `Adobe`.
    pub registry: Option<String>,
    /// `/Ordering` text string, such as `Identity`.
    pub ordering: Option<String>,
    /// `/Supplement` non-negative integer.
    pub supplement: Option<i64>,
}

/// A CMap stream's `/UseCMap` base CMap (§9.7.5 Table 120).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FontUseCMap {
    /// A predefined CMap name, such as `Identity-H`.
    Name(String),
    /// A stream containing a base CMap; the indirect object id, when the entry
    /// is a reference.
    Stream(Option<ObjectId>),
}

/// Details of a font's embedded CMap stream dictionary (§9.7.5 Table 120).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FontCMapDetail {
    /// `/Type`, validated as `/CMap` when present.
    pub cmap_type: Option<String>,
    /// `/CMapName`.
    pub cmap_name: Option<String>,
    /// `/CIDSystemInfo`.
    pub cid_system_info: Option<FontCMapSystemInfo>,
    /// `/WMode`: `0` horizontal or `1` vertical.
    pub wmode: Option<u8>,
    /// `/UseCMap`: a predefined CMap name or an embedded stream.
    pub use_cmap: Option<FontUseCMap>,
}

/// The `/Encoding` details of one page font resource.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontEncodingDetail {
    /// Font resource name in `/Resources /Font`.
    pub name: String,
    /// The font dictionary's indirect object id, when the resource entry is a
    /// reference.
    pub object: Option<ObjectId>,
    /// `/Type` of an encoding dictionary, validated as `/Encoding` when
    /// present.
    pub encoding_type: Option<String>,
    /// The predefined encoding name when `/Encoding` is a name, such as
    /// `WinAnsiEncoding` or `Identity-H`.
    pub encoding_name: Option<String>,
    /// `/BaseEncoding` of an encoding dictionary, one of `MacRomanEncoding`,
    /// `MacExpertEncoding` or `WinAnsiEncoding`.
    pub base_encoding: Option<String>,
    /// `/Differences` code and glyph name pairs in array order.
    pub differences: Vec<FontEncodingDifference>,
    /// Embedded CMap stream details when `/Encoding` is a stream.
    pub cmap: Option<FontCMapDetail>,
}

impl Document {
    /// Read the `/Encoding` details of every font on page `index`.
    ///
    /// Fonts are visited in the page's effective `/Resources /Font` dictionary
    /// order, one entry per font resource. A null font entry is skipped; a
    /// font without `/Encoding` or with a null `/Encoding` yields an entry
    /// whose encoding fields are absent.
    ///
    /// A name `/Encoding` is reported in `encoding_name` without restricting
    /// it to the simple-font encodings, because a composite font names a
    /// predefined CMap there. An encoding dictionary's `/Type` must be
    /// `/Encoding` and its `/BaseEncoding` must be `MacRomanEncoding`,
    /// `MacExpertEncoding` or `WinAnsiEncoding` when present; `/Differences`
    /// holds integer codes `0..=255` each followed by one or more glyph
    /// names. An embedded CMap stream's `/Type` must be `/CMap`, `/CMapName`
    /// a name, `/CIDSystemInfo` a dictionary with string `/Registry` and
    /// `/Ordering` and non-negative integer `/Supplement`, `/WMode` `0` or
    /// `1`, and `/UseCMap` a name or a stream. Absent or null entries are
    /// reported as `None`.
    ///
    /// An absent `/Font` resource dictionary returns an empty list; a
    /// non-dictionary `/Resources /Font`, a font entry that is not a
    /// dictionary, more than 4096 font, dictionary or `/Differences` entries,
    /// an over-long name or text string, a malformed encoding field, a cyclic
    /// or over-deep indirect reference and an out-of-range page index are
    /// refused.
    ///
    /// # Errors
    ///
    /// [`Error::Malformed`] for a wrong-typed or out-of-range encoding field
    /// and [`Error::TooMany`] when a bound is exceeded.
    pub fn page_font_encodings(&self, index: usize) -> Result<Vec<FontEncodingDetail>> {
        self.with_page(index, |page| {
            let Some(fonts) = resolve_subdict(
                self,
                page.resources.as_ref(),
                b"Font",
                "a page /Resources /Font dictionary",
            )?
            else {
                return Ok(Vec::new());
            };
            check_entries(fonts.len(), "page /Font resource entries")?;
            let mut details = Vec::new();
            for (name, value) in fonts.entries() {
                let object = value.as_reference();
                let dict = match resolve(self, value)? {
                    Object::Null => continue,
                    Object::Dictionary(dict) => dict,
                    _ => {
                        return Err(Error::malformed(
                            "a page /Resources /Font entry that is not a dictionary",
                        ));
                    }
                };
                details.push(encoding_detail(self, name_text(name)?, object, &dict)?);
            }
            Ok(details)
        })
    }
}

/// An entry's value, resolved, with `null` reported as absent.
fn field(document: &Document, dict: &Dictionary, key: &[u8]) -> Result<Option<Object>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match resolve(document, value)? {
        Object::Null => Ok(None),
        other => Ok(Some(other)),
    }
}

/// An optional name entry, bounded by the text cap.
fn optional_name(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<String>> {
    match field(document, dict, key)? {
        None => Ok(None),
        Some(Object::Name(name)) => Ok(Some(name_text(&name)?)),
        Some(_) => Err(Error::malformed(what)),
    }
}

/// Build one font's encoding detail from its font dictionary.
fn encoding_detail(
    document: &Document,
    name: String,
    object: Option<ObjectId>,
    dict: &Dictionary,
) -> Result<FontEncodingDetail> {
    let mut detail = FontEncodingDetail {
        name,
        object,
        encoding_type: None,
        encoding_name: None,
        base_encoding: None,
        differences: Vec::new(),
        cmap: None,
    };
    let Some(value) = dict.get(b"Encoding") else {
        return Ok(detail);
    };
    match resolve(document, value)? {
        Object::Null => {}
        Object::Name(encoding) => detail.encoding_name = Some(name_text(&encoding)?),
        Object::Dictionary(encoding) => encoding_dictionary(document, &encoding, &mut detail)?,
        Object::Stream(stream) => detail.cmap = Some(cmap_detail(document, stream.dict())?),
        _ => {
            return Err(Error::malformed(
                "a font /Encoding must be a name, an encoding dictionary or an embedded CMap stream",
            ));
        }
    }
    Ok(detail)
}

/// Parse an encoding dictionary's `/Type`, `/BaseEncoding` and `/Differences`.
fn encoding_dictionary(
    document: &Document,
    encoding: &Dictionary,
    detail: &mut FontEncodingDetail,
) -> Result<()> {
    check_entries(encoding.len(), "a font /Encoding dictionary's entries")?;
    if let Some(value) = field(document, encoding, b"Type")? {
        let Object::Name(name) = value else {
            return Err(Error::malformed(
                "a font /Encoding /Type must be the name /Encoding",
            ));
        };
        let name = name_text(&name)?;
        if name != "Encoding" {
            return Err(Error::malformed(
                "a font /Encoding /Type must be the name /Encoding",
            ));
        }
        detail.encoding_type = Some(name);
    }
    if let Some(value) = field(document, encoding, b"BaseEncoding")? {
        let Object::Name(name) = value else {
            return Err(Error::malformed(
                "a font /Encoding /BaseEncoding must be MacRomanEncoding, MacExpertEncoding or WinAnsiEncoding",
            ));
        };
        if !BASE_ENCODINGS.contains(&name.as_slice()) {
            return Err(Error::malformed(
                "a font /Encoding /BaseEncoding must be MacRomanEncoding, MacExpertEncoding or WinAnsiEncoding",
            ));
        }
        detail.base_encoding = Some(name_text(&name)?);
    }
    if let Some(value) = field(document, encoding, b"Differences")? {
        let Object::Array(items) = value else {
            return Err(Error::malformed(
                "a font /Encoding /Differences must be an array",
            ));
        };
        check_entries(items.len(), "a font /Encoding /Differences entries")?;
        differences(document, &items, &mut detail.differences)?;
    }
    Ok(())
}

/// Flatten a `/Differences` array into code and glyph name pairs.
fn differences(
    document: &Document,
    items: &[Object],
    out: &mut Vec<FontEncodingDifference>,
) -> Result<()> {
    let mut code: Option<u16> = None;
    let mut named = false;
    for item in items {
        match resolve(document, item)? {
            Object::Integer(value) => {
                if code.is_some() && !named {
                    return Err(Error::malformed(
                        "a font /Encoding /Differences code must be followed by a glyph name",
                    ));
                }
                code = Some(
                    u16::try_from(value)
                        .ok()
                        .filter(|value| *value <= 255)
                        .ok_or_else(|| {
                            Error::malformed(
                                "a font /Encoding /Differences code must be an integer in 0..=255",
                            )
                        })?,
                );
                named = false;
            }
            Object::Name(glyph) => {
                let current = code.filter(|code| *code <= 255).ok_or_else(|| {
                    Error::malformed(
                        "a font /Encoding /Differences glyph name must follow a code in 0..=255",
                    )
                })?;
                out.push(FontEncodingDifference {
                    code: u8::try_from(current)
                        .map_err(|_| Error::malformed("a font /Encoding /Differences code"))?,
                    glyph: name_text(&glyph)?,
                });
                code = Some(current + 1);
                named = true;
            }
            _ => {
                return Err(Error::malformed(
                    "a font /Encoding /Differences entries must be integers or names",
                ));
            }
        }
    }
    if code.is_some() && !named {
        return Err(Error::malformed(
            "a font /Encoding /Differences code must be followed by a glyph name",
        ));
    }
    Ok(())
}

/// Parse an embedded CMap stream dictionary (§9.7.5 Table 120).
fn cmap_detail(document: &Document, dict: &Dictionary) -> Result<FontCMapDetail> {
    check_entries(dict.len(), "a font /Encoding CMap dictionary's entries")?;
    let mut detail = FontCMapDetail::default();
    if let Some(value) = field(document, dict, b"Type")? {
        let Object::Name(name) = value else {
            return Err(Error::malformed("an embedded CMap /Type must be /CMap"));
        };
        let name = name_text(&name)?;
        if name != "CMap" {
            return Err(Error::malformed("an embedded CMap /Type must be /CMap"));
        }
        detail.cmap_type = Some(name);
    }
    detail.cmap_name = optional_name(
        document,
        dict,
        b"CMapName",
        "an embedded CMap /CMapName must be a name",
    )?;
    if let Some(value) = field(document, dict, b"CIDSystemInfo")? {
        let Object::Dictionary(info) = value else {
            return Err(Error::malformed(
                "an embedded CMap /CIDSystemInfo must be a dictionary",
            ));
        };
        detail.cid_system_info = Some(cid_system_info(document, &info)?);
    }
    if let Some(value) = field(document, dict, b"WMode")? {
        match value {
            Object::Integer(mode) if mode == 0 || mode == 1 => {
                detail.wmode = Some(if mode == 1 { 1 } else { 0 });
            }
            _ => return Err(Error::malformed("an embedded CMap /WMode must be 0 or 1")),
        }
    }
    if let Some(value) = dict.get(b"UseCMap") {
        let object = value.as_reference();
        match resolve(document, value)? {
            Object::Null => {}
            Object::Name(name) => detail.use_cmap = Some(FontUseCMap::Name(name_text(&name)?)),
            Object::Stream(_) => detail.use_cmap = Some(FontUseCMap::Stream(object)),
            _ => {
                return Err(Error::malformed(
                    "an embedded CMap /UseCMap must be a name or a stream",
                ));
            }
        }
    }
    Ok(detail)
}

/// Parse a CMap stream's `/CIDSystemInfo` dictionary (§9.7.3 Table 118).
fn cid_system_info(document: &Document, info: &Dictionary) -> Result<FontCMapSystemInfo> {
    check_entries(info.len(), "an embedded CMap /CIDSystemInfo entries")?;
    let mut system = FontCMapSystemInfo::default();
    if let Some(value) = field(document, info, b"Registry")? {
        let Object::String(text) = value else {
            return Err(Error::malformed(
                "an embedded CMap /CIDSystemInfo /Registry must be a string",
            ));
        };
        system.registry = Some(caps::text(&text)?);
    }
    if let Some(value) = field(document, info, b"Ordering")? {
        let Object::String(text) = value else {
            return Err(Error::malformed(
                "an embedded CMap /CIDSystemInfo /Ordering must be a string",
            ));
        };
        system.ordering = Some(caps::text(&text)?);
    }
    if let Some(value) = field(document, info, b"Supplement")? {
        match value {
            Object::Integer(number) if number >= 0 => system.supplement = Some(number),
            _ => {
                return Err(Error::malformed(
                    "an embedded CMap /CIDSystemInfo /Supplement must be a non-negative integer",
                ));
            }
        }
    }
    Ok(system)
}

//! Font resources used by a page.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, Stream};

use super::{check_entries, dict_int, dict_name, name_text, resolve, resolve_subdict};

/// A descendant (CID) font entry summarized under a composite font.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontDescendant {
    /// The descendant font's indirect object id, when the array entry is a
    /// reference.
    pub object: Option<ObjectId>,
    /// `/Subtype` such as `CIDFontType0` or `CIDFontType2`.
    pub subtype: Option<String>,
    /// `/BaseFont`.
    pub base_font: Option<String>,
    /// Embedded font program type: `Type1`, `TrueType`, a `/FontFile3`
    /// subtype such as `Type1C`/`CIDFontType0C`/`OpenType`, or `Type3`.
    pub embedded: Option<String>,
    /// Number of glyph widths described by `/W`.
    pub widths: Option<u64>,
    /// `/DW` or the descriptor's `/MissingWidth`.
    pub default_width: Option<i64>,
}

/// One font resource discovered on a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageFont {
    /// Resource name in `/Resources /Font`.
    pub name: String,
    /// The font dictionary's indirect object id, when the resource entry is a
    /// reference.
    pub object: Option<ObjectId>,
    /// `/Subtype` (`Type1`, `TrueType`, `Type0`, `Type3`, ...).
    pub subtype: Option<String>,
    /// `/BaseFont`.
    pub base_font: Option<String>,
    /// `/Encoding` summary: a name, `embedded CMap`, or a dictionary summary
    /// such as `WinAnsiEncoding (2 differences)`.
    pub encoding: Option<String>,
    /// Embedded font program type, if any.
    pub embedded: Option<String>,
    /// Whether `/ToUnicode` resolves to a stream.
    pub to_unicode: bool,
    /// `/Widths` length or the number of glyph widths described by `/W`.
    pub widths: Option<u64>,
    /// `/DW` or the descriptor's `/MissingWidth`.
    pub default_width: Option<i64>,
    /// `/FirstChar`.
    pub first_char: Option<i64>,
    /// `/LastChar`.
    pub last_char: Option<i64>,
    /// `/DescendantFonts` summaries in array order.
    pub descendants: Vec<FontDescendant>,
}

/// Build the page's font inventory.
pub(super) fn page_fonts(document: &Document, index: usize) -> Result<Vec<PageFont>> {
    document.with_page(index, |page| {
        let Some(fonts) = resolve_subdict(
            document,
            page.resources.as_ref(),
            b"Font",
            "a page /Resources /Font dictionary",
        )?
        else {
            return Ok(Vec::new());
        };
        check_entries(fonts.len(), "page /Font resource entries")?;
        let mut entries = Vec::new();
        for (name, value) in fonts.entries() {
            let object = value.as_reference();
            match resolve(document, value)? {
                Object::Dictionary(dict) => {
                    entries.push(font_entry(document, &dict, name_text(name)?, object)?);
                }
                Object::Null => {}
                _ => {
                    return Err(Error::malformed(
                        "a page /Resources /Font entry that is not a dictionary",
                    ));
                }
            }
        }
        Ok(entries)
    })
}

fn font_entry(
    document: &Document,
    dict: &Dictionary,
    name: String,
    object: Option<ObjectId>,
) -> Result<PageFont> {
    let subtype = dict_name(document, dict, b"Subtype")?;
    let base_font = dict_name(document, dict, b"BaseFont")?;
    let encoding = encoding_summary(document, dict)?;
    let to_unicode = to_unicode_present(document, dict)?;
    let first_char = dict_int(document, dict, b"FirstChar")?;
    let last_char = dict_int(document, dict, b"LastChar")?;
    let mut widths = widths_count(document, dict)?;
    let mut default_width = default_width(document, dict)?;
    let mut embedded = embedded_program(document, dict, subtype.as_deref())?;
    let descendants = descendant_fonts(document, dict)?;
    if widths.is_none() {
        widths = descendants.first().and_then(|descendant| descendant.widths);
    }
    if default_width.is_none() {
        default_width = descendants
            .first()
            .and_then(|descendant| descendant.default_width);
    }
    if embedded.is_none() {
        embedded = descendants
            .first()
            .and_then(|descendant| descendant.embedded.clone());
    }
    Ok(PageFont {
        name,
        object,
        subtype,
        base_font,
        encoding,
        embedded,
        to_unicode,
        widths,
        default_width,
        first_char,
        last_char,
        descendants,
    })
}

/// The decoded embedded font program for one page font resource.
pub(super) fn page_font_program(
    document: &Document,
    index: usize,
    resource_name: &str,
) -> Result<Option<Vec<u8>>> {
    document.with_page(index, |page| {
        let Some(fonts) = resolve_subdict(
            document,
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
        let dict = match resolve(document, value)? {
            Object::Dictionary(dict) => dict,
            Object::Null => return Ok(None),
            _ => {
                return Err(Error::malformed(
                    "a page /Resources /Font entry that is not a dictionary",
                ));
            }
        };
        let Some(stream) = font_program_stream(document, &dict)? else {
            return Ok(None);
        };
        document.decode_stream(&stream).map(Some)
    })
}

/// A descriptor's `/FontFile`, `/FontFile2` or `/FontFile3` stream.
fn descriptor_program(document: &Document, descriptor: &Dictionary) -> Result<Option<Stream>> {
    for key in [&b"FontFile"[..], b"FontFile2", b"FontFile3"] {
        let Some(value) = descriptor.get(key) else {
            continue;
        };
        if let Object::Stream(stream) = resolve(document, value)? {
            return Ok(Some(stream));
        }
    }
    Ok(None)
}

/// A simple font's own program or the first descendant's embedded program.
fn font_program_stream(document: &Document, dict: &Dictionary) -> Result<Option<Stream>> {
    if let Some(descriptor) = resolve_descriptor(document, dict)?
        && let Some(stream) = descriptor_program(document, &descriptor)?
    {
        return Ok(Some(stream));
    }
    let Some(value) = dict.get(b"DescendantFonts") else {
        return Ok(None);
    };
    let Object::Array(items) = resolve(document, value)? else {
        return Ok(None);
    };
    check_entries(items.len(), "a font's /DescendantFonts entries")?;
    for item in &items {
        let Object::Dictionary(font) = resolve(document, item)? else {
            continue;
        };
        if let Some(descriptor) = resolve_descriptor(document, &font)?
            && let Some(stream) = descriptor_program(document, &descriptor)?
        {
            return Ok(Some(stream));
        }
    }
    Ok(None)
}

/// `/Encoding`: a name, an embedded CMap stream, or a dictionary with a base
/// encoding and a `/Differences` count.
fn encoding_summary(document: &Document, dict: &Dictionary) -> Result<Option<String>> {
    let Some(value) = dict.get(b"Encoding") else {
        return Ok(None);
    };
    match resolve(document, value)? {
        Object::Null => Ok(None),
        Object::Name(name) => Ok(Some(name_text(&name)?)),
        Object::Stream(_) => Ok(Some(String::from("embedded CMap"))),
        Object::Dictionary(encoding) => {
            let base = dict_name(document, &encoding, b"BaseEncoding")?;
            let differences = match encoding.get(b"Differences") {
                Some(value) => match resolve(document, value)? {
                    Object::Array(items) => items.len(),
                    _ => 0,
                },
                None => 0,
            };
            let text = match (base, differences) {
                (Some(base), 0) => base,
                (Some(base), count) => format!("{base} ({count} differences)"),
                (None, 0) => String::from("custom"),
                (None, count) => format!("custom ({count} differences)"),
            };
            Ok(Some(text))
        }
        _ => Ok(None),
    }
}

/// Whether `/ToUnicode` resolves to a stream.
fn to_unicode_present(document: &Document, dict: &Dictionary) -> Result<bool> {
    let Some(value) = dict.get(b"ToUnicode") else {
        return Ok(false);
    };
    Ok(matches!(resolve(document, value)?, Object::Stream(_)))
}

/// `/FontDescriptor` resolved to a dictionary, if present.
fn resolve_descriptor(document: &Document, dict: &Dictionary) -> Result<Option<Dictionary>> {
    let Some(value) = dict.get(b"FontDescriptor") else {
        return Ok(None);
    };
    Ok(match resolve(document, value)? {
        Object::Dictionary(descriptor) => Some(descriptor),
        _ => None,
    })
}

/// Resolve a descriptor's font-program entry when it is a stream.
fn program_stream(
    document: &Document,
    descriptor: &Dictionary,
    key: &[u8],
) -> Result<Option<Dictionary>> {
    let Some(value) = descriptor.get(key) else {
        return Ok(None);
    };
    Ok(match resolve(document, value)? {
        Object::Stream(stream) => Some(stream.dict().clone()),
        _ => None,
    })
}

/// The embedded font program type: `Type1`, `TrueType`, a `/FontFile3`
/// subtype such as `Type1C`/`CIDFontType0C`/`OpenType`, or `Type3` for a
/// self-contained Type3 font.
fn embedded_program(
    document: &Document,
    dict: &Dictionary,
    subtype: Option<&str>,
) -> Result<Option<String>> {
    if let Some(descriptor) = resolve_descriptor(document, dict)? {
        if program_stream(document, &descriptor, b"FontFile")?.is_some() {
            return Ok(Some(String::from("Type1")));
        }
        if program_stream(document, &descriptor, b"FontFile2")?.is_some() {
            return Ok(Some(String::from("TrueType")));
        }
        if let Some(stream) = program_stream(document, &descriptor, b"FontFile3")? {
            let program = dict_name(document, &stream, b"Subtype")?
                .unwrap_or_else(|| String::from("FontFile3"));
            return Ok(Some(program));
        }
    }
    if subtype == Some("Type3") {
        return Ok(Some(String::from("Type3")));
    }
    Ok(None)
}

/// `/Widths` length or the number of glyph widths described by `/W`.
fn widths_count(document: &Document, dict: &Dictionary) -> Result<Option<u64>> {
    if let Some(value) = dict.get(b"Widths")
        && let Object::Array(items) = resolve(document, value)?
    {
        return Ok(Some(items.len() as u64));
    }
    let Some(value) = dict.get(b"W") else {
        return Ok(None);
    };
    let Object::Array(items) = resolve(document, value)? else {
        return Ok(None);
    };
    let mut count: u64 = 0;
    let mut index = 0;
    while index < items.len() {
        let Object::Integer(first) = resolve(document, &items[index])? else {
            break;
        };
        index += 1;
        if index >= items.len() {
            break;
        }
        match resolve(document, &items[index])? {
            Object::Array(widths) => {
                count = count.saturating_add(widths.len() as u64);
                index += 1;
            }
            Object::Integer(last) => {
                index += 1;
                if index >= items.len()
                    || !matches!(
                        resolve(document, &items[index])?,
                        Object::Integer(_) | Object::Real(_)
                    )
                {
                    break;
                }
                if last >= first {
                    let span = i128::from(last) - i128::from(first) + 1;
                    count = count.saturating_add(span.min(i128::from(u64::MAX)) as u64);
                }
                index += 1;
            }
            _ => break,
        }
    }
    Ok(Some(count))
}

/// `/DW` or the descriptor's `/MissingWidth`.
fn default_width(document: &Document, dict: &Dictionary) -> Result<Option<i64>> {
    if let Some(width) = dict_int(document, dict, b"DW")? {
        return Ok(Some(width));
    }
    if let Some(descriptor) = resolve_descriptor(document, dict)?
        && let Some(width) = dict_int(document, &descriptor, b"MissingWidth")?
    {
        return Ok(Some(width));
    }
    Ok(None)
}

/// `/DescendantFonts` resolved and summarized.
fn descendant_fonts(document: &Document, dict: &Dictionary) -> Result<Vec<FontDescendant>> {
    let Some(value) = dict.get(b"DescendantFonts") else {
        return Ok(Vec::new());
    };
    let Object::Array(items) = resolve(document, value)? else {
        return Ok(Vec::new());
    };
    check_entries(items.len(), "a font's /DescendantFonts entries")?;
    let mut descendants = Vec::with_capacity(items.len());
    for item in &items {
        let object = item.as_reference();
        let Object::Dictionary(font) = resolve(document, item)? else {
            continue;
        };
        let subtype = dict_name(document, &font, b"Subtype")?;
        let base_font = dict_name(document, &font, b"BaseFont")?;
        let embedded = embedded_program(document, &font, subtype.as_deref())?;
        let widths = widths_count(document, &font)?;
        let default_width = default_width(document, &font)?;
        descendants.push(FontDescendant {
            object,
            subtype,
            base_font,
            embedded,
            widths,
            default_width,
        });
    }
    Ok(descendants)
}

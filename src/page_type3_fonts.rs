//! Type 3 font resource details (§9.6.5, Table 112).
//!
//! [`Document::page_type3_fonts`] reads every `/Resources /Font` entry whose
//! `/Subtype` is `/Type3`, in resource dictionary order. Each
//! [`Type3FontDetail`] reports the font's `/FontBBox`, `/FontMatrix`,
//! `/CharProcs` glyph procedure streams, `/Resources` summary, [`Encoding`]
//! summary, `/FirstChar`, `/LastChar`, `/Widths` values and whether
//! `/ToUnicode` resolves to a stream. Non-Type3 fonts, null entries and fonts
//! without a `/Subtype /Type3` name are skipped.
//!
//! Reads are bounded like the other page resource readers: indirect reference
//! chains are followed with cycle detection, `/Font`, `/CharProcs`,
//! `/Widths`, `/Encoding /Differences` and `/Resources` arrays and
//! dictionaries are capped at 4096 entries, names at 4096 bytes, and numeric
//! arrays must hold finite numbers of the expected length. Absent or null
//! fields yield `None`, empty `/CharProcs`, or the default `/FontMatrix`
//! `[0.001 0 0 0.001 0 0]`, matching the renderer's fallback. Malformed
//! dictionaries, arrays and entries are refused with [`Error::Malformed`] and
//! over-cap sizes with [`Error::TooMany`].
//!
//! [`Encoding`]: crate::Encoding

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page::Rect;
use crate::page_inventory::{check_entries, name_text, resolve, resolve_subdict};

/// The default Type 3 `/FontMatrix` when the entry is absent or null: the
/// usual 1/1000 em glyph space used by simple fonts.
const DEFAULT_FONT_MATRIX: [f64; 6] = [0.001, 0.0, 0.0, 0.001, 0.0, 0.0];

/// One `/CharProcs` glyph procedure of a Type 3 font (Table 112).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Type3CharProc {
    /// Glyph name key in `/CharProcs`.
    pub name: String,
    /// The glyph procedure stream's indirect object id, when the entry is an
    /// indirect reference; `None` when it is a direct stream.
    pub stream: Option<ObjectId>,
}

/// Summary of a Type 3 font's `/Resources` dictionary (Table 112).
///
/// The resource sub-dictionaries are counted rather than copied: each named
/// category field holds the number of entries in that category, zero when the
/// category is absent or null. Unknown category keys count toward `entries`
/// only.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Type3FontResources {
    /// Total number of entries in the font's `/Resources` dictionary.
    pub entries: usize,
    /// Number of named entries in `/ExtGState`.
    pub ext_gstates: usize,
    /// Number of named entries in `/ColorSpace`.
    pub color_spaces: usize,
    /// Number of named entries in `/Pattern`.
    pub patterns: usize,
    /// Number of named entries in `/Shading`.
    pub shadings: usize,
    /// Number of named entries in `/XObject`.
    pub xobjects: usize,
    /// Number of named entries in `/Font`.
    pub fonts: usize,
    /// Number of named entries in `/Properties`.
    pub properties: usize,
}

/// Details of one page Type 3 font resource (§9.6.5 Table 112).
#[derive(Debug, Clone, PartialEq)]
pub struct Type3FontDetail {
    /// Resource name in `/Resources /Font`.
    pub name: String,
    /// The font dictionary's indirect object id, when the resource entry is
    /// a reference.
    pub object: Option<ObjectId>,
    /// `/Subtype`; always `Some("Type3")` for returned entries.
    pub subtype: Option<String>,
    /// `/FontBBox` rectangle, normalised to `x0 <= x1` and `y0 <= y1`;
    /// `None` when absent or null.
    pub font_bbox: Option<Rect>,
    /// `/FontMatrix` entries in the order `[a b c d e f]`, or the default
    /// `[0.001, 0, 0, 0.001, 0, 0]` when absent or null.
    pub font_matrix: [f64; 6],
    /// `/CharProcs` entries in dictionary order. Null entries are skipped.
    pub char_procs: Vec<Type3CharProc>,
    /// `/Resources` summary; `None` when absent or null.
    pub resources: Option<Type3FontResources>,
    /// `/Encoding` summary: a base encoding name, or `custom` for a
    /// dictionary, with the `/Differences` array length when non-zero.
    pub encoding: Option<String>,
    /// `/FirstChar`.
    pub first_char: Option<i64>,
    /// `/LastChar`.
    pub last_char: Option<i64>,
    /// `/Widths` in array order; `None` when absent or null.
    pub widths: Option<Vec<f64>>,
    /// Whether `/ToUnicode` resolves to a stream.
    pub to_unicode: bool,
}

impl Document {
    /// Read the details of page `index`'s Type 3 font resources (§9.6.5
    /// Table 112).
    ///
    /// Fonts are read from the page's effective `/Resources /Font` in
    /// dictionary order. Only entries whose resolved `/Subtype` is the name
    /// `/Type3` are returned; other subtypes, entries without a name subtype
    /// and null entries are skipped.
    ///
    /// Fields are validated when present and not null: `/FontBBox` must be
    /// an array of four finite numbers, `/FontMatrix` an array of six finite
    /// numbers, `/CharProcs` a dictionary whose entries resolve to streams,
    /// `/Resources` a dictionary whose named categories are dictionaries,
    /// `/Encoding` a name or an encoding dictionary with a name
    /// `/BaseEncoding` and a `/Differences` array of non-negative integers
    /// and names, `/FirstChar` and `/LastChar` integers, and `/Widths` an
    /// array of finite numbers. `/ToUnicode` presence is reported when it
    /// resolves to a stream. Absent or null entries yield `None`, empty
    /// `/CharProcs`, or the default `/FontMatrix`
    /// `[0.001, 0, 0, 0.001, 0, 0]`.
    ///
    /// An absent `/Font` resource dictionary returns an empty list; a
    /// non-dictionary `/Resources /Font` or font entry, malformed fields,
    /// more than 4096 font, `/CharProcs`, `/Resources`, `/Widths` or
    /// `/Differences` entries, an over-long name, a cyclic or over-deep
    /// indirect reference and an out-of-range page index are refused.
    pub fn page_type3_fonts(&self, index: usize) -> Result<Vec<Type3FontDetail>> {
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
            check_entries(fonts.entries().len(), "page /Font resource entries")?;
            let mut details = Vec::new();
            for (name, value) in fonts.entries() {
                let object = value.as_reference();
                let dict = match resolve(self, value)? {
                    Object::Dictionary(dict) => dict,
                    Object::Null => continue,
                    _ => {
                        return Err(Error::malformed(
                            "a page /Resources /Font entry that is not a dictionary",
                        ));
                    }
                };
                let subtype = dict_name(self, &dict, b"Subtype")?;
                if subtype.as_deref() != Some("Type3") {
                    continue;
                }
                details.push(type3_font(self, &dict, name_text(name)?, object, subtype)?);
            }
            Ok(details)
        })
    }
}

/// A name entry at `key`, resolved, or `None` when absent/null/not a name.
fn dict_name(document: &Document, dict: &Dictionary, key: &[u8]) -> Result<Option<String>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match resolve(document, value)? {
        Object::Name(name) => Ok(Some(name_text(&name)?)),
        _ => Ok(None),
    }
}

/// Resolve an entry of `dict`, treating `null` as absent.
fn field(document: &Document, dict: &Dictionary, key: &[u8]) -> Result<Option<Object>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match resolve(document, value)? {
        Object::Null => Ok(None),
        other => Ok(Some(other)),
    }
}

/// One finite number of an array entry, with indirect entries resolved.
fn finite_number(document: &Document, item: &Object, what: &'static str) -> Result<f64> {
    match resolve(document, item)? {
        Object::Integer(number) => Ok(number as f64),
        Object::Real(number) if number.is_finite() => Ok(number),
        _ => Err(Error::malformed(what)),
    }
}

/// An integer entry, treating `null` as absent.
fn integer_field(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<i64>> {
    match field(document, dict, key)? {
        None => Ok(None),
        Some(Object::Integer(number)) => Ok(Some(number)),
        Some(_) => Err(Error::malformed(what)),
    }
}

/// Parse a Type 3 font's `/FontBBox` array.
fn font_bbox(document: &Document, dict: &Dictionary) -> Result<Option<Rect>> {
    const WHAT: &str = "a Type 3 font /FontBBox must be an array of four finite numbers";
    let Some(value) = field(document, dict, b"FontBBox")? else {
        return Ok(None);
    };
    let Object::Array(items) = value else {
        return Err(Error::malformed(WHAT));
    };
    if items.len() != 4 {
        return Err(Error::malformed(WHAT));
    }
    let mut coordinates = [0.0; 4];
    for (slot, item) in coordinates.iter_mut().zip(&items) {
        *slot = finite_number(document, item, WHAT)?;
    }
    Ok(Some(Rect::new(
        coordinates[0],
        coordinates[1],
        coordinates[2],
        coordinates[3],
    )))
}

/// Parse a Type 3 font's `/FontMatrix` array, defaulting to 1/1000 em.
fn font_matrix(document: &Document, dict: &Dictionary) -> Result<[f64; 6]> {
    const WHAT: &str = "a Type 3 font /FontMatrix must be an array of six finite numbers";
    let Some(value) = field(document, dict, b"FontMatrix")? else {
        return Ok(DEFAULT_FONT_MATRIX);
    };
    let Object::Array(items) = value else {
        return Err(Error::malformed(WHAT));
    };
    if items.len() != 6 {
        return Err(Error::malformed(WHAT));
    }
    let mut values = [0.0; 6];
    for (slot, item) in values.iter_mut().zip(&items) {
        *slot = finite_number(document, item, WHAT)?;
    }
    Ok(values)
}

/// Parse a Type 3 font's `/CharProcs` dictionary into glyph procedure refs.
fn char_procs(document: &Document, dict: &Dictionary) -> Result<Vec<Type3CharProc>> {
    const WHAT: &str = "a Type 3 font /CharProcs must be a dictionary";
    let Some(value) = field(document, dict, b"CharProcs")? else {
        return Ok(Vec::new());
    };
    let Object::Dictionary(procs) = value else {
        return Err(Error::malformed(WHAT));
    };
    check_entries(procs.entries().len(), "a Type 3 font /CharProcs entries")?;
    let mut entries = Vec::with_capacity(procs.entries().len());
    for (glyph, value) in procs.entries() {
        let stream = value.as_reference();
        match resolve(document, value)? {
            Object::Stream(_) => entries.push(Type3CharProc {
                name: name_text(glyph)?,
                stream,
            }),
            Object::Null => {}
            _ => {
                return Err(Error::malformed(
                    "a Type 3 font /CharProcs entry must be a stream",
                ));
            }
        }
    }
    Ok(entries)
}

/// Summarize a Type 3 font's `/Resources` dictionary.
fn resources(document: &Document, dict: &Dictionary) -> Result<Option<Type3FontResources>> {
    const WHAT: &str = "a Type 3 font /Resources must be a dictionary";
    const CATEGORY: &str = "a Type 3 font /Resources category must be a dictionary";
    let Some(value) = field(document, dict, b"Resources")? else {
        return Ok(None);
    };
    let Object::Dictionary(bundle) = value else {
        return Err(Error::malformed(WHAT));
    };
    check_entries(bundle.entries().len(), "a Type 3 font /Resources entries")?;
    let count = |key: &[u8]| -> Result<usize> {
        match field(document, &bundle, key)? {
            None => Ok(0),
            Some(Object::Dictionary(category)) => {
                check_entries(
                    category.entries().len(),
                    "a Type 3 font /Resources category entries",
                )?;
                Ok(category.entries().len())
            }
            Some(_) => Err(Error::malformed(CATEGORY)),
        }
    };
    Ok(Some(Type3FontResources {
        entries: bundle.entries().len(),
        ext_gstates: count(b"ExtGState")?,
        color_spaces: count(b"ColorSpace")?,
        patterns: count(b"Pattern")?,
        shadings: count(b"Shading")?,
        xobjects: count(b"XObject")?,
        fonts: count(b"Font")?,
        properties: count(b"Properties")?,
    }))
}

/// Summarize a Type 3 font's `/Encoding`: a name or an encoding dictionary.
fn encoding(document: &Document, dict: &Dictionary) -> Result<Option<String>> {
    let Some(value) = field(document, dict, b"Encoding")? else {
        return Ok(None);
    };
    match value {
        Object::Name(name) => Ok(Some(name_text(&name)?)),
        Object::Dictionary(encoding) => {
            check_entries(encoding.entries().len(), "a Type 3 font /Encoding entries")?;
            let base = match field(document, &encoding, b"BaseEncoding")? {
                None => None,
                Some(Object::Name(name)) => Some(name_text(&name)?),
                Some(_) => {
                    return Err(Error::malformed(
                        "a Type 3 font /Encoding /BaseEncoding must be a name",
                    ));
                }
            };
            let differences = match field(document, &encoding, b"Differences")? {
                None => 0,
                Some(Object::Array(items)) => {
                    check_entries(items.len(), "a Type 3 font /Encoding /Differences entries")?;
                    for item in &items {
                        match resolve(document, item)? {
                            Object::Integer(code) if code >= 0 => {}
                            Object::Name(_) => {}
                            _ => {
                                return Err(Error::malformed(
                                    "a Type 3 font /Encoding /Differences entries must be non-negative integers or names",
                                ));
                            }
                        }
                    }
                    items.len()
                }
                Some(_) => {
                    return Err(Error::malformed(
                        "a Type 3 font /Encoding /Differences must be an array",
                    ));
                }
            };
            let text = match (base, differences) {
                (Some(base), 0) => base,
                (Some(base), count) => alloc::format!("{base} ({count} differences)"),
                (None, 0) => String::from("custom"),
                (None, count) => alloc::format!("custom ({count} differences)"),
            };
            Ok(Some(text))
        }
        _ => Err(Error::malformed(
            "a Type 3 font /Encoding must be a name or dictionary",
        )),
    }
}

/// Parse a Type 3 font's `/Widths` array.
fn widths(document: &Document, dict: &Dictionary) -> Result<Option<Vec<f64>>> {
    const WHAT: &str = "a Type 3 font /Widths must be an array of finite numbers";
    let Some(value) = field(document, dict, b"Widths")? else {
        return Ok(None);
    };
    let Object::Array(items) = value else {
        return Err(Error::malformed(WHAT));
    };
    check_entries(items.len(), "a Type 3 font /Widths entries")?;
    let mut values = Vec::with_capacity(items.len());
    for item in &items {
        values.push(finite_number(document, item, WHAT)?);
    }
    Ok(Some(values))
}

/// Whether `/ToUnicode` resolves to a stream.
fn to_unicode_present(document: &Document, dict: &Dictionary) -> Result<bool> {
    let Some(value) = dict.get(b"ToUnicode") else {
        return Ok(false);
    };
    Ok(matches!(resolve(document, value)?, Object::Stream(_)))
}

/// Build one [`Type3FontDetail`] from a resolved Type 3 font dictionary.
fn type3_font(
    document: &Document,
    dict: &Dictionary,
    name: String,
    object: Option<ObjectId>,
    subtype: Option<String>,
) -> Result<Type3FontDetail> {
    Ok(Type3FontDetail {
        name,
        object,
        subtype,
        font_bbox: font_bbox(document, dict)?,
        font_matrix: font_matrix(document, dict)?,
        char_procs: char_procs(document, dict)?,
        resources: resources(document, dict)?,
        encoding: encoding(document, dict)?,
        first_char: integer_field(
            document,
            dict,
            b"FirstChar",
            "a Type 3 font /FirstChar must be an integer",
        )?,
        last_char: integer_field(
            document,
            dict,
            b"LastChar",
            "a Type 3 font /LastChar must be an integer",
        )?,
        widths: widths(document, dict)?,
        to_unicode: to_unicode_present(document, dict)?,
    })
}

//! CID font descendant details (§9.7.4).
//!
//! [`Document::page_cid_fonts`] reads the `/DescendantFonts` of every font in a
//! page's effective `/Resources /Font` and reports each descendant whose
//! `/Subtype` is `/CIDFontType0` or `/CIDFontType2`: `/BaseFont`,
//! `/CIDSystemInfo` (`/Registry`, `/Ordering`, `/Supplement`), the
//! `/FontDescriptor` reference, `/DW`, `/W`, `/DW2`, `/W2` and
//! `/CIDToGIDMap`.
//!
//! Readers are bounded like the rest of the crate: indirect reference chains
//! are followed to at most 16 hops with cycle detection, dictionary, font,
//! descendant and metric array entries are capped at 4096, a CID font may
//! retain at most 65 536 width values or vertical metric groups, and names and
//! text strings at 4096 bytes. Absent or null entries are reported as `None`;
//! a wrong-typed present value is refused with [`Error::Malformed`] and
//! over-cap values with [`Error::TooMany`].

mod metrics;

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::indirect::resolve_chain_with_id;
use crate::object::{Dictionary, Object, ObjectId};
use crate::page_inventory::{check_entries, name_text, resolve, resolve_subdict};

pub use metrics::{CidDefaultVerticalMetrics, CidVerticalEntry, CidVerticalMetrics, CidWidthEntry};

use metrics::{default_vertical_metrics, vertical_widths_entry, widths_entry};

/// A CID font's `/CIDSystemInfo` dictionary (§9.7.4.1).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CidSystemInfo {
    /// `/Registry` text string, such as `Adobe`.
    pub registry: Option<String>,
    /// `/Ordering` text string, such as `Identity`.
    pub ordering: Option<String>,
    /// `/Supplement` integer.
    pub supplement: Option<i64>,
}

/// A CIDFontType2 `/CIDToGIDMap` entry (§9.7.4.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CidToGidMap {
    /// `/Identity`: each CID is used directly as a glyph id.
    Identity,
    /// An indirect reference to the stream mapping CIDs to glyph ids.
    Stream(ObjectId),
}

/// One CID font descendant of a page font resource (§9.7.4).
#[derive(Debug, Clone, PartialEq)]
pub struct CidFontDetail {
    /// Font resource name in `/Resources /Font`.
    pub name: String,
    /// The composite font dictionary's indirect object id, when the resource
    /// entry is a reference.
    pub object: Option<ObjectId>,
    /// Index of this descendant in the font's `/DescendantFonts` array.
    pub descendant: usize,
    /// The descendant dictionary's indirect object id, when the array entry is
    /// a reference.
    pub descendant_object: Option<ObjectId>,
    /// `/Subtype`: `CIDFontType0` or `CIDFontType2`.
    pub subtype: Option<String>,
    /// `/BaseFont`.
    pub base_font: Option<String>,
    /// `/CIDSystemInfo`.
    pub cid_system_info: Option<CidSystemInfo>,
    /// Indirect object id of the `/FontDescriptor` reference, when present
    /// and indirect.
    pub font_descriptor: Option<ObjectId>,
    /// `/DW` default glyph width.
    pub default_width: Option<i64>,
    /// `/W` glyph widths in array order.
    pub widths: Option<Vec<CidWidthEntry>>,
    /// `/DW2` default vertical metrics `[v1y w1y]`.
    pub default_vertical_metrics: Option<CidDefaultVerticalMetrics>,
    /// `/W2` vertical metrics in array order.
    pub vertical_widths: Option<Vec<CidVerticalEntry>>,
    /// `/CIDToGIDMap`: `/Identity` or an indirect stream reference. `None`
    /// when absent, which the PDF specification also treats as Identity.
    pub cid_to_gid_map: Option<CidToGidMap>,
}

impl Document {
    /// Read the CID font descendant details of every font on page `index`
    /// (§9.7.4).
    ///
    /// Fonts are visited in the page's effective `/Resources /Font` dictionary
    /// order, and each font's `/DescendantFonts` array in array order.
    /// Descendants whose `/Subtype` is `/CIDFontType0` or `/CIDFontType2` are
    /// reported; other subtypes, null descendants and fonts without
    /// `/DescendantFonts` are skipped.
    ///
    /// `/BaseFont` must be a name and `/CIDSystemInfo` a dictionary whose
    /// `/Registry` and `/Ordering` are text strings and `/Supplement` is an
    /// integer. `/FontDescriptor` must resolve to a dictionary. `/DW` must be
    /// an integer, `/W` an array of `c [w1 w2 ...]` runs or `c_first c_last w`
    /// ranges with finite widths and non-negative CIDs, `/DW2` two finite
    /// numbers `[v1y w1y]`, `/W2` an array of metric triples, and
    /// `/CIDToGIDMap` `/Identity` or an indirect stream reference. Absent or
    /// null entries are reported as `None`.
    ///
    /// An absent `/Font` resource dictionary returns an empty list; a
    /// non-dictionary `/Resources /Font`, a font entry that is not a
    /// dictionary, a non-array `/DescendantFonts`, more than 4096 font,
    /// descendant or metric array entries, more than 65 536 retained widths
    /// or vertical metric groups, an over-long name or text string, a cyclic
    /// or over-deep indirect reference, a malformed CID font field and an
    /// out-of-range page index are refused.
    pub fn page_cid_fonts(&self, index: usize) -> Result<Vec<CidFontDetail>> {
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
                    Object::Dictionary(dict) => dict,
                    Object::Null => continue,
                    _ => {
                        return Err(Error::malformed(
                            "a page /Resources /Font entry that is not a dictionary",
                        ));
                    }
                };
                check_entries(dict.len(), "a page font dictionary's entries")?;
                collect_descendants(self, name_text(name)?, object, &dict, &mut details)?;
            }
            Ok(details)
        })
    }
}

/// Append the CID descendants of one page font resource.
fn collect_descendants(
    document: &Document,
    name: String,
    font_object: Option<ObjectId>,
    font: &Dictionary,
    details: &mut Vec<CidFontDetail>,
) -> Result<()> {
    let Some(value) = font.get(b"DescendantFonts") else {
        return Ok(());
    };
    let items = match resolve(document, value)? {
        Object::Null => return Ok(()),
        Object::Array(items) => items,
        _ => {
            return Err(Error::malformed(
                "a font /DescendantFonts entry must be an array",
            ));
        }
    };
    check_entries(items.len(), "a font's /DescendantFonts entries")?;
    for (index, item) in items.iter().enumerate() {
        let descendant_object = item.as_reference();
        let Object::Dictionary(descendant) = resolve(document, item)? else {
            continue;
        };
        let Some(subtype) = subtype_name(document, &descendant)? else {
            continue;
        };
        if subtype != "CIDFontType0" && subtype != "CIDFontType2" {
            continue;
        }
        check_entries(descendant.len(), "a CID font dictionary's entries")?;
        details.push(read_cid_font(
            document,
            &name,
            font_object,
            index,
            descendant_object,
            subtype,
            &descendant,
        )?);
    }
    Ok(())
}

/// Reveal `/Subtype` when it is a name; other shapes are not CID descendants.
fn subtype_name(document: &Document, dict: &Dictionary) -> Result<Option<String>> {
    let Some(value) = dict.get(b"Subtype") else {
        return Ok(None);
    };
    Ok(match resolve(document, value)? {
        Object::Name(name) => Some(name_text(&name)?),
        _ => None,
    })
}

/// Read the documented fields of one CID font descendant dictionary.
fn read_cid_font(
    document: &Document,
    name: &str,
    font_object: Option<ObjectId>,
    descendant: usize,
    descendant_object: Option<ObjectId>,
    subtype: String,
    dict: &Dictionary,
) -> Result<CidFontDetail> {
    Ok(CidFontDetail {
        name: String::from(name),
        object: font_object,
        descendant,
        descendant_object,
        subtype: Some(subtype),
        base_font: name_entry(document, dict, b"BaseFont")?,
        cid_system_info: cid_system_info(document, dict)?,
        font_descriptor: font_descriptor(document, dict)?,
        default_width: optional_integer(document, dict, b"DW")?,
        widths: widths_entry(document, dict)?,
        default_vertical_metrics: default_vertical_metrics(document, dict)?,
        vertical_widths: vertical_widths_entry(document, dict)?,
        cid_to_gid_map: cid_to_gid_map(document, dict)?,
    })
}

/// `/CIDSystemInfo` dictionary.
fn cid_system_info(document: &Document, dict: &Dictionary) -> Result<Option<CidSystemInfo>> {
    let Some(value) = dict.get(b"CIDSystemInfo") else {
        return Ok(None);
    };
    let info = match resolve(document, value)? {
        Object::Null => return Ok(None),
        Object::Dictionary(info) => info,
        _ => {
            return Err(Error::malformed(
                "a CID font /CIDSystemInfo entry must be a dictionary",
            ));
        }
    };
    check_entries(info.len(), "a CID font /CIDSystemInfo dictionary's entries")?;
    Ok(Some(CidSystemInfo {
        registry: string_entry(document, &info, b"Registry", "CIDSystemInfo")?,
        ordering: string_entry(document, &info, b"Ordering", "CIDSystemInfo")?,
        supplement: optional_integer(document, &info, b"Supplement")?,
    }))
}

/// Indirect object id of `/FontDescriptor`, when it resolves to a dictionary.
fn font_descriptor(document: &Document, dict: &Dictionary) -> Result<Option<ObjectId>> {
    let Some(value) = dict.get(b"FontDescriptor") else {
        return Ok(None);
    };
    let (object, resolved) = resolve_chain_with_id(document, value)?;
    match resolved {
        Object::Null => Ok(None),
        Object::Dictionary(_) => Ok(object),
        _ => Err(Error::malformed(
            "a CID font /FontDescriptor entry must be a dictionary",
        )),
    }
}

/// `/CIDToGIDMap`: `/Identity` or an indirect stream reference.
fn cid_to_gid_map(document: &Document, dict: &Dictionary) -> Result<Option<CidToGidMap>> {
    let Some(value) = dict.get(b"CIDToGIDMap") else {
        return Ok(None);
    };
    let (object, resolved) = resolve_chain_with_id(document, value)?;
    match (object, resolved) {
        (_, Object::Null) => Ok(None),
        (_, Object::Name(name)) if name.as_slice() == b"Identity" => {
            Ok(Some(CidToGidMap::Identity))
        }
        (Some(id), Object::Stream(_)) => Ok(Some(CidToGidMap::Stream(id))),
        _ => Err(Error::malformed(
            "a CID font /CIDToGIDMap entry must be /Identity or an indirect stream reference",
        )),
    }
}

/// A name entry, refusing non-name non-null values.
fn name_entry(document: &Document, dict: &Dictionary, key: &[u8]) -> Result<Option<String>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match resolve(document, value)? {
        Object::Null => Ok(None),
        Object::Name(name) => name_text(&name).map(Some),
        _ => Err(Error::malformed("a CID font name entry must be a name")),
    }
}

/// A text-string entry, refusing other types and over-long text.
fn string_entry(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
    owner: &'static str,
) -> Result<Option<String>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match resolve(document, value)? {
        Object::Null => Ok(None),
        Object::String(string) => caps::text_named(&string, owner).map(Some),
        _ => Err(Error::malformed("a CID font text entry must be a string")),
    }
}

/// An integer entry, refusing non-integer non-null values.
fn optional_integer(document: &Document, dict: &Dictionary, key: &[u8]) -> Result<Option<i64>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match resolve(document, value)? {
        Object::Null => Ok(None),
        Object::Integer(value) => Ok(Some(value)),
        _ => Err(Error::malformed(
            "a CID font integer entry must be an integer",
        )),
    }
}

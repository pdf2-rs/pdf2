//! OPI dictionary details (§14.11.7 Tables 369/370, 406/407).
//!
//! [`Document::page_opi_details`] reads the `/OPI` dictionary of every image
//! and Form XObject in a page's effective `/Resources /XObject` dictionary
//! whose `/OPI` entry resolves to a dictionary, in dictionary order. OPI
//! (Open Prepress Interface) dictionaries describe the external proxy image
//! a prepress system substitutes for the stored XObject: the OPI version
//! (`1.3` or `2.0`), the external file specification, the image dimensions,
//! crop and resolution, and the version-specific identification and quality
//! entries.
//!
//! Reads are bounded like the other page resource readers: indirect reference
//! chains are followed with cycle detection, resource dictionaries and OPI
//! dictionary entries are capped at 4096, names and text at 4096 bytes, and
//! each numeric array at 64 entries. A missing or null `/OPI` entry skips the
//! resource; a non-dictionary `/OPI` and a malformed entry value are refused.

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page::Rect;
use crate::page_form_xobject_ref::resolve_value;
use crate::page_inventory::{check_entries, resolve, resolve_subdict};

/// Most numbers one OPI numeric array may hold.
const MAX_OPI_ARRAY: usize = 64;

/// One `/Resources /XObject` entry whose `/OPI` is an OPI dictionary.
#[derive(Debug, Clone, PartialEq)]
pub enum OpiResourceDetail {
    /// An image XObject resource carrying an OPI dictionary.
    Image(OpiImageDetail),
    /// A Form XObject resource carrying an OPI dictionary.
    Form(OpiProxyDetail),
}

/// OPI dictionary details of one image XObject resource (§14.11.7).
#[derive(Debug, Clone, PartialEq)]
pub struct OpiImageDetail {
    /// Resource name in the page's `/Resources /XObject`.
    pub name: String,
    /// The XObject stream's indirect object id, when the resource entry is a
    /// reference.
    pub object: Option<ObjectId>,
    /// The OPI dictionary entries.
    pub detail: OpiDetail,
}

/// OPI dictionary details of one Form XObject proxy resource (§14.11.7).
#[derive(Debug, Clone, PartialEq)]
pub struct OpiProxyDetail {
    /// Resource name in the page's `/Resources /XObject`.
    pub name: String,
    /// The XObject stream's indirect object id, when the resource entry is a
    /// reference.
    pub object: Option<ObjectId>,
    /// The OPI dictionary entries.
    pub detail: OpiDetail,
}

/// OPI dictionary entries (§14.11.7 Tables 369/370, 406/407).
///
/// The entries common to OPI 1.3 and OPI 2.0 are always read; the
/// version-specific entries are present only when the dictionary carries
/// them, so an OPI 1.3 dictionary reports `main_image` as `None` and an OPI
/// 2.0 dictionary reports the OPI 1.3 identification entries as `None`.
#[derive(Debug, Clone, PartialEq)]
pub struct OpiDetail {
    /// `/Version`: the OPI version, `1.3` or `2.0`.
    pub version: f64,
    /// `/F`: the external file specification holding the proxy image.
    pub file: String,
    /// `/ID` (OPI 1.3): an identifying byte string for the image.
    pub id: Option<Vec<u8>>,
    /// `/Comments` (OPI 1.3): a human-readable comment.
    pub comments: Option<String>,
    /// `/Size`: the image dimensions `[width height]` in pixels.
    pub size: Option<[f64; 2]>,
    /// `/CropRect`: the portion of the image that is used.
    pub crop: Option<Rect>,
    /// `/CropFixed` (OPI 1.3): the crop rectangle in real numbers.
    pub crop_fixed: Option<Rect>,
    /// `/Position` (OPI 1.3): the image position `[x y]`.
    pub position: Option<[f64; 2]>,
    /// `/Resolution` (OPI 1.3): the image resolution `[xres yres]`.
    pub resolution: Option<[f64; 2]>,
    /// `/ColorType` (OPI 1.3): the colour type name.
    pub color_type: Option<String>,
    /// `/Color` (OPI 1.3): the spot colour components.
    pub color: Option<Vec<f64>>,
    /// `/Tint` (OPI 1.3): the spot tint.
    pub tint: Option<f64>,
    /// `/Overprint`: whether the proxy overprints.
    pub overprint: Option<bool>,
    /// `/ImageType` (OPI 1.3): the image type numbers.
    pub image_type: Option<Vec<f64>>,
    /// `/Transparency` (OPI 1.3): whether the proxy is transparent.
    pub transparency: Option<bool>,
    /// `/MainImage` (OPI 2.0): the full-resolution image pathname.
    pub main_image: Option<String>,
    /// `/IncludedImageDimensions` (OPI 2.0): the included image dimensions.
    pub included_image_dimensions: Option<[f64; 2]>,
    /// `/IncludedImageQuality` (OPI 2.0): the included image quality.
    pub included_image_quality: Option<f64>,
}

impl Document {
    /// Read the OPI dictionary details of page `index`'s image and Form
    /// XObject resources (§14.11.7 Tables 369/370, 406/407).
    ///
    /// Entries are returned in page `/Resources /XObject` dictionary order,
    /// following the effective page resources (inherited and indirect
    /// `/Resources` and `/XObject` dictionaries included). Only image and
    /// Form XObject streams whose `/OPI` entry resolves to a dictionary are
    /// reported; other subtypes, non-stream entries, a missing `/OPI` and a
    /// null `/OPI` are skipped.
    ///
    /// `/Version` must be the number `1.3` or `2.0` and `/F` a non-empty file
    /// specification string or dictionary. `/Size`, `/Position`,
    /// `/Resolution`, `/IncludedImageDimensions`, `/Color` and `/ImageType`
    /// must be arrays of finite numbers of the documented length (at most 64
    /// entries); `/CropRect` and `/CropFixed` rectangles of four finite
    /// numbers. `/ID` and `/MainImage` must be strings, `/Comments` a text
    /// string, `/ColorType` a name, `/Tint` and `/IncludedImageQuality`
    /// finite numbers and `/Overprint` and `/Transparency` booleans. Absent
    /// or null entries are reported as `None`.
    ///
    /// An absent `/XObject` resource dictionary returns an empty list; a
    /// non-dictionary `/Resources` or `/XObject`, an empty resource name,
    /// more than 4096 resource or OPI dictionary entries, an over-long name
    /// or text, a cyclic or over-deep indirect reference and an out-of-range
    /// page index are refused.
    pub fn page_opi_details(&self, index: usize) -> Result<Vec<OpiResourceDetail>> {
        self.with_page(index, |page| {
            let Some(xobjects) = resolve_subdict(
                self,
                page.resources.as_ref(),
                b"XObject",
                "a page /Resources /XObject dictionary",
            )?
            else {
                return Ok(Vec::new());
            };
            check_entries(xobjects.entries().len(), "page /XObject resource entries")?;
            let mut out = Vec::new();
            for (raw_name, value) in xobjects.entries() {
                if raw_name.is_empty() {
                    return Err(Error::malformed(
                        "an XObject resource name must not be empty",
                    ));
                }
                let (object, resolved) = resolve_value(self, value)?;
                let Object::Stream(stream) = resolved else {
                    continue;
                };
                let dict = stream.dict();
                let Some(subtype_value) = dict.get(b"Subtype") else {
                    continue;
                };
                let subtype = match resolve(self, subtype_value)? {
                    Object::Name(name) => name,
                    _ => continue,
                };
                let is_form = match subtype.as_slice() {
                    b"Image" => false,
                    b"Form" => true,
                    _ => continue,
                };
                let Some(opi_value) = dict.get(b"OPI") else {
                    continue;
                };
                let opi = match resolve(self, opi_value)? {
                    Object::Null => continue,
                    Object::Dictionary(opi) => opi,
                    _ => return Err(Error::malformed("an XObject /OPI must be a dictionary")),
                };
                check_entries(opi.entries().len(), "an OPI dictionary's entries")?;
                let name = caps::bytes(raw_name)?;
                let detail = opi_detail(self, &opi)?;
                out.push(if is_form {
                    OpiResourceDetail::Form(OpiProxyDetail {
                        name,
                        object,
                        detail,
                    })
                } else {
                    OpiResourceDetail::Image(OpiImageDetail {
                        name,
                        object,
                        detail,
                    })
                });
            }
            Ok(out)
        })
    }
}

/// Read the OPI dictionary entries of one image or Form XObject.
fn opi_detail(document: &Document, dict: &Dictionary) -> Result<OpiDetail> {
    Ok(OpiDetail {
        version: opi_version(document, dict)?,
        file: opi_file(document, dict)?,
        id: opi_bytes(document, dict, b"ID", "an OPI /ID")?,
        comments: opi_text(document, dict, b"Comments", "an OPI /Comments")?,
        size: opi_pair(document, dict, b"Size", "an OPI /Size")?,
        crop: opi_rect(document, dict, b"CropRect", "an OPI /CropRect")?,
        crop_fixed: opi_rect(document, dict, b"CropFixed", "an OPI /CropFixed")?,
        position: opi_pair(document, dict, b"Position", "an OPI /Position")?,
        resolution: opi_pair(document, dict, b"Resolution", "an OPI /Resolution")?,
        color_type: opi_name(document, dict, b"ColorType", "an OPI /ColorType")?,
        color: opi_numbers(document, dict, b"Color", "an OPI /Color")?,
        tint: opi_number(document, dict, b"Tint", "an OPI /Tint")?,
        overprint: opi_bool(document, dict, b"Overprint", "an OPI /Overprint")?,
        image_type: opi_numbers(document, dict, b"ImageType", "an OPI /ImageType")?,
        transparency: opi_bool(document, dict, b"Transparency", "an OPI /Transparency")?,
        main_image: opi_text(document, dict, b"MainImage", "an OPI /MainImage")?,
        included_image_dimensions: opi_pair(
            document,
            dict,
            b"IncludedImageDimensions",
            "an OPI /IncludedImageDimensions",
        )?,
        included_image_quality: opi_number(
            document,
            dict,
            b"IncludedImageQuality",
            "an OPI /IncludedImageQuality",
        )?,
    })
}

/// The OPI `/Version` number, which must be `1.3` or `2.0`.
fn opi_version(document: &Document, dict: &Dictionary) -> Result<f64> {
    const WHAT: &str = "an OPI /Version must be the number 1.3 or 2.0";
    let Some(value) = dict.get(b"Version") else {
        return Err(Error::malformed("an OPI dictionary is missing /Version"));
    };
    let version = match resolve(document, value)? {
        Object::Integer(number) => number as f64,
        Object::Real(number) if number.is_finite() => number,
        _ => return Err(Error::malformed(WHAT)),
    };
    if version != 1.3 && version != 2.0 {
        return Err(Error::malformed(WHAT));
    }
    Ok(version)
}

/// The OPI `/F` file specification, as a bounded string.
fn opi_file(document: &Document, dict: &Dictionary) -> Result<String> {
    let Some(value) = dict.get(b"F") else {
        return Err(Error::malformed("an OPI dictionary is missing /F"));
    };
    let text = match resolve(document, value)? {
        Object::String(string) => caps::text(&string)?,
        Object::Dictionary(spec) => {
            check_entries(
                spec.entries().len(),
                "an OPI /F file specification dictionary's entries",
            )?;
            let Some(entry) = spec.get(b"UF").or_else(|| spec.get(b"F")) else {
                return Err(Error::malformed("an OPI /F file specification has no name"));
            };
            match resolve(document, entry)? {
                Object::String(string) => caps::text(&string)?,
                _ => {
                    return Err(Error::malformed(
                        "an OPI /F file specification name must be a string",
                    ));
                }
            }
        }
        _ => {
            return Err(Error::malformed(
                "an OPI /F must be a file specification string or dictionary",
            ));
        }
    };
    if text.is_empty() {
        return Err(Error::malformed(
            "an OPI /F file specification must not be empty",
        ));
    }
    Ok(text)
}

/// An optional OPI string entry, bounded by the text cap.
fn opi_bytes(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<Vec<u8>>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match resolve(document, value)? {
        Object::Null => Ok(None),
        Object::String(string) => {
            let bytes = string.as_bytes();
            if bytes.len() > caps::MAX_TEXT_BYTES {
                return Err(Error::TooMany {
                    what,
                    limit: caps::MAX_TEXT_BYTES,
                });
            }
            Ok(Some(bytes.to_vec()))
        }
        _ => Err(Error::malformed(what)),
    }
}

/// An optional OPI text-string entry, bounded by the text cap.
fn opi_text(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<String>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match resolve(document, value)? {
        Object::Null => Ok(None),
        Object::String(string) => Ok(Some(caps::text_named(&string, what)?)),
        _ => Err(Error::malformed(what)),
    }
}

/// An optional OPI name entry, bounded by the name cap.
fn opi_name(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<String>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match resolve(document, value)? {
        Object::Null => Ok(None),
        Object::Name(name) => Ok(Some(caps::bytes(&name)?)),
        _ => Err(Error::malformed(what)),
    }
}

/// An optional OPI boolean entry.
fn opi_bool(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<bool>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match resolve(document, value)? {
        Object::Null => Ok(None),
        Object::Boolean(flag) => Ok(Some(flag)),
        _ => Err(Error::malformed(what)),
    }
}

/// An optional OPI finite number entry.
fn opi_number(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<f64>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match resolve(document, value)? {
        Object::Null => Ok(None),
        Object::Integer(number) => Ok(Some(number as f64)),
        Object::Real(number) if number.is_finite() => Ok(Some(number)),
        _ => Err(Error::malformed(what)),
    }
}

/// An optional OPI array of finite numbers, capped at [`MAX_OPI_ARRAY`].
fn opi_numbers(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<Vec<f64>>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match resolve(document, value)? {
        Object::Null => Ok(None),
        Object::Array(items) => {
            if items.len() > MAX_OPI_ARRAY {
                return Err(Error::TooMany {
                    what,
                    limit: MAX_OPI_ARRAY,
                });
            }
            let mut values = Vec::with_capacity(items.len());
            for item in &items {
                match resolve(document, item)? {
                    Object::Integer(number) => values.push(number as f64),
                    Object::Real(number) if number.is_finite() => values.push(number),
                    _ => return Err(Error::malformed(what)),
                }
            }
            Ok(Some(values))
        }
        _ => Err(Error::malformed(what)),
    }
}

/// An optional OPI array of exactly two finite numbers.
fn opi_pair(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<[f64; 2]>> {
    let Some(values) = opi_numbers(document, dict, key, what)? else {
        return Ok(None);
    };
    if values.len() != 2 {
        return Err(Error::malformed(what));
    }
    Ok(Some([values[0], values[1]]))
}

/// An optional OPI rectangle array of exactly four finite numbers.
fn opi_rect(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<Rect>> {
    let Some(values) = opi_numbers(document, dict, key, what)? else {
        return Ok(None);
    };
    if values.len() != 4 {
        return Err(Error::malformed(what));
    }
    Ok(Some(Rect::new(values[0], values[1], values[2], values[3])))
}

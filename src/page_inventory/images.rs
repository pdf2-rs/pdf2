//! Image XObjects and inline images used by a page.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::inline_scan;
use crate::object::{Dictionary, Object, ObjectId};
use crate::page::Page;

use super::{check_entries, dict_bool, dict_int, dict_name, name_text, resolve, resolve_subdict};

/// Most colourants one `/DeviceN` colour space may name, matching the
/// renderer's `MAX_DEVICEN_COMPONENTS` limit.
const MAX_DEVICEN_COLOURANTS: usize = 32;

/// One image discovered on a page: an image XObject resource or an inline
/// image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageImage {
    /// Resource name in `/Resources /XObject`; `None` for an inline image.
    pub name: Option<String>,
    /// The XObject's indirect object id, when the resource entry is a
    /// reference.
    pub object: Option<ObjectId>,
    /// Whether the image is an inline image (`BI`/`ID`/`EI`) scanned from the
    /// page content streams.
    pub inline: bool,
    /// `/Width` in samples.
    pub width: Option<i64>,
    /// `/Height` in samples.
    pub height: Option<i64>,
    /// `/BitsPerComponent`.
    pub bits_per_component: Option<i64>,
    /// Readable `/ColorSpace` summary such as `DeviceRGB` or
    /// `Indexed(DeviceRGB)`.
    pub color_space: Option<String>,
    /// `/Filter` names in chain order, with inline abbreviations expanded.
    pub filters: Vec<String>,
    /// Mask summary: `imageMask`, `softMask`, `stencilMask` and `colorKey`
    /// joined with `+` when several are present.
    pub mask: Option<String>,
    /// First `/Predictor` stated in `/DecodeParms`, dictionary or array form.
    pub predictor: Option<i64>,
    /// `/Interpolate` flag, defaulting to `false`.
    pub interpolate: bool,
}

/// Metadata shared by resource and inline images.
struct ImageDetails {
    width: Option<i64>,
    height: Option<i64>,
    bits_per_component: Option<i64>,
    color_space: Option<String>,
    filters: Vec<String>,
    mask: Option<String>,
    predictor: Option<i64>,
    interpolate: bool,
}

/// Build the page's image inventory: resource images, then inline images.
pub(super) fn page_images(document: &Document, index: usize) -> Result<Vec<PageImage>> {
    document.with_page(index, |page| {
        let mut images = resource_images(document, page)?;
        let content = document.page_content(page)?;
        for inline in inline_scan::inline_images(&content)? {
            let details = extract_image(document, &inline.dict)?;
            images.push(PageImage {
                name: None,
                object: None,
                inline: true,
                width: details.width,
                height: details.height,
                bits_per_component: details.bits_per_component,
                color_space: details.color_space,
                filters: details.filters,
                mask: details.mask,
                predictor: details.predictor,
                interpolate: details.interpolate,
            });
        }
        Ok(images)
    })
}

/// Image XObjects listed in the page's effective `/Resources /XObject`.
fn resource_images(document: &Document, page: &Page) -> Result<Vec<PageImage>> {
    let Some(xobjects) = resolve_subdict(
        document,
        page.resources.as_ref(),
        b"XObject",
        "a page /Resources /XObject dictionary",
    )?
    else {
        return Ok(Vec::new());
    };
    check_entries(xobjects.len(), "page /XObject resource entries")?;
    let mut entries = Vec::new();
    for (name, value) in xobjects.entries() {
        let object = value.as_reference();
        let resolved = resolve(document, value)?;
        let (dict, is_image) = match &resolved {
            Object::Stream(stream) => {
                let dict = stream.dict();
                let subtype = dict_name(document, dict, b"Subtype")?;
                (dict, subtype.as_deref() == Some("Image"))
            }
            Object::Dictionary(dict) => {
                let subtype = dict_name(document, dict, b"Subtype")?;
                (dict, subtype.as_deref() == Some("Image"))
            }
            _ => continue,
        };
        if !is_image {
            continue;
        }
        let details = extract_image(document, dict)?;
        entries.push(PageImage {
            name: Some(name_text(name)?),
            object,
            inline: false,
            width: details.width,
            height: details.height,
            bits_per_component: details.bits_per_component,
            color_space: details.color_space,
            filters: details.filters,
            mask: details.mask,
            predictor: details.predictor,
            interpolate: details.interpolate,
        });
    }
    Ok(entries)
}

/// Extract the metadata fields from one image dictionary (resource or inline).
fn extract_image(document: &Document, dict: &Dictionary) -> Result<ImageDetails> {
    let width = dict_int(document, dict, b"Width")?;
    let height = dict_int(document, dict, b"Height")?;
    let bits_per_component = dict_int(document, dict, b"BitsPerComponent")?;
    let color_space = color_space_label(document, dict.get(b"ColorSpace"), 0)?;
    let filters = filter_names(document, dict.get(b"Filter"))?;
    let predictor = predictor_of(document, dict.get(b"DecodeParms"))?;
    let interpolate = dict_bool(document, dict, b"Interpolate")?.unwrap_or(false);
    let mask = mask_label(document, dict)?;
    Ok(ImageDetails {
        width,
        height,
        bits_per_component,
        color_space,
        filters,
        mask,
        predictor,
        interpolate,
    })
}

/// `/ColorSpace` as a readable summary such as `DeviceRGB` or
/// `Indexed(DeviceRGB)`.
pub(crate) fn color_space_label(
    document: &Document,
    value: Option<&Object>,
    depth: usize,
) -> Result<Option<String>> {
    if depth > 8 {
        return Ok(None);
    }
    let Some(value) = value else {
        return Ok(None);
    };
    match resolve(document, value)? {
        Object::Null => Ok(None),
        Object::Name(name) => Ok(Some(name_text(&name)?)),
        Object::Array(items) => {
            let Some(first) = items.first() else {
                return Ok(None);
            };
            let Object::Name(name) = resolve(document, first)? else {
                return Ok(None);
            };
            let kind = name_text(&name)?;
            match kind.as_str() {
                "ICCBased" | "CalRGB" | "CalGray" | "Lab" | "Pattern" => Ok(Some(kind)),
                "Indexed" => {
                    let base = match items.get(1) {
                        Some(base) => {
                            color_space_label(document, Some(base), depth + 1)?.unwrap_or_default()
                        }
                        None => String::new(),
                    };
                    Ok(Some(if base.is_empty() {
                        String::from("Indexed")
                    } else {
                        format!("Indexed({base})")
                    }))
                }
                "Separation" => {
                    let spot = match items.get(1) {
                        Some(value) => match resolve(document, value)? {
                            Object::Name(name) => name_text(&name)?,
                            _ => String::new(),
                        },
                        None => String::new(),
                    };
                    Ok(Some(if spot.is_empty() {
                        String::from("Separation")
                    } else {
                        format!("Separation({spot})")
                    }))
                }
                "DeviceN" => {
                    let mut names = Vec::new();
                    if let Some(value) = items.get(1)
                        && let Object::Array(list) = resolve(document, value)?
                    {
                        if list.len() > MAX_DEVICEN_COLOURANTS {
                            return Err(Error::TooMany {
                                what: "a /DeviceN colourant array",
                                limit: MAX_DEVICEN_COLOURANTS,
                            });
                        }
                        for item in &list {
                            if let Object::Name(name) = resolve(document, item)? {
                                names.push(name_text(&name)?);
                            }
                        }
                    }
                    Ok(Some(if names.is_empty() {
                        String::from("DeviceN")
                    } else {
                        format!("DeviceN({})", names.join(","))
                    }))
                }
                _ => Ok(Some(kind)),
            }
        }
        _ => Ok(None),
    }
}

/// The `/Filter` names, with abbreviated inline filter names expanded.
pub(crate) fn filter_names(document: &Document, value: Option<&Object>) -> Result<Vec<String>> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    match resolve(document, value)? {
        Object::Null => Ok(Vec::new()),
        Object::Name(name) => Ok(vec![canonical_filter(&name)?]),
        Object::Array(items) => {
            check_entries(items.len(), "a /Filter chain")?;
            let mut names = Vec::with_capacity(items.len());
            for item in &items {
                match resolve(document, item)? {
                    Object::Name(name) => names.push(canonical_filter(&name)?),
                    Object::Null => {}
                    _ => {
                        return Err(Error::malformed("a /Filter array entry that is not a name"));
                    }
                }
            }
            Ok(names)
        }
        _ => Err(Error::malformed(
            "/Filter must be a name or an array of names",
        )),
    }
}

fn canonical_filter(name: &[u8]) -> Result<String> {
    let mapped: &[u8] = match name {
        b"Fl" => b"FlateDecode",
        b"LZW" => b"LZWDecode",
        b"A85" => b"ASCII85Decode",
        b"AHx" => b"ASCIIHexDecode",
        b"RL" => b"RunLengthDecode",
        b"CCF" => b"CCITTFaxDecode",
        b"DCT" => b"DCTDecode",
        b"JPX" => b"JPXDecode",
        b"JBIG2" => b"JBIG2Decode",
        other => other,
    };
    name_text(mapped)
}

/// The first `/Predictor` stated in `/DecodeParms` (`dict` or array form).
fn predictor_of(document: &Document, value: Option<&Object>) -> Result<Option<i64>> {
    let Some(value) = value else {
        return Ok(None);
    };
    match resolve(document, value)? {
        Object::Dictionary(parms) => predictor_in_dict(document, &parms),
        Object::Array(items) => {
            for item in &items {
                if let Object::Dictionary(parms) = resolve(document, item)?
                    && let Some(predictor) = predictor_in_dict(document, &parms)?
                {
                    return Ok(Some(predictor));
                }
            }
            Ok(None)
        }
        _ => Ok(None),
    }
}

fn predictor_in_dict(document: &Document, dict: &Dictionary) -> Result<Option<i64>> {
    let Some(value) = dict.get(b"Predictor") else {
        return Ok(None);
    };
    Ok(match resolve(document, value)? {
        Object::Integer(predictor) => Some(predictor),
        _ => None,
    })
}

/// A summary of the image's mask entries: `imageMask`, `softMask`,
/// `stencilMask` and `colorKey`, joined with `+` when several are present.
fn mask_label(document: &Document, dict: &Dictionary) -> Result<Option<String>> {
    let mut parts = Vec::new();
    if dict_bool(document, dict, b"ImageMask")?.unwrap_or(false) {
        parts.push("imageMask");
    }
    if let Some(value) = dict.get(b"SMask")
        && !matches!(resolve(document, value)?, Object::Null)
    {
        parts.push("softMask");
    }
    if let Some(value) = dict.get(b"Mask") {
        match resolve(document, value)? {
            Object::Null => {}
            Object::Array(_) => parts.push("colorKey"),
            _ => parts.push("stencilMask"),
        }
    }
    if parts.is_empty() {
        Ok(None)
    } else {
        Ok(Some(parts.join("+")))
    }
}

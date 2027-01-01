//! Image object dictionary details (§8.9.5 Table 87, §8.9.6).
//!
//! [`Document::page_image_object_details`] reads the `/Decode`, `/ImageMask`,
//! `/Mask`, `/SMask`, `/Matte`, `/Interpolate` and `/Intent` entries of each
//! image a page uses, in the same order as [`Document::page_images`]: image
//! XObjects in the page's effective `/Resources /XObject` dictionary, then
//! inline images in content-stream order. [`ImageObjectEntries`] is the
//! parallel authoring payload used by
//! [`set_page_image_object_entries`](crate::MutableDocument::set_page_image_object_entries)
//! and
//! [`clear_page_image_object_entries`](crate::MutableDocument::clear_page_image_object_entries).

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::indirect::resolve_chain_with_id;
use crate::inline_scan;
use crate::object::{Dictionary, Object, ObjectId, Stream};
use crate::page::Page;
use crate::page_image_intent::image_intent;
use crate::page_inventory::{check_entries, dict_name, name_text, resolve, resolve_subdict};

/// Most numbers one `/Decode` or colour-key `/Mask` array may hold.
const MAX_IMAGE_DECODE_VALUES: usize = 64;

/// Most colour components one `/Matte` array may hold.
const MAX_IMAGE_MATTE_COMPONENTS: usize = 32;

/// `/Mask` entry of one image object (§8.9.6.4).
#[derive(Debug, Clone, PartialEq)]
pub enum ImageObjectMask {
    /// `/Mask [min max ...]`: colour-key masking ranges, one minimum and one
    /// maximum value per colour component.
    ColorKey(Vec<f64>),
    /// `/Mask n 0 R`: an indirect reference to a stencil-mask image XObject.
    Stencil(ObjectId),
}

/// Image object dictionary details of one page image (§8.9.5 Table 87).
#[derive(Debug, Clone, PartialEq)]
pub struct ImageObjectDetail {
    /// Resource name in `/Resources /XObject`; `None` for an inline image.
    pub name: Option<String>,
    /// The XObject's indirect object id, when the resource entry is a
    /// reference.
    pub object: Option<ObjectId>,
    /// Whether the image is an inline image (`BI`/`ID`/`EI`) scanned from the
    /// page content streams.
    pub inline: bool,
    /// `/Decode` output-value pairs, absent when the entry is missing or
    /// null.
    pub decode: Option<Vec<f64>>,
    /// `/ImageMask` stencil-mask flag, defaulting to `false` when missing or
    /// null.
    pub image_mask: bool,
    /// `/Mask` entry, absent when the entry is missing or null.
    pub mask: Option<ImageObjectMask>,
    /// Indirect object id of the `/SMask` soft-mask image XObject stream,
    /// absent when the entry is missing or null.
    pub soft_mask: Option<ObjectId>,
    /// `/Matte` premultiplied soft-mask backdrop colour components, absent
    /// when the entry is missing or null.
    pub matte: Option<Vec<f64>>,
    /// `/Interpolate` flag, defaulting to `false` when missing or null.
    pub interpolate: bool,
    /// `/Intent` rendering-intent name, absent when the entry is missing or
    /// null.
    pub intent: Option<String>,
}

/// Image object dictionary entries to write onto one named image XObject
/// resource (§8.9.5 Table 87).
///
/// Each `Some` value writes the matching entry; `None` removes it while
/// preserving existing unrelated image keys.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ImageObjectEntries {
    /// `/Decode` output-value pairs: one minimum and one maximum value per
    /// colour component.
    pub decode: Option<Vec<f64>>,
    /// `/ImageMask` stencil-mask flag.
    pub image_mask: Option<bool>,
    /// `/Interpolate` flag.
    pub interpolate: Option<bool>,
}

/// Validate an image `/Decode` array: one finite minimum and maximum pair per
/// colour component.
pub(crate) fn validate_decode_values(values: &[f64]) -> Result<()> {
    validate_pairs(
        values,
        "an image /Decode array must hold one minimum and one maximum output value per colour component",
        "an image /Decode array must hold finite numbers",
        "an image /Decode array",
    )
}

/// Validate an image `/Mask` colour-key array: one finite minimum and maximum
/// range per colour component.
fn validate_color_key(values: &[f64]) -> Result<()> {
    validate_pairs(
        values,
        "an image /Mask colour-key array must hold one minimum and one maximum value per colour component",
        "an image /Mask colour-key array must hold finite numbers",
        "an image /Mask colour-key array",
    )
}

fn validate_pairs(
    values: &[f64],
    shape: &'static str,
    finite: &'static str,
    what: &'static str,
) -> Result<()> {
    if values.is_empty() || !values.len().is_multiple_of(2) {
        return Err(Error::malformed(shape));
    }
    if values.len() > MAX_IMAGE_DECODE_VALUES {
        return Err(Error::TooMany {
            what,
            limit: MAX_IMAGE_DECODE_VALUES,
        });
    }
    if !values.iter().all(|value| value.is_finite()) {
        return Err(Error::malformed(finite));
    }
    Ok(())
}

/// Fields shared by resource and inline image details.
struct ImageObjectFields {
    decode: Option<Vec<f64>>,
    image_mask: bool,
    mask: Option<ImageObjectMask>,
    soft_mask: Option<ObjectId>,
    matte: Option<Vec<f64>>,
    interpolate: bool,
    intent: Option<String>,
}

impl Document {
    /// Read the image object dictionary details of every image used by page
    /// `index` (§8.9.5 Table 87, §8.9.6).
    ///
    /// Entries are returned in the same order as [`Document::page_images`]:
    /// image XObjects from the page's effective `/Resources /XObject` in
    /// dictionary order, followed by inline images in content-stream order.
    /// Non-image XObjects and non-dictionary entries are skipped.
    ///
    /// `/Decode` must be an array of finite number pairs (at most 64 numbers)
    /// and `/Matte` an array of 1 to 32 finite colour components. `/Mask` is
    /// either a colour-key array of finite minimum and maximum pairs (at most
    /// 64 numbers) or an indirect reference to an image XObject stream reported
    /// as [`ImageObjectMask::Stencil`]. `/SMask` must be an indirect reference
    /// to an image XObject stream. `/ImageMask` and `/Interpolate` must be
    /// booleans, and `/Intent` a standard rendering intent as validated by
    /// [`Document::page_image_intents`]. A missing or null entry is reported as
    /// absent, with `/ImageMask` and `/Interpolate` defaulting to `false`.
    ///
    /// An absent `/XObject` resource dictionary returns an empty list (except
    /// for inline images); a non-dictionary `/Resources /XObject`, more than
    /// 4096 resource entries, a cyclic or over-deep indirect reference, an
    /// over-long name, more than 4096 inline images, a malformed inline image
    /// dictionary, a malformed entry value and an out-of-range page index are
    /// refused.
    pub fn page_image_object_details(&self, index: usize) -> Result<Vec<ImageObjectDetail>> {
        self.with_page(index, |page| {
            let mut details = resource_image_details(self, page)?;
            let content = self.page_content(page)?;
            for inline in inline_scan::inline_images(&content)? {
                let fields = image_object_fields(self, &inline.dict)?;
                details.push(ImageObjectDetail {
                    name: None,
                    object: None,
                    inline: true,
                    decode: fields.decode,
                    image_mask: fields.image_mask,
                    mask: fields.mask,
                    soft_mask: fields.soft_mask,
                    matte: fields.matte,
                    interpolate: fields.interpolate,
                    intent: fields.intent,
                });
            }
            Ok(details)
        })
    }
}

/// Image XObjects listed in the page's effective `/Resources /XObject`.
fn resource_image_details(document: &Document, page: &Page) -> Result<Vec<ImageObjectDetail>> {
    let Some(xobjects) = resolve_subdict(
        document,
        page.resources.as_ref(),
        b"XObject",
        "a page /Resources /XObject dictionary",
    )?
    else {
        return Ok(Vec::new());
    };
    check_entries(xobjects.entries().len(), "page /XObject resource entries")?;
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
        let fields = image_object_fields(document, dict)?;
        entries.push(ImageObjectDetail {
            name: Some(name_text(name)?),
            object,
            inline: false,
            decode: fields.decode,
            image_mask: fields.image_mask,
            mask: fields.mask,
            soft_mask: fields.soft_mask,
            matte: fields.matte,
            interpolate: fields.interpolate,
            intent: fields.intent,
        });
    }
    Ok(entries)
}

/// Extract the object dictionary fields from one image dictionary.
fn image_object_fields(document: &Document, dict: &Dictionary) -> Result<ImageObjectFields> {
    Ok(ImageObjectFields {
        decode: read_decode(document, dict)?,
        image_mask: read_flag(
            document,
            dict,
            b"ImageMask",
            "an image /ImageMask entry must be a boolean",
        )?
        .unwrap_or(false),
        mask: read_mask(document, dict)?,
        soft_mask: read_soft_mask(document, dict)?,
        matte: read_matte(document, dict)?,
        interpolate: read_flag(
            document,
            dict,
            b"Interpolate",
            "an image /Interpolate entry must be a boolean",
        )?
        .unwrap_or(false),
        intent: image_intent(document, dict)?,
    })
}

fn read_flag(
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

fn read_decode(document: &Document, dict: &Dictionary) -> Result<Option<Vec<f64>>> {
    let Some(value) = dict.get(b"Decode") else {
        return Ok(None);
    };
    let what = "an image /Decode entry must be an array of finite output-value pairs";
    match resolve(document, value)? {
        Object::Null => Ok(None),
        Object::Array(items) => {
            if items.len() > MAX_IMAGE_DECODE_VALUES {
                return Err(Error::TooMany {
                    what: "an image /Decode array",
                    limit: MAX_IMAGE_DECODE_VALUES,
                });
            }
            let values = number_list(document, &items, what)?;
            validate_decode_values(&values)?;
            Ok(Some(values))
        }
        _ => Err(Error::malformed(what)),
    }
}

fn read_matte(document: &Document, dict: &Dictionary) -> Result<Option<Vec<f64>>> {
    let Some(value) = dict.get(b"Matte") else {
        return Ok(None);
    };
    let what = "an image /Matte entry must be an array of finite colour components";
    match resolve(document, value)? {
        Object::Null => Ok(None),
        Object::Array(items) => {
            if items.len() > MAX_IMAGE_MATTE_COMPONENTS {
                return Err(Error::TooMany {
                    what: "an image /Matte array",
                    limit: MAX_IMAGE_MATTE_COMPONENTS,
                });
            }
            if items.is_empty() {
                return Err(Error::malformed(what));
            }
            Ok(Some(number_list(document, &items, what)?))
        }
        _ => Err(Error::malformed(what)),
    }
}

fn read_mask(document: &Document, dict: &Dictionary) -> Result<Option<ImageObjectMask>> {
    let Some(value) = dict.get(b"Mask") else {
        return Ok(None);
    };
    let (id, resolved) = resolve_chain_with_id(document, value)?;
    match resolved {
        Object::Null => Ok(None),
        Object::Array(items) => {
            if items.len() > MAX_IMAGE_DECODE_VALUES {
                return Err(Error::TooMany {
                    what: "an image /Mask colour-key array",
                    limit: MAX_IMAGE_DECODE_VALUES,
                });
            }
            let what = "an image /Mask colour-key array must hold finite minimum and maximum pairs";
            let values = number_list(document, &items, what)?;
            validate_color_key(&values)?;
            Ok(Some(ImageObjectMask::ColorKey(values)))
        }
        Object::Stream(stream) => {
            let what = "an image /Mask stencil entry must reference an image XObject stream";
            let id = id.ok_or_else(|| Error::malformed(what))?;
            require_image_stream(
                document,
                &stream,
                "an image /Mask stencil stream must be an image XObject",
            )?;
            Ok(Some(ImageObjectMask::Stencil(id)))
        }
        _ => Err(Error::malformed(
            "an image /Mask entry must be a colour-key array or a stencil image XObject stream reference",
        )),
    }
}

fn read_soft_mask(document: &Document, dict: &Dictionary) -> Result<Option<ObjectId>> {
    let Some(value) = dict.get(b"SMask") else {
        return Ok(None);
    };
    let what = "an image /SMask entry must reference an image XObject stream";
    let (id, resolved) = resolve_chain_with_id(document, value)?;
    match resolved {
        Object::Null => Ok(None),
        Object::Stream(stream) => {
            let id = id.ok_or_else(|| Error::malformed(what))?;
            require_image_stream(document, &stream, what)?;
            Ok(Some(id))
        }
        _ => Err(Error::malformed(what)),
    }
}

fn require_image_stream(document: &Document, stream: &Stream, what: &'static str) -> Result<()> {
    if dict_name(document, stream.dict(), b"Subtype")?.as_deref() == Some("Image") {
        Ok(())
    } else {
        Err(Error::malformed(what))
    }
}

fn number_list(document: &Document, items: &[Object], what: &'static str) -> Result<Vec<f64>> {
    let mut values = Vec::with_capacity(items.len());
    for item in items {
        let value = match resolve(document, item)? {
            Object::Integer(value) => value as f64,
            Object::Real(value) if value.is_finite() => value,
            _ => return Err(Error::malformed(what)),
        };
        values.push(value);
    }
    Ok(values)
}

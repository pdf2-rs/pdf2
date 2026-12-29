//! Page `/Thumb` thumbnail images (§12.3.4, Table 30 `/Thumb`).
//!
//! A thumbnail is an image stream carried by the page dictionary. Reading
//! validates the image dictionary, decodes non-image filters and leaves the
//! terminal image codec (`/DCTDecode`, `/JPXDecode`, `/JBIG2Decode` or
//! `/CCITTFaxDecode`) to the caller, matching [`Document::image_stream_data`].

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, Stream};
use crate::writer_support::deflate;

/// Largest thumbnail width or height accepted, matching the 16-bit image
/// dictionary fields.
pub const MAX_THUMBNAIL_DIMENSION: u32 = 65_535;

/// A page's `/Thumb` thumbnail image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageThumbnail {
    /// Width in samples.
    pub width: u32,
    /// Height in samples.
    pub height: u32,
    /// `/BitsPerComponent`, when the thumbnail states it.
    pub bits_per_component: Option<u32>,
    /// Readable `/ColorSpace` summary, such as `DeviceRGB` or
    /// `Indexed(DeviceRGB)`.
    pub color_space: Option<String>,
    /// `/Filter` names in chain order, with abbreviations expanded.
    pub filters: Vec<String>,
    /// Image payload with non-image filters decoded and the terminal image
    /// codec retained for the caller.
    pub data: Vec<u8>,
}

impl Document {
    /// Read page `index`'s `/Thumb` thumbnail image (Table 30, §12.3.4).
    ///
    /// Returns `None` when the page has no `/Thumb` entry, is direct, or the
    /// entry is `null`. A non-stream `/Thumb`, a stream whose `/Subtype` is
    /// not `/Image`, a stream without positive integer `/Width` and `/Height`
    /// within [`MAX_THUMBNAIL_DIMENSION`], a non-positive `/BitsPerComponent`
    /// and malformed metadata are refused. The payload has every non-image
    /// filter decoded and the terminal image codec left in place.
    pub fn page_thumbnail(&self, index: usize) -> Result<Option<PageThumbnail>> {
        let page = self.page(index)?;
        let Some(page_id) = page.id else {
            return Ok(None);
        };
        let page_object = self.get_object(page_id)?;
        let Some(page_dict) = page_object.as_dict() else {
            return Err(Error::malformed("the page object is not a dictionary"));
        };
        let Some(thumb) = page_dict.get(b"Thumb").cloned() else {
            return Ok(None);
        };
        let stream = match self.resolve_shallow(Some(&thumb))? {
            Some(Object::Stream(stream)) => stream,
            Some(Object::Null) | None => return Ok(None),
            Some(_) => return Err(Error::malformed("page /Thumb must be an image stream")),
        };
        let dict = stream.dict();
        if let Some(subtype) = dict.get(b"Subtype") {
            match crate::page_inventory::resolve(self, subtype)? {
                Object::Null => {}
                Object::Name(name) if name.as_slice() == b"Image" => {}
                _ => return Err(Error::malformed("page /Thumb must be an image stream")),
            }
        }
        let width = thumbnail_dimension(
            self,
            dict,
            b"Width",
            "page /Thumb /Width must be between 1 and 65535",
        )?;
        let height = thumbnail_dimension(
            self,
            dict,
            b"Height",
            "page /Thumb /Height must be between 1 and 65535",
        )?;
        let bits_per_component =
            match crate::page_inventory::dict_int(self, dict, b"BitsPerComponent")? {
                Some(value) if (1..=16).contains(&value) => Some(value as u32),
                Some(_) => {
                    return Err(Error::malformed(
                        "page /Thumb /BitsPerComponent must be between 1 and 16",
                    ));
                }
                None => None,
            };
        let color_space =
            crate::page_inventory::color_space_label(self, dict.get(b"ColorSpace"), 0)?;
        let filters = crate::page_inventory::filter_names(self, dict.get(b"Filter"))?;
        let data = match thumb.as_reference() {
            Some(id) => self.image_stream_data(id)?,
            None => self.image_stream_data_of(&stream)?,
        };
        Ok(Some(PageThumbnail {
            width,
            height,
            bits_per_component,
            color_space,
            filters,
            data,
        }))
    }
}

fn thumbnail_dimension(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
    out_of_range: &'static str,
) -> Result<u32> {
    match crate::page_inventory::dict_int(document, dict, key)? {
        Some(value) if value > 0 && value <= i64::from(MAX_THUMBNAIL_DIMENSION) => Ok(value as u32),
        Some(_) => Err(Error::malformed(out_of_range)),
        None => Err(Error::malformed("page /Thumb must be an image stream")),
    }
}

/// Build the Flate-compressed `/DeviceRGB` 8-bit thumbnail stream for `rgb`.
///
/// Dimensions must be positive and at most [`MAX_THUMBNAIL_DIMENSION`], and
/// `rgb` must hold exactly `width × height × 3` bytes. All checks run before
/// the compression, so a refusal allocates nothing.
pub(crate) fn thumbnail_stream(width: u32, height: u32, rgb: &[u8]) -> Result<Stream> {
    if width == 0 || height == 0 {
        return Err(Error::malformed(
            "thumbnail width and height must be positive",
        ));
    }
    if width > MAX_THUMBNAIL_DIMENSION || height > MAX_THUMBNAIL_DIMENSION {
        return Err(Error::malformed(
            "thumbnail width and height must not exceed 65535",
        ));
    }
    let expected = usize::try_from(width)
        .ok()
        .and_then(|width| {
            usize::try_from(height)
                .ok()
                .and_then(|height| width.checked_mul(height))
        })
        .and_then(|pixels| pixels.checked_mul(3))
        .ok_or_else(|| Error::malformed("thumbnail dimensions overflow"))?;
    if rgb.len() != expected {
        return Err(Error::malformed(
            "thumbnail RGB data length must equal width × height × 3",
        ));
    }
    let data = deflate(rgb);
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("XObject"));
    dict.insert("Subtype", Object::name("Image"));
    dict.insert("Width", Object::Integer(i64::from(width)));
    dict.insert("Height", Object::Integer(i64::from(height)));
    dict.insert("ColorSpace", Object::name("DeviceRGB"));
    dict.insert("BitsPerComponent", Object::Integer(8));
    dict.insert("Filter", Object::name("FlateDecode"));
    dict.insert("Length", Object::Integer(data.len() as i64));
    Ok(Stream::new(dict, data))
}

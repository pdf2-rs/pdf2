//! Extracting one page image's payload, including inline images.

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::inline_scan;

/// One page image's payload, with generic filters decoded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageData {
    /// The image bytes. Generic byte filters and predictors are decoded; when
    /// [`ImageData::codec`] is `Some`, the bytes remain encoded in that
    /// terminal image codec.
    pub bytes: Vec<u8>,
    /// The terminal image codec whose encoded payload `bytes` carries
    /// (`DCTDecode`, `JPXDecode`, `JBIG2Decode` or `CCITTFaxDecode`), or
    /// `None` when `bytes` are decoded samples.
    pub codec: Option<String>,
    /// Whether `bytes` are still encoded in a terminal image codec, equivalent
    /// to `codec.is_some()`.
    pub encoded: bool,
}

impl ImageData {
    /// Whether the payload is still encoded in a terminal image codec.
    pub fn is_encoded(&self) -> bool {
        self.encoded
    }
}

impl Document {
    /// The bytes of one page image, indexed in the same order as
    /// [`Document::page_images`].
    ///
    /// Generic filters (`/FlateDecode`, `/LZWDecode`, `/ASCIIHexDecode`,
    /// `/ASCII85Decode`, `/RunLengthDecode`) and their predictors are decoded.
    /// A terminal image codec (`/DCTDecode`, `/JPXDecode`, `/JBIG2Decode` or
    /// `/CCITTFaxDecode`) has any preceding generic filters decoded first and
    /// its payload returned still encoded, with [`ImageData::codec`] naming it
    /// and [`ImageData::is_encoded`] true. Inline images (`BI`/`ID`/`EI`) are
    /// decoded the same way from their payload range in the page content
    /// stream.
    ///
    /// An out-of-range page or image index, a resource image that is not a
    /// stream, a malformed or over-cap filter chain, an unknown filter, and
    /// output past the document's decoded-byte limit
    /// ([`Document::set_decoded_limit`]) are refused.
    pub fn page_image_data(&self, index: usize, image_index: usize) -> Result<ImageData> {
        let images = self.page_images(index)?;
        let Some(image) = images.get(image_index) else {
            return Err(Error::Malformed {
                what: "page image index is past the last image",
                offset: None,
            });
        };
        let codec = terminal_codec(&image.filters);
        let bytes = if image.inline {
            self.with_page(index, |page| {
                let content = self.page_content(page)?;
                let ordinal = images[..image_index]
                    .iter()
                    .filter(|entry| entry.inline)
                    .count();
                let inline = inline_scan::inline_images(&content)?;
                let Some(entry) = inline.get(ordinal) else {
                    return Err(Error::Malformed {
                        what: "an inline image payload that is missing",
                        offset: None,
                    });
                };
                let data = content.get(entry.start..entry.end).ok_or_else(|| {
                    Error::malformed("an inline image payload past the content stream")
                })?;
                let resolved = self.resolve_stream_entries(&entry.dict)?;
                self.decode_image_data(&resolved, data.to_vec())
            })?
        } else {
            let id = image
                .object
                .ok_or_else(|| Error::malformed("an image resource that is not a stream"))?;
            self.image_stream_data(id)?
        };
        let limit = self.decoded_limit();
        if bytes.len() > limit {
            return Err(Error::Limit {
                what: "a page image",
                limit,
            });
        }
        Ok(ImageData {
            bytes,
            encoded: codec.is_some(),
            codec,
        })
    }
}

/// The terminal codec named by the last filter, when it is an image codec.
fn terminal_codec(filters: &[String]) -> Option<String> {
    match filters.last().map(String::as_str) {
        Some("DCTDecode") => Some(String::from("DCTDecode")),
        Some("JPXDecode") => Some(String::from("JPXDecode")),
        Some("JBIG2Decode") => Some(String::from("JBIG2Decode")),
        Some("CCITTFaxDecode") => Some(String::from("CCITTFaxDecode")),
        _ => None,
    }
}

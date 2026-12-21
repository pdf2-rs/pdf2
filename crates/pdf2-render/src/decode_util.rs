//! Resolve image `/Decode` arrays that may be indirect references.

use pdf2::{Dictionary, Document, Object};

use crate::{Error, Result};

/// Refuse an `/ImageMask` whose declared pixel count exceeds the document's
/// decoded-bytes budget, before its stream is decoded or widened.
pub(crate) fn check_image_mask(document: &Document, width: u32, height: u32) -> Result<()> {
    let limit = document.decoded_limit();
    let pixels = (width as usize).checked_mul(height as usize);
    if pixels.is_none_or(|pixels| pixels > limit) {
        return Err(Error::Limit {
            what: "an image mask of the /Width and /Height it declares",
            limit,
        });
    }
    Ok(())
}

/// A dictionary's `/Decode` value, resolving one indirect reference.
pub(crate) fn resolved_decode(document: &Document, dict: &Dictionary) -> Result<Object> {
    match dict.get(b"Decode") {
        Some(value) => crate::image::resolve(document, Some(value)),
        None => Ok(Object::Null),
    }
}

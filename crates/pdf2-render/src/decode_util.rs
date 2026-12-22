//! Resolve image `/Decode` arrays that may be indirect references.

use pdf2::{Dictionary, Document, Object};

use crate::{Error, Result};

/// The document's decoded-bytes budget as an [`Error::Limit`] naming `what`.
pub(crate) fn limit_error(document: &Document, what: &'static str) -> Error {
    Error::Limit {
        what,
        limit: document.decoded_limit(),
    }
}

/// Refuse a render-side allocation when its checked byte count is past the
/// document's decoded-bytes budget, naming the allocation in [`Error::Limit`].
pub(crate) fn check_allocation(
    document: &Document,
    bytes: Option<usize>,
    what: &'static str,
) -> Result<()> {
    if bytes.is_none_or(|bytes| bytes > document.decoded_limit()) {
        return Err(limit_error(document, what));
    }
    Ok(())
}

/// Refuse a decoded image's sample buffer plus its RGB output raster, and any
/// auxiliary mask storage, when their checked total exceeds the budget.
pub(crate) fn check_image_raster(
    document: &Document,
    samples: usize,
    cells: usize,
    extra: usize,
    what: &'static str,
) -> Result<()> {
    let bytes = cells
        .checked_mul(3)
        .and_then(|raster| samples.checked_add(raster))
        .and_then(|bytes| bytes.checked_add(extra))
        .ok_or_else(|| limit_error(document, what))?;
    check_allocation(document, Some(bytes), what)
}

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

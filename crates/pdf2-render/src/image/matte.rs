//! Soft-mask image `/Matte` parsing and unblending (`11.6.5.2`).

use crate::{Error, Result};
use pdf2::{Document, Object, Stream};

use super::resolve;

/// A soft-mask image's `/Matte` colour array (`11.6.5.2`, Table 144).
pub(super) fn soft_mask_matte(
    document: &Document,
    mask: &Stream,
    components: usize,
) -> Result<Option<Vec<f64>>> {
    let Some(value) = mask.dict().get(b"Matte") else {
        return Ok(None);
    };
    let Object::Array(items) = resolve(document, Some(value))? else {
        return Err(Error::malformed("a /Matte that is not an array"));
    };
    if items.len() != components {
        return Err(Error::malformed(
            "a /Matte whose length differs from the image's components",
        ));
    }
    let values: Vec<f64> = items.iter().filter_map(Object::as_real).collect();
    if values.len() != items.len() {
        return Err(Error::malformed("a /Matte with a non-numeric entry"));
    }
    Ok(Some(values))
}

/// Invert `c' = m + a(c - m)` (`11.6.5.2`) to recover source component `c`
/// from the stored sample, matte `m` and mask sample `a`.
pub(super) fn unmatte(preblended: f64, matte: f64, alpha: f64) -> f64 {
    if alpha <= 0.0 {
        return matte.clamp(0.0, 1.0);
    }
    ((preblended - matte * (1.0 - alpha)) / alpha).clamp(0.0, 1.0)
}

//! Indirect scalar and array entries in `/Function` dictionaries.

use pdf2::{Dictionary, Document};

use crate::{Error, Result};

/// A sampled function's `/Size` integers, resolved entry by entry.
pub(crate) fn integers(document: &Document, dict: &Dictionary, key: &[u8]) -> Result<Vec<usize>> {
    let Some(value) = dict.get(key) else {
        return Err(Error::malformed("a sampled function without /Size"));
    };
    let Some(items) = crate::entries::array(document, value, 0, "a /Function parameter array")?
    else {
        return Err(Error::malformed("a sampled function without /Size"));
    };
    items
        .iter()
        .map(|item| {
            crate::entries::integer(document, Some(item), 1)?
                .and_then(|value| usize::try_from(value).ok())
                .ok_or(Error::malformed("a /Size that is not a positive integer"))
        })
        .collect()
}

/// A function parameter array of reals, resolved entry by entry.
pub(crate) fn reals(document: &Document, dict: &Dictionary, key: &[u8]) -> Result<Vec<f64>> {
    let Some(value) = dict.get(key) else {
        return Ok(Vec::new());
    };
    let Some(items) = crate::entries::array(document, value, 0, "a /Function parameter array")?
    else {
        return Ok(Vec::new());
    };
    items
        .iter()
        .map(|item| {
            crate::entries::real(document, Some(item), 1)?
                .ok_or(Error::malformed("a /Function array of numbers"))
        })
        .collect()
}

/// Consecutive real pairs from a function parameter array.
pub(crate) fn pairs(document: &Document, dict: &Dictionary, key: &[u8]) -> Result<Vec<(f64, f64)>> {
    let values = reals(document, dict, key)?;
    Ok(values
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| (pair[0], pair[1]))
        .collect())
}

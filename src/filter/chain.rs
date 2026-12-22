//! Applying a filter chain: the first `/Filter` is the outermost.

use super::{FilterSpec, MAX_FILTER_CHAIN, decode_filter_with_limit};
use crate::error::{Error, Result};
use alloc::vec::Vec;

/// Decode `data` through `chain` under `limit`, without copying the input
/// before the first filter's output replaces it.
pub(super) fn with_limit(data: &[u8], chain: &[FilterSpec], limit: usize) -> Result<Vec<u8>> {
    if chain.len() > MAX_FILTER_CHAIN {
        return Err(Error::TooMany {
            what: "filter chain",
            limit: MAX_FILTER_CHAIN,
        });
    }
    if data.len() > limit {
        return Err(Error::Limit {
            what: "the unfiltered stream",
            limit,
        });
    }
    let mut current = data.to_vec();
    if let Some((first, rest)) = chain.split_first() {
        current = decode_filter_with_limit(first.filter, data, first.parms.as_ref(), limit)?;
        for spec in rest {
            current = decode_filter_with_limit(spec.filter, &current, spec.parms.as_ref(), limit)?;
        }
    }
    Ok(current)
}

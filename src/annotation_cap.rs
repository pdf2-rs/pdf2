//! Bound aggregate annotation and link collections across pages.

use alloc::vec::Vec;

use crate::error::{Error, Result};

pub(crate) const MAX_AGGREGATE_ANNOTATIONS: usize = 65_536;

pub(crate) fn extend_indexed<T>(
    out: &mut Vec<(usize, T)>,
    index: usize,
    page: Vec<T>,
) -> Result<()> {
    if out.len() + page.len() > MAX_AGGREGATE_ANNOTATIONS {
        return Err(Error::TooMany {
            what: "annotations and links across pages",
            limit: MAX_AGGREGATE_ANNOTATIONS,
        });
    }
    out.extend(page.into_iter().map(|item| (index, item)));
    Ok(())
}

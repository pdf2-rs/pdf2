//! Shared bounded-container guards for untrusted documents.

use crate::error::{Error, Result};

pub(crate) const MAX_CONTAINER_ENTRIES: usize = 65_536;

pub(crate) fn check_container(entries: usize) -> Result<()> {
    if entries >= MAX_CONTAINER_ENTRIES {
        return Err(Error::TooMany {
            what: "container entries",
            limit: MAX_CONTAINER_ENTRIES,
        });
    }
    Ok(())
}

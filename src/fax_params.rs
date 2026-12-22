//! Allocation bounds for fax `/DecodeParms`.

use crate::error::{Error, Result};
use crate::fax::Params;

/// The widest line and most rows a fax decoder will allocate for.
///
/// Real T.4 Group 3 images cap at 1728 columns. `/Columns` and `/Rows` size
/// per-line buffers before any decoded output is checked, so an implausible
/// value must be refused before the allocation.
const MAX_COLUMNS: u32 = 100_000;
const MAX_ROWS: u32 = 100_000;

/// Refuse fax parameters whose per-line buffers would dwarf any real scan.
pub(crate) fn validate(params: &Params) -> Result<()> {
    if params.columns == 0 {
        return Err(Error::malformed("a fax image with zero columns"));
    }
    if params.columns > MAX_COLUMNS {
        return Err(Error::malformed("fax /Columns is implausibly large"));
    }
    if params.rows > MAX_ROWS {
        return Err(Error::malformed("fax /Rows is implausibly large"));
    }
    Ok(())
}

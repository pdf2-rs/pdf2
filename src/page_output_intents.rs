//! Per-page `/OutputIntents` override (§14.11.2 Table 30 / Table 31).

use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::intents::{OutputIntent, parse_output_intents};

impl Document {
    /// Read page `index`'s own `/OutputIntents` array (§14.11.2 Table 30).
    ///
    /// Returns `None` when the page has no `/OutputIntents` entry, the entry is
    /// `null`, or the page is direct. Entries are validated with the same
    /// dictionary shape, field decoding and 4096-entry caps as the catalog's
    /// [`Document::output_intents`]; a non-array `/OutputIntents` or a
    /// non-dictionary entry is refused. The catalog array is not consulted.
    pub fn page_output_intents(&self, index: usize) -> Result<Option<Vec<OutputIntent>>> {
        let Some(page_id) = self.page_object_id(index)? else {
            return Ok(None);
        };
        let page_object = self.get_object(page_id)?;
        let Some(page) = page_object.as_dict() else {
            return Err(Error::malformed("the page object is not a dictionary"));
        };
        let Some(value) = page.get(b"OutputIntents") else {
            return Ok(None);
        };
        parse_output_intents(self, value)
    }
}

//! Catalog `/NeedsRendering` flag (ISO 32000-2 §7.7.2 Table 29).

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::Object;

impl Document {
    /// Read the catalog's `/NeedsRendering` boolean (§7.7.2 Table 29).
    ///
    /// Returns `false` when the catalog has no `/NeedsRendering` entry or it
    /// is null. A present non-boolean value is refused as malformed.
    pub fn needs_rendering(&self) -> Result<bool> {
        let catalog = self.catalog_dict()?;
        let Some(value) = catalog.get(b"NeedsRendering") else {
            return Ok(false);
        };
        match self.resolve_shallow(Some(value))? {
            Some(Object::Boolean(value)) => Ok(value),
            Some(Object::Null) | None => Ok(false),
            Some(_) => Err(Error::malformed(
                "the catalog /NeedsRendering must be a boolean",
            )),
        }
    }
}

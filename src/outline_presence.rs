//! Early-exit presence check for the catalog's outline (bookmark) tree.

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::Object;

impl Document {
    /// Whether the catalog's `/Outlines` names at least one top-level item.
    ///
    /// Only the catalog entry, the outline root and its `/First` item are
    /// read; item fields and nested children are not resolved, so this is
    /// cheaper than [`Document::outlines`]. An absent or null `/Outlines`, and
    /// a root dictionary without `/First`, report `false`. A non-dictionary
    /// root or `/First` item, and an outline root that links back to itself
    /// through `/First` or `/Next`, are refused with the error
    /// [`Document::outlines`] reports for them.
    pub fn has_outlines(&self) -> Result<bool> {
        let catalog = self.catalog_dict()?;
        let Some(outlines) = catalog.get(b"Outlines") else {
            return Ok(false);
        };
        let root_id = match outlines {
            Object::Reference(id) => Some(*id),
            _ => None,
        };
        let root = self
            .resolve_shallow(Some(outlines))?
            .unwrap_or(Object::Null);
        if matches!(root, Object::Null) {
            return Ok(false);
        }
        let Object::Dictionary(dict) = root else {
            return Err(Error::malformed("catalog /Outlines is not a dictionary"));
        };
        let Some(first) = dict.get(b"First") else {
            return Ok(false);
        };
        if let Some(root_id) = root_id
            && matches!(first, Object::Reference(id) if *id == root_id)
        {
            return Err(outline_depth_error());
        }
        let Some(Object::Dictionary(item)) = self.resolve_shallow(Some(first))? else {
            return Err(Error::malformed("an outline item is not a dictionary"));
        };
        if let Some(root_id) = root_id {
            for key in [b"First".as_slice(), b"Next".as_slice()] {
                if let Some(Object::Reference(id)) = item.get(key)
                    && *id == root_id
                {
                    return Err(outline_depth_error());
                }
            }
        }
        Ok(true)
    }
}

fn outline_depth_error() -> Error {
    Error::malformed("the outline tree is nested too deeply")
}

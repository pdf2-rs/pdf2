//! Caret annotation symbol details (§12.5.6.5, Table 176).

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};
use crate::page::Rect;

/// Symbol names accepted by a `/Caret` annotation's `/Sy` entry.
pub const CARET_SYMBOLS: [&str; 2] = ["P", "None"];

/// One `/Caret` annotation's symbol details.
#[derive(Debug, Clone, PartialEq)]
pub struct CaretAnnotation {
    /// The annotation object id, when it is indirect.
    pub id: Option<ObjectId>,
    /// The annotation rectangle in page user space.
    pub rect: Rect,
    /// The `/Sy` symbol name (`P` for paragraph or `None`), when present.
    ///
    /// An absent or null `/Sy` entry reads as `None` (no symbol).
    pub symbol: Option<String>,
}

impl Document {
    /// Read every `/Caret` annotation on page `index`, in `/Annots` order.
    ///
    /// A missing or null `/Sy` reads as `None`; a name outside
    /// [`CARET_SYMBOLS`] or a non-name `/Sy` value is refused as malformed.
    pub fn page_caret_annotations(&self, index: usize) -> Result<Vec<CaretAnnotation>> {
        let mut out = Vec::new();
        for (id, dict) in self.annotation_dicts(index)? {
            if dict.subtype() != "Caret" {
                continue;
            }
            let rect = match dict.get(b"Rect") {
                Some(value) => crate::navigate::rect_from_array(self, value)?,
                None => continue,
            };
            let symbol = match dict.get(b"Sy") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::Name(name)) => {
                        let name = crate::caps::bytes(&name)?;
                        if !CARET_SYMBOLS.contains(&name.as_str()) {
                            return Err(Error::malformed(
                                "a Caret annotation /Sy must be P or None",
                            ));
                        }
                        Some(name)
                    }
                    Some(Object::Null) | None => None,
                    _ => {
                        return Err(Error::malformed("a Caret annotation /Sy must be a name"));
                    }
                },
                None => None,
            };
            out.push(CaretAnnotation { id, rect, symbol });
        }
        Ok(out)
    }
}

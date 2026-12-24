//! Measurement dictionaries (§12.9) on pages and annotations.

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::Object;

/// A `/Measure` dictionary attached to a page or annotation.
///
/// The standard defines `/Type /Measure` with an optional `/Subtype`; the
/// rectilinear subtype carries `/R`, a human-readable scale ratio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Measurement {
    /// `/Subtype` name, empty when the dictionary states none.
    pub subtype: String,
    /// `/R` scale ratio, when present.
    pub scale_ratio: Option<String>,
}

impl Document {
    /// Read the measurement dictionaries on a page and its annotations.
    ///
    /// The page's own `/Measure` comes first, then annotation dictionaries in
    /// `/Annots` order. A page without any returns an empty list.
    pub fn measurements(&self, page_index: usize) -> Result<Vec<Measurement>> {
        let Some(page_id) = self.with_pages(|pages| pages.get(page_index).map(|page| page.id))?
        else {
            return Err(Error::Malformed {
                what: "page index is past the last page",
                offset: None,
            });
        };
        let mut out = Vec::new();
        if let Some(id) = page_id
            && let Some(dict) = self.get_object(id)?.as_dict()
        {
            if let Some(measure) = dict.get(b"Measure")
                && let Some(parsed) = self.parse_measurement(measure)?
            {
                out.push(parsed);
            }
            if let Some(annots) = dict.get(b"Annots") {
                if let Object::Array(items) = annots
                    && items.len() > 4096
                {
                    return Err(Error::TooMany {
                        what: "page annotation entries",
                        limit: 4096,
                    });
                }
                if let Some(Object::Array(items)) = self.resolve_shallow(Some(annots))? {
                    if items.len() > 4096 {
                        return Err(Error::TooMany {
                            what: "page annotation entries",
                            limit: 4096,
                        });
                    }
                    for item in &items {
                        if let Some(Object::Dictionary(annotation)) =
                            self.resolve_shallow(Some(item))?
                            && let Some(measure) = annotation.get(b"Measure")
                            && let Some(parsed) = self.parse_measurement(measure)?
                        {
                            out.push(parsed);
                        }
                    }
                }
            }
        }
        Ok(out)
    }

    fn parse_measurement(&self, object: &Object) -> Result<Option<Measurement>> {
        let Some(Object::Dictionary(dict)) = self.resolve_shallow(Some(object))? else {
            return Ok(None);
        };
        if let Some(kind) = dict.get(b"Type")
            && let Some(name) = self
                .resolve_shallow(Some(kind))?
                .as_ref()
                .and_then(Object::as_name)
            && name != b"Measure"
        {
            return Ok(None);
        }
        let subtype = self
            .string_or_name(dict.get(b"Subtype"))?
            .unwrap_or_default();
        let scale_ratio = self.string_or_name(dict.get(b"R"))?;
        Ok(Some(Measurement {
            subtype,
            scale_ratio,
        }))
    }

    fn string_or_name(&self, value: Option<&Object>) -> Result<Option<String>> {
        let Some(value) = value else {
            return Ok(None);
        };
        Ok(match self.resolve_shallow(Some(value))? {
            Some(Object::String(string)) => Some(crate::caps::text(&string)?),
            Some(Object::Name(name)) => Some(crate::caps::bytes(&name)?),
            _ => None,
        })
    }
}

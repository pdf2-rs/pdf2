//! Page `/DPart` document-part linkage (§7.7.3.3 Table 31, §14.12.3).

use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};

/// Maximum number of entries accepted in a page `/DPart` target dictionary.
pub(crate) const MAX_PAGE_DPART_ENTRIES: usize = 4096;

impl Document {
    /// Read page `index`'s `/DPart` reference (§7.7.3.3 Table 31, §14.12.3).
    ///
    /// Returns the indirect reference to the `/Type /DPart` dictionary whose
    /// range of pages includes the page, or `None` when the entry is absent,
    /// is `null`, or the page is direct. A direct or non-reference value, a
    /// reference that does not resolve to a dictionary, and a target whose
    /// `/Type` is missing or not the name `/DPart` are refused.
    pub fn page_dpart(&self, index: usize) -> Result<Option<ObjectId>> {
        let page = self.page(index)?;
        let Some(id) = page.id else {
            return Ok(None);
        };
        let value = self.with_object(id, |object| {
            Ok(object
                .as_dict()
                .and_then(|dict| dict.get(b"DPart").cloned()))
        })?;
        let Some(value) = value else {
            return Ok(None);
        };
        match value {
            Object::Reference(part_id) => {
                validate_page_dpart_target(self, part_id)?;
                Ok(Some(part_id))
            }
            Object::Null => Ok(None),
            _ => Err(Error::malformed(
                "page /DPart must be an indirect reference to a /DPart dictionary",
            )),
        }
    }
}

/// Require `id` to reference a dictionary carrying `/Type /DPart`
/// (§14.12.4.2 Table 409), resolving `/Type` one level through `source`.
///
/// An unresolved reference, a non-dictionary target, a missing `/Type`, and a
/// `/Type` that is not the name `/DPart` are refused with
/// [`Error::Malformed`]. A target dictionary with more than 4096 entries is
/// refused with [`Error::TooMany`].
pub(crate) fn validate_page_dpart_target<S>(source: &S, id: ObjectId) -> Result<()>
where
    S: ObjectSource + ?Sized,
{
    let Object::Dictionary(dict) = source.get_object(id)? else {
        return Err(Error::malformed(
            "a page /DPart must reference a /DPart dictionary",
        ));
    };
    if dict.entries().len() > MAX_PAGE_DPART_ENTRIES {
        return Err(Error::TooMany {
            what: "a page /DPart dictionary",
            limit: MAX_PAGE_DPART_ENTRIES,
        });
    }
    let Some(value) = dict.get(b"Type") else {
        return Err(Error::malformed("a page /DPart target needs /Type /DPart"));
    };
    match source.resolve_shallow(Some(value))? {
        Some(Object::Name(name)) if name == b"DPart" => Ok(()),
        Some(Object::Name(_)) => Err(Error::malformed(
            "a page /DPart target must have /Type /DPart",
        )),
        _ => Err(Error::malformed(
            "a page /DPart target's /Type must be a name",
        )),
    }
}

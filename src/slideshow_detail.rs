//! Slideshow dictionary details for named alternate presentations
//! (§7.7.4 Table 35, §13.5 Table 308).
//!
//! The named alternate presentation entry points to a slideshow dictionary
//! whose `/Type` is `/SlideShow`, whose `/Subtype` is `/Embedded`, whose
//! `/Resources` name tree lists the resource objects, and whose
//! `/StartResource` byte string names the starting resource. The parallel
//! [`SlideshowDetail`] model reads and authors those entries without changing
//! [`NamedAlternatePresentation`](crate::NamedAlternatePresentation).

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::named_alternate_presentations::{alternate_presentation_ref, read_slideshow};
use crate::object::{Object, ObjectId};

/// One resource in a slideshow dictionary's `/Resources` name tree
/// (§13.5 Table 308).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlideshowResource {
    /// The resource name (name tree key), decoded as text.
    pub name: String,
    /// The indirect object id of the resource object.
    pub resource_ref: ObjectId,
}

/// A slideshow dictionary's Table 308 entries for a named alternate
/// presentation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlideshowDetail {
    /// The `/Resources` name tree entries, sorted by name. Each value must be
    /// an indirect reference to a resource object.
    pub resources: Vec<SlideshowResource>,
    /// The `/StartResource` byte string decoded as text. It names one of the
    /// entries in [`Self::resources`].
    pub start_resource: String,
}

impl Document {
    /// The slideshow dictionary detail of the named alternate presentation
    /// `name` (§7.7.4 Table 35, §13.5 Table 308).
    ///
    /// Returns `None` when no named alternate presentation has this exact
    /// name. The name tree and slideshow dictionary are validated with the
    /// same bounded traversal and malformed-node rules as
    /// [`Document::named_alternate_presentations`]; a resource value that is
    /// not an indirect reference is refused as malformed.
    pub fn slideshow_detail(&self, name: &str) -> Result<Option<SlideshowDetail>> {
        let Some(raw_id) = alternate_presentation_ref(self, name)? else {
            return Ok(None);
        };
        let snapshot = read_slideshow(self, raw_id)?;
        let mut resources = Vec::with_capacity(snapshot.resources.len());
        for (name, value) in snapshot.resources {
            let Object::Reference(raw_ref) = value else {
                return Err(Error::malformed(
                    "a slideshow resource is not an indirect reference",
                ));
            };
            resources.push(SlideshowResource {
                name,
                resource_ref: self.canonical_id(raw_ref),
            });
        }
        resources.sort_by(|left, right| left.name.cmp(&right.name));
        Ok(Some(SlideshowDetail {
            resources,
            start_resource: snapshot.start_resource,
        }))
    }
}

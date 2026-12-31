//! Slideshow dictionary detail authoring for named alternate presentations
//! (§7.7.4 Table 35, §13.5 Table 308).
//!
//! [`set_slideshow_detail`](MutableDocument::set_slideshow_detail) writes the
//! `/Type /SlideShow`, `/Subtype /Embedded`, `/Resources` name tree and
//! `/StartResource` byte string of the slideshow dictionary belonging to a
//! named alternate presentation while preserving unrelated keys;
//! [`clear_slideshow_detail`](MutableDocument::clear_slideshow_detail) removes
//! those four entries and preserves unrelated keys.

use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::named_alternate_presentations::{
    MAX_RESOURCE_ENTRIES, MAX_TARGET_ENTRIES, alternate_presentation_ref,
};
use crate::named_destination_write::text_string;
use crate::object::{Dictionary, Object, ObjectId};
use crate::slideshow_detail::{SlideshowDetail, SlideshowResource};

fn text_capped(value: &str) -> Result<String> {
    caps::check_text(value)?;
    Ok(String::from(value))
}

fn validated_resources(detail: &SlideshowDetail) -> Result<Vec<&SlideshowResource>> {
    if detail.resources.len() > MAX_RESOURCE_ENTRIES {
        return Err(Error::TooMany {
            what: "resource entries",
            limit: MAX_RESOURCE_ENTRIES,
        });
    }
    if detail.resources.is_empty() {
        return Err(Error::malformed(
            "a slideshow /Resources name tree must not be empty",
        ));
    }
    if detail.start_resource.is_empty() {
        return Err(Error::malformed(
            "a slideshow /StartResource must not be empty",
        ));
    }
    text_capped(&detail.start_resource)?;
    let mut sorted: Vec<&SlideshowResource> = detail.resources.iter().collect();
    sorted.sort_by(|left, right| left.name.cmp(&right.name));
    let mut seen = BTreeSet::new();
    for resource in &sorted {
        if resource.name.is_empty() {
            return Err(Error::malformed(
                "a slideshow resource name must not be empty",
            ));
        }
        text_capped(&resource.name)?;
        if !seen.insert(resource.name.as_str()) {
            return Err(Error::malformed(
                "a slideshow /Resources name tree has duplicate names",
            ));
        }
    }
    if !seen.contains(detail.start_resource.as_str()) {
        return Err(Error::malformed(
            "an alternate presentation /StartResource is not in /Resources",
        ));
    }
    Ok(sorted)
}

fn resource_tree(resources: &[&SlideshowResource]) -> Result<Dictionary> {
    let mut pairs = Vec::with_capacity(resources.len() * 2);
    for resource in resources {
        pairs.push(text_string(&resource.name)?);
        pairs.push(Object::Reference(resource.resource_ref));
    }
    let mut tree = Dictionary::new();
    tree.insert("Names", Object::Array(pairs));
    if let (Some(first), Some(last)) = (resources.first(), resources.last()) {
        tree.insert(
            "Limits",
            Object::Array(alloc::vec![
                text_string(&first.name)?,
                text_string(&last.name)?,
            ]),
        );
    }
    Ok(tree)
}

impl MutableDocument {
    /// Set the slideshow dictionary detail of the named alternate
    /// presentation `name` (§7.7.4 Table 35, §13.5 Table 308).
    ///
    /// Writes `/Type /SlideShow`, `/Subtype /Embedded`, a sorted `/Resources`
    /// name tree and the `/StartResource` byte string into the existing
    /// slideshow dictionary, preserving unrelated keys, the presentation's
    /// name-tree entry and every other presentation. `/Resources` must hold
    /// at most 65 536 entries with non-empty distinct names, `/StartResource`
    /// must name one of them, and the slideshow dictionary may hold at most
    /// 4096 entries. Unknown presentation names and validation failures are
    /// refused before the document changes.
    pub fn set_slideshow_detail(&mut self, name: &str, detail: &SlideshowDetail) -> Result<()> {
        let resources = validated_resources(detail)?;
        let id = presentation_dictionary_id(self, name)?;
        let mut dict = slideshow_dictionary(self, id)?;
        dict.insert("Type", Object::name("SlideShow"));
        dict.insert("Subtype", Object::name("Embedded"));
        dict.insert("Resources", Object::Dictionary(resource_tree(&resources)?));
        dict.insert("StartResource", text_string(&detail.start_resource)?);
        if dict.len() > MAX_TARGET_ENTRIES {
            return Err(Error::TooMany {
                what: "an alternate presentation dictionary's entries",
                limit: MAX_TARGET_ENTRIES,
            });
        }
        self.set_object(id, Object::Dictionary(dict));
        Ok(())
    }

    /// Clear the slideshow detail entries of the named alternate presentation
    /// `name` (§7.7.4 Table 35, §13.5 Table 308).
    ///
    /// Removes `/Type`, `/Subtype`, `/Resources` and `/StartResource` from the
    /// presentation's slideshow dictionary while preserving unrelated keys,
    /// the name-tree entry and every other presentation. Refuses an unknown
    /// presentation name and a malformed name tree or target.
    pub fn clear_slideshow_detail(&mut self, name: &str) -> Result<()> {
        let id = presentation_dictionary_id(self, name)?;
        let mut dict = slideshow_dictionary(self, id)?;
        for key in [&b"Type"[..], b"Subtype", b"Resources", b"StartResource"] {
            dict.remove(key);
        }
        self.set_object(id, Object::Dictionary(dict));
        Ok(())
    }
}

fn presentation_dictionary_id(edit: &MutableDocument, name: &str) -> Result<ObjectId> {
    alternate_presentation_ref(edit, name)?
        .ok_or_else(|| Error::malformed("no named alternate presentation with that name"))
}

fn slideshow_dictionary(edit: &MutableDocument, id: ObjectId) -> Result<Dictionary> {
    match edit.get_object(id)? {
        Object::Dictionary(dict) => Ok(dict),
        _ => Err(Error::malformed(
            "an alternate presentation is not a dictionary",
        )),
    }
}

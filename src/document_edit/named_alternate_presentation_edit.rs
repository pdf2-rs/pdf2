//! Single-entry named alternate-presentation authoring (§7.7.4 Table 35,
//! §13.5).
//!
//! [`set_named_alternate_presentation`](MutableDocument::set_named_alternate_presentation)
//! adds or replaces one name in the catalog's `/Names`
//! `/AlternatePresentations` name tree while preserving every other entry and
//! `/Names` entry;
//! [`remove_named_alternate_presentation`](MutableDocument::remove_named_alternate_presentation)
//! and
//! [`clear_named_alternate_presentations`](MutableDocument::clear_named_alternate_presentations)
//! remove one or all.

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::named_alternate_presentations::{
    MAX_NAMED_ALTERNATE_PRESENTATIONS, NamedAlternatePresentationEntry,
    alternate_presentation_entries, validate_presentation,
};
use crate::named_destination_write::text_string;
use crate::object::{Dictionary, Object, ObjectId};

fn written_tree(entries: &[(String, ObjectId)]) -> Result<Dictionary> {
    let mut sorted = entries.to_vec();
    sorted.sort_by(|left, right| left.0.as_bytes().cmp(right.0.as_bytes()));
    let mut pairs = Vec::with_capacity(sorted.len() * 2);
    for (name, id) in &sorted {
        pairs.push(text_string(name)?);
        pairs.push(Object::Reference(*id));
    }
    let mut tree = Dictionary::new();
    tree.insert("Names", Object::Array(pairs));
    if let (Some(first), Some(last)) = (sorted.first(), sorted.last()) {
        tree.insert(
            "Limits",
            Object::Array(alloc::vec![text_string(&first.0)?, text_string(&last.0)?]),
        );
    }
    Ok(tree)
}

impl MutableDocument {
    /// Add or replace one named alternate presentation in the catalog's
    /// `/Names` `/AlternatePresentations` name tree (§7.7.4 Table 35,
    /// §13.5).
    ///
    /// The name must be non-empty and within the text cap. The presentation is
    /// an indirect object id of an existing slideshow dictionary
    /// (`/Type /SlideShow`, `/Subtype /Embedded`, `/Resources` name tree
    /// containing `/StartResource`); a missing, direct or invalid target is
    /// refused. Every other named alternate presentation and every other
    /// `/Names` entry is preserved; more than 4096 entries are refused before
    /// the catalog changes.
    pub fn set_named_alternate_presentation(
        &mut self,
        entry: &NamedAlternatePresentationEntry,
    ) -> Result<()> {
        if entry.name.is_empty() {
            return Err(Error::malformed(
                "a named alternate presentation must not be empty",
            ));
        }
        caps::check_text(&entry.name)?;
        let target = validate_presentation(self, entry.presentation)?;
        let (root_id, mut catalog, mut names) = super::attachment_edit::catalog_state(self)?;
        let mut entries = alternate_presentation_entries(self, &names)?;
        entries.retain(|(name, _)| name != &entry.name);
        if entries.len() >= MAX_NAMED_ALTERNATE_PRESENTATIONS {
            return Err(Error::TooMany {
                what: "named alternate presentations",
                limit: MAX_NAMED_ALTERNATE_PRESENTATIONS,
            });
        }
        entries.push((entry.name.clone(), target));
        let tree = written_tree(&entries)?;
        names.insert("AlternatePresentations", Object::Dictionary(tree));
        super::attachment_edit::write_names(self, root_id, &mut catalog, &names);
        Ok(())
    }

    /// Remove the named alternate presentation `name` from the catalog's
    /// `/Names` `/AlternatePresentations` name tree, preserving every other
    /// presentation and `/Names` entry (§13.5).
    ///
    /// An empty tree is pruned and an empty `/Names` dictionary is removed.
    /// Refuses an unknown or empty name and a malformed tree, leaving the
    /// catalog unchanged.
    pub fn remove_named_alternate_presentation(&mut self, name: &str) -> Result<()> {
        if name.is_empty() {
            return Err(Error::malformed(
                "a named alternate presentation must not be empty",
            ));
        }
        caps::check_text(name)?;
        let (root_id, mut catalog, mut names) = super::attachment_edit::catalog_state(self)?;
        if names.get(b"AlternatePresentations").is_none() {
            return Err(Error::malformed(
                "no named alternate presentation with that name",
            ));
        }
        let mut entries = alternate_presentation_entries(self, &names)?;
        let before = entries.len();
        entries.retain(|(key, _)| key != name);
        if entries.len() == before {
            return Err(Error::malformed(
                "no named alternate presentation with that name",
            ));
        }
        if entries.is_empty() {
            names.remove(b"AlternatePresentations");
        } else {
            let tree = written_tree(&entries)?;
            names.insert("AlternatePresentations", Object::Dictionary(tree));
        }
        super::attachment_edit::write_names(self, root_id, &mut catalog, &names);
        Ok(())
    }

    /// Remove every named alternate presentation from the catalog's `/Names`
    /// `/AlternatePresentations` entry, preserving other `/Names` entries.
    pub fn clear_named_alternate_presentations(&mut self) -> Result<()> {
        let (root_id, mut catalog, mut names) = super::attachment_edit::catalog_state(self)?;
        if names.remove(b"AlternatePresentations").is_some() {
            super::attachment_edit::write_names(self, root_id, &mut catalog, &names);
        }
        Ok(())
    }
}

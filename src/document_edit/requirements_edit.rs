//! Catalog `/Requirements` authoring (PDF 2.0 §12.11).

use alloc::vec::Vec;

use super::authoring_text::{name_object, text_object};
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::requirements::DocumentRequirement;

/// Ceiling on catalog `/Requirements` entries, matching the reader.
const MAX_REQUIREMENTS: usize = 4096;

fn catalog_state(edit: &MutableDocument) -> Result<(ObjectId, Dictionary)> {
    let root_id = match edit.base().trailer().get(b"Root") {
        Some(Object::Reference(id)) => *id,
        _ => return Err(Error::malformed("/Root must be an indirect object")),
    };
    let catalog = edit
        .get_object(root_id)?
        .as_dict()
        .cloned()
        .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))?;
    Ok((root_id, catalog))
}

fn requirement_object(requirement: &DocumentRequirement) -> Result<Object> {
    let mut dict = Dictionary::new();
    if let Some(kind) = &requirement.requirement_type {
        dict.insert(
            "Type",
            name_object(kind, "a requirement /Type must not be empty")?,
        );
    }
    dict.insert(
        "S",
        name_object(&requirement.subtype, "a /Requirements entry needs /S")?,
    );
    if let Some(version) = &requirement.version {
        dict.insert("V", text_object(version)?);
    }
    if let Some(info) = &requirement.info {
        dict.insert("Info", text_object(info)?);
    }
    Ok(Object::Dictionary(dict))
}

impl MutableDocument {
    /// Write or clear the catalog's `/Requirements` array (§12.11).
    ///
    /// A non-empty slice replaces the array with one requirement dictionary
    /// per item, in declaration order: `/Type` and `/S` are PDF names and
    /// `/V` and `/Info` are text strings. Subtypes and types must be non-empty
    /// names; every name and text value is capped at 4096 bytes, and more than
    /// 4096 entries are refused. An empty slice removes the entry (the same as
    /// [`clear_requirements`](Self::clear_requirements)). Every unrelated
    /// catalog entry is preserved, and all validation runs before the overlay
    /// is changed so a refused write leaves the edit untouched.
    pub fn set_requirements(&mut self, requirements: &[DocumentRequirement]) -> Result<()> {
        if requirements.len() > MAX_REQUIREMENTS {
            return Err(Error::TooMany {
                what: "/Requirements entries",
                limit: MAX_REQUIREMENTS,
            });
        }
        let mut items = Vec::with_capacity(requirements.len());
        for requirement in requirements {
            items.push(requirement_object(requirement)?);
        }
        if items.is_empty() {
            return self.clear_requirements();
        }
        let (root_id, mut catalog) = catalog_state(self)?;
        catalog.insert("Requirements", Object::Array(items));
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }

    /// Remove the catalog's `/Requirements` entry.
    pub fn clear_requirements(&mut self) -> Result<()> {
        let (root_id, mut catalog) = catalog_state(self)?;
        if catalog.remove(b"Requirements").is_some() {
            self.set_object(root_id, Object::Dictionary(catalog));
        }
        Ok(())
    }
}

//! Single-entry named rendition authoring (§7.7.4 Table 35, §13.7).
//!
//! [`set_named_rendition`](MutableDocument::set_named_rendition) adds or
//! replaces one entry in the catalog's `/Names /Renditions` name tree while
//! preserving `/Dests`, `/EmbeddedFiles` and every other `/Names` key;
//! [`clear_named_rendition`](MutableDocument::clear_named_rendition) removes
//! one name and prunes an empty `/Renditions` tree and `/Names` dictionary.

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::named_renditions::{
    MAX_NAMED_RENDITIONS, NamedRendition, collect_named_renditions_in, resolve_value,
    validate_rendition_object,
};
use crate::object::{Dictionary, Object, ObjectId, PdfString};

fn validate_name(name: &str) -> Result<()> {
    if name.is_empty() {
        return Err(Error::malformed("a named rendition name must not be empty"));
    }
    caps::check_text(name)
}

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

fn names_dictionary(edit: &MutableDocument, catalog: &Dictionary) -> Result<Dictionary> {
    match catalog.get(b"Names") {
        None | Some(Object::Null) => Ok(Dictionary::new()),
        Some(value) => match resolve_value(edit, value)?.1 {
            Object::Dictionary(dict) => Ok(dict),
            Object::Null => Ok(Dictionary::new()),
            _ => Err(Error::malformed("the catalog /Names is not a dictionary")),
        },
    }
}

fn text_string(text: &str) -> Result<Object> {
    caps::check_text(text)?;
    let mut string = PdfString::literal(Vec::new());
    string.set_text_value(text);
    Ok(Object::String(string))
}

fn written_tree(entries: &[NamedRendition]) -> Result<Dictionary> {
    let mut sorted: Vec<&NamedRendition> = entries.iter().collect();
    sorted.sort_by(|left, right| left.name.as_bytes().cmp(right.name.as_bytes()));
    let mut pairs = Vec::with_capacity(sorted.len() * 2);
    for entry in sorted {
        pairs.push(text_string(&entry.name)?);
        pairs.push(Object::Reference(entry.id));
    }
    let mut tree = Dictionary::new();
    tree.insert("Names", Object::Array(pairs));
    Ok(tree)
}

impl MutableDocument {
    /// Add or replace one named rendition in the catalog's `/Names
    /// /Renditions` name tree (§7.7.4 Table 35, §13.7).
    ///
    /// `name` must be non-empty and within the text cap; `rendition` must name
    /// an existing rendition dictionary or stream whose `/S` is `/MR` or
    /// `/SR`. The tree is rewritten as one sorted `/Names` array while
    /// `/Dests`, `/EmbeddedFiles` and every other `/Names` entry are
    /// preserved. Refuses a malformed existing tree, more than 4096 entries,
    /// and any invalid name or rendition before the overlay changes.
    pub fn set_named_rendition(&mut self, name: &str, rendition: ObjectId) -> Result<()> {
        validate_name(name)?;
        validate_rendition_object(self, rendition)?;
        let (root_id, mut catalog) = catalog_state(self)?;
        let mut names = names_dictionary(self, &catalog)?;
        let mut entries = collect_named_renditions_in(self, &names)?;
        entries.retain(|entry| entry.name != name);
        if entries.len() >= MAX_NAMED_RENDITIONS {
            return Err(Error::TooMany {
                what: "named renditions",
                limit: MAX_NAMED_RENDITIONS,
            });
        }
        entries.push(NamedRendition {
            name: String::from(name),
            id: rendition,
        });
        let tree = written_tree(&entries)?;
        names.insert("Renditions", Object::Dictionary(tree));
        catalog.insert("Names", Object::Dictionary(names));
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }

    /// Clear one named rendition from the catalog's `/Names /Renditions` name
    /// tree (§7.7.4 Table 35, §13.7).
    ///
    /// The remaining entries are rewritten sorted, preserving `/Dests`,
    /// `/EmbeddedFiles` and every other `/Names` key. An empty `/Renditions`
    /// tree and an empty `/Names` dictionary are pruned. Clearing an absent
    /// name is a no-op; a malformed existing tree or invalid name is refused
    /// before the overlay changes.
    pub fn clear_named_rendition(&mut self, name: &str) -> Result<()> {
        validate_name(name)?;
        let (root_id, mut catalog) = catalog_state(self)?;
        let names = names_dictionary(self, &catalog)?;
        if names.get(b"Renditions").is_none() {
            return Ok(());
        }
        let mut entries = collect_named_renditions_in(self, &names)?;
        let before = entries.len();
        entries.retain(|entry| entry.name != name);
        if entries.len() == before {
            return Ok(());
        }
        let mut names = names;
        if entries.is_empty() {
            names.remove(b"Renditions");
            if names.entries().is_empty() {
                catalog.remove(b"Names");
            } else {
                catalog.insert("Names", Object::Dictionary(names));
            }
        } else {
            let tree = written_tree(&entries)?;
            names.insert("Renditions", Object::Dictionary(tree));
            catalog.insert("Names", Object::Dictionary(names));
        }
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }
}

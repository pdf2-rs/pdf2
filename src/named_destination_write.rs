//! Named-destination authoring and bounded name-tree building (§12.3.2) for
//! the incremental editor and the new-document writer.

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, PdfString};
use crate::outline_author::{OutlineDestination, destination_object, validate_view};

/// Most named destinations one call writes, matching the reader's `/Dests` cap.
pub(crate) const MAX_NAMED_DESTINATIONS: usize = 4096;

/// One named destination written by [`MutableDocument::set_named_destinations`]
/// and [`crate::DocumentBuilder::set_named_destinations`] (§12.3.2).
#[derive(Debug, Clone, PartialEq)]
pub struct NamedDestinationEntry {
    /// The destination's name; must be non-empty, unique in the call and
    /// within the text limit.
    pub name: String,
    /// The page and destination view the name resolves to.
    pub destination: OutlineDestination,
}

/// Encode `text` as a PDF text string, refusing values past the text cap.
pub(crate) fn text_string(text: &str) -> Result<Object> {
    caps::check_text(text)?;
    let mut string = PdfString::literal(Vec::new());
    string.set_text_value(text);
    Ok(Object::String(string))
}

/// Validate `entries` against `page_ids` and build the `/Names /Dests` name
/// tree with its flat, sorted `/Names` array and `/Limits`.
///
/// `page_ids` gives each page's object id in document order (`None` for a
/// direct page, which a named destination cannot reference). Empty names,
/// duplicate names, out-of-range pages, direct pages, non-finite view values
/// and more than [`MAX_NAMED_DESTINATIONS`] entries are refused.
pub(crate) fn named_destinations_tree(
    entries: &[NamedDestinationEntry],
    page_ids: &[Option<ObjectId>],
) -> Result<Dictionary> {
    if entries.len() > MAX_NAMED_DESTINATIONS {
        return Err(Error::TooMany {
            what: "named destinations",
            limit: MAX_NAMED_DESTINATIONS,
        });
    }
    let mut names: Vec<&str> = Vec::with_capacity(entries.len());
    for entry in entries {
        if entry.name.is_empty() {
            return Err(Error::malformed("a named destination must not be empty"));
        }
        caps::check_text(&entry.name)?;
        if names.contains(&entry.name.as_str()) {
            return Err(Error::malformed("named destinations need unique names"));
        }
        names.push(&entry.name);
        let page_id = page_ids
            .get(entry.destination.page)
            .ok_or_else(|| Error::malformed("a named destination is past the last page"))?;
        if page_id.is_none() {
            return Err(Error::malformed("a direct page has no object to reference"));
        }
        validate_view(&entry.destination.view)?;
    }
    let mut sorted: Vec<&NamedDestinationEntry> = entries.iter().collect();
    sorted.sort_by(|left, right| left.name.as_bytes().cmp(right.name.as_bytes()));
    let mut pairs = Vec::with_capacity(sorted.len() * 2);
    for entry in &sorted {
        let page_id = page_ids[entry.destination.page]
            .ok_or_else(|| Error::malformed("a direct page has no object to reference"))?;
        pairs.push(text_string(&entry.name)?);
        pairs.push(destination_object(page_id, &entry.destination.view)?);
    }
    let mut tree = Dictionary::new();
    tree.insert("Names", Object::Array(pairs));
    if let (Some(first), Some(last)) = (sorted.first(), sorted.last()) {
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

/// Whether the overlay's named destinations (or the untouched base document)
/// define `name`. Used by open-action authoring so a destination written or
/// cleared earlier in the same overlay is authoritative before the save.
pub(crate) fn overlay_has_named_destination(edit: &MutableDocument, name: &str) -> Result<bool> {
    caps::check_text(name)?;
    let root_id = match edit.base().trailer().get(b"Root") {
        Some(Object::Reference(id)) => *id,
        _ => return Err(Error::malformed("/Root must be an indirect object")),
    };
    if !edit.changes().contains_key(&root_id) {
        return edit.base().has_named_destination(name);
    }
    let catalog = edit.get_object(root_id)?;
    let Some(catalog) = catalog.as_dict() else {
        return Ok(false);
    };
    if let Some(dests) = catalog.get(b"Dests") {
        let resolved = match dests {
            Object::Reference(id) => edit.get_object(*id)?,
            other => other.clone(),
        };
        if let Object::Dictionary(dict) = resolved
            && dict
                .entries()
                .iter()
                .any(|(key, _)| key.as_slice() == name.as_bytes())
        {
            return Ok(true);
        }
    }
    let Some(names) = catalog.get(b"Names") else {
        return Ok(false);
    };
    let resolved = match names {
        Object::Reference(id) => edit.get_object(*id)?,
        other => other.clone(),
    };
    let Object::Dictionary(names) = resolved else {
        return Ok(false);
    };
    let Some(dests) = names.get(b"Dests") else {
        return Ok(false);
    };
    let resolved = match dests {
        Object::Reference(id) => edit.get_object(*id)?,
        other => other.clone(),
    };
    let Object::Dictionary(tree) = resolved else {
        return Ok(false);
    };
    let Some(Object::Array(items)) = tree.get(b"Names") else {
        return edit.base().has_named_destination(name);
    };
    let key = text_string(name)?;
    let Object::String(key) = key else {
        return Ok(false);
    };
    Ok(items.chunks(2).any(|pair| {
        matches!(pair.first(), Some(Object::String(candidate)) if candidate.as_bytes() == key.as_bytes())
    }))
}

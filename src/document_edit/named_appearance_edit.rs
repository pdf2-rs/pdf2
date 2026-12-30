//! Single-entry named appearance stream authoring (§7.7.4 Table 32, §12.5.5).
//!
//! [`set_named_appearance_stream`](MutableDocument::set_named_appearance_stream)
//! adds or replaces one entry in the catalog's `/Names /AP` name tree while
//! preserving `/Dests`, `/EmbeddedFiles` and every other `/Names` key;
//! [`clear_named_appearance_stream`](MutableDocument::clear_named_appearance_stream)
//! removes one name and prunes an empty `/AP` tree and `/Names` dictionary.

use alloc::string::String;
use alloc::vec::Vec;

use crate::caps;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::named_appearance_streams::{
    MAX_NAMED_APPEARANCE_STREAMS, NamedAppearanceStream, collect_named_appearance_streams_in,
    resolve_value,
};
use crate::object::{Dictionary, Object, ObjectId, PdfString};

fn validate_name(name: &str) -> Result<()> {
    if name.is_empty() {
        return Err(Error::malformed(
            "a named appearance stream name must not be empty",
        ));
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

fn written_tree(entries: &[NamedAppearanceStream]) -> Result<Dictionary> {
    let mut sorted: Vec<&NamedAppearanceStream> = entries.iter().collect();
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
    /// Add or replace one named appearance stream in the catalog's
    /// `/Names /AP` name tree (§7.7.4 Table 32, §12.5.5).
    ///
    /// `name` must be non-empty and within the text cap; `stream` must be an
    /// existing stream object in the document (typically a form XObject). The
    /// tree is rewritten as one sorted `/Names` array while `/Dests`,
    /// `/EmbeddedFiles` and every other `/Names` entry are preserved. Refuses
    /// a malformed existing tree, more than 4096 entries, and any invalid
    /// name or stream before the overlay changes.
    pub fn set_named_appearance_stream(&mut self, name: &str, stream: ObjectId) -> Result<()> {
        validate_name(name)?;
        let Object::Stream(_) = self.get_object(stream)? else {
            return Err(Error::malformed(
                "a named appearance stream must reference a stream object",
            ));
        };
        let (root_id, mut catalog) = catalog_state(self)?;
        let mut names = names_dictionary(self, &catalog)?;
        let mut entries = collect_named_appearance_streams_in(self, &names)?;
        entries.retain(|entry| entry.name != name);
        if entries.len() >= MAX_NAMED_APPEARANCE_STREAMS {
            return Err(Error::TooMany {
                what: "named appearance streams",
                limit: MAX_NAMED_APPEARANCE_STREAMS,
            });
        }
        entries.push(NamedAppearanceStream {
            name: String::from(name),
            id: stream,
        });
        let tree = written_tree(&entries)?;
        names.insert("AP", Object::Dictionary(tree));
        catalog.insert("Names", Object::Dictionary(names));
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }

    /// Clear one named appearance stream from the catalog's `/Names /AP` name
    /// tree (§7.7.4 Table 32, §12.5.5).
    ///
    /// The remaining entries are rewritten sorted, preserving `/Dests`,
    /// `/EmbeddedFiles` and every other `/Names` key. An empty `/AP` tree and
    /// an empty `/Names` dictionary are pruned. Clearing an absent name is a
    /// no-op; a malformed existing tree or invalid name is refused before the
    /// overlay changes.
    pub fn clear_named_appearance_stream(&mut self, name: &str) -> Result<()> {
        validate_name(name)?;
        let (root_id, mut catalog) = catalog_state(self)?;
        let names = names_dictionary(self, &catalog)?;
        if names.get(b"AP").is_none() {
            return Ok(());
        }
        let mut entries = collect_named_appearance_streams_in(self, &names)?;
        let before = entries.len();
        entries.retain(|entry| entry.name != name);
        if entries.len() == before {
            return Ok(());
        }
        let mut names = names;
        if entries.is_empty() {
            names.remove(b"AP");
            if names.entries().is_empty() {
                catalog.remove(b"Names");
            } else {
                catalog.insert("Names", Object::Dictionary(names));
            }
        } else {
            let tree = written_tree(&entries)?;
            names.insert("AP", Object::Dictionary(tree));
            catalog.insert("Names", Object::Dictionary(names));
        }
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }
}

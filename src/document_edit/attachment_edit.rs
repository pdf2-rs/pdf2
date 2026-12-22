//! Embedded-file and associated-file authoring helpers (§7.11, §14.13).

use crate::caps;
use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, PdfString, Stream};
use alloc::string::String;
use alloc::vec::Vec;

pub(super) const MAX_ATTACHMENTS: usize = 4096;
const MAX_NAME_TREE_DEPTH: usize = 64;
const MAX_NAME_TREE_NODES: usize = 65_536;

pub(super) fn validate_name(name: &str) -> Result<()> {
    caps::check_text(name)?;
    if name.is_empty() {
        return Err(Error::malformed("an attachment name must not be empty"));
    }
    if name == "." || name == ".." || name.contains(['/', '\\', '\0']) {
        return Err(Error::malformed(
            "an attachment name must not be a directory or contain a path separator",
        ));
    }
    Ok(())
}

pub(super) fn validate_relationship(relationship: Option<&str>) -> Result<()> {
    if let Some(name) = relationship {
        if name.is_empty() {
            return Err(Error::malformed(
                "an /AFRelationship name must not be empty",
            ));
        }
        caps::check_text(name)?;
    }
    Ok(())
}

pub(super) fn validate_description(description: Option<&str>) -> Result<()> {
    if let Some(text) = description {
        caps::check_text(text)?;
    }
    Ok(())
}

fn pdf_text(text: &str) -> Object {
    let mut string = PdfString::literal(Vec::new());
    string.set_text_value(text);
    Object::String(string)
}

pub(super) fn set_text_entry(dict: &mut Dictionary, key: &[u8], value: Option<&str>) {
    match value {
        Some(text) => {
            dict.insert(key.to_vec(), pdf_text(text));
        }
        None => {
            dict.remove(key);
        }
    }
}

pub(super) fn catalog_state(edit: &MutableDocument) -> Result<(ObjectId, Dictionary, Dictionary)> {
    let root_id = match edit.base().trailer().get(b"Root") {
        Some(Object::Reference(id)) => *id,
        _ => return Err(Error::malformed("/Root must be an indirect object")),
    };
    let catalog = edit
        .get_object(root_id)?
        .as_dict()
        .cloned()
        .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))?;
    let names = match catalog.get(b"Names") {
        None | Some(Object::Null) => Dictionary::new(),
        Some(value) => match edit.resolve(Some(value))? {
            Some(Object::Dictionary(dict)) => dict,
            Some(Object::Null) | None => Dictionary::new(),
            _ => return Err(Error::malformed("the catalog /Names is not a dictionary")),
        },
    };
    Ok((root_id, catalog, names))
}

pub(super) fn write_names(
    edit: &mut MutableDocument,
    root_id: ObjectId,
    catalog: &mut Dictionary,
    names: &Dictionary,
) {
    if names.entries().is_empty() {
        catalog.remove(b"Names");
    } else {
        catalog.insert("Names", Object::Dictionary(names.clone()));
    }
    edit.set_object(root_id, Object::Dictionary(catalog.clone()));
}

pub(super) fn written_tree(entries: &[(String, ObjectId)]) -> Object {
    let mut sorted = entries.to_vec();
    sorted.sort_by(|left, right| left.0.as_bytes().cmp(right.0.as_bytes()));
    let mut pairs = Vec::with_capacity(sorted.len() * 2);
    for (key, id) in sorted {
        pairs.push(pdf_text(&key));
        pairs.push(Object::Reference(id));
    }
    let mut tree = Dictionary::new();
    tree.insert("Names", Object::Array(pairs));
    Object::Dictionary(tree)
}

pub(super) fn embedded_entries(
    edit: &MutableDocument,
    names: &Dictionary,
) -> Result<Vec<(String, ObjectId)>> {
    let mut entries = Vec::new();
    if let Some(tree) = names.get(b"EmbeddedFiles") {
        let mut nodes = 0;
        collect_embedded(edit, tree, &mut entries, 0, &mut nodes)?;
    }
    Ok(entries)
}

fn collect_embedded(
    edit: &MutableDocument,
    value: &Object,
    entries: &mut Vec<(String, ObjectId)>,
    depth: usize,
    nodes: &mut usize,
) -> Result<()> {
    if depth > MAX_NAME_TREE_DEPTH {
        return Err(Error::malformed("an /EmbeddedFiles name tree is too deep"));
    }
    *nodes += 1;
    if *nodes > MAX_NAME_TREE_NODES {
        return Err(Error::TooMany {
            what: "an /EmbeddedFiles name tree's nodes",
            limit: MAX_NAME_TREE_NODES,
        });
    }
    let node = match value {
        Object::Reference(id) => edit.get_object(*id)?,
        other => other.clone(),
    };
    let node = match node {
        Object::Dictionary(dict) => dict,
        Object::Null => return Ok(()),
        _ => {
            return Err(Error::malformed(
                "an /EmbeddedFiles name tree node is not a dictionary",
            ));
        }
    };
    if let Some(names) = node.get(b"Names") {
        let items = match names {
            Object::Array(_) | Object::Reference(_) => match resolve_top(edit, names)? {
                Object::Array(items) => items,
                Object::Null => Vec::new(),
                _ => return Err(Error::malformed("/Names must be an array")),
            },
            Object::Null => Vec::new(),
            _ => return Err(Error::malformed("/Names must be an array")),
        };
        if items.len() > MAX_ATTACHMENTS * 2 {
            return Err(Error::TooMany {
                what: "an /EmbeddedFiles name tree's entries",
                limit: MAX_ATTACHMENTS,
            });
        }
        if items.len() % 2 != 0 {
            return Err(Error::malformed(
                "an /EmbeddedFiles /Names array has an unmatched key",
            ));
        }
        for pair in items.chunks(2) {
            let [key, value] = pair else { continue };
            let Object::String(key) = key else {
                return Err(Error::malformed(
                    "an /EmbeddedFiles name-tree key is not a string",
                ));
            };
            let Some(id) = value.as_reference() else {
                return Err(Error::malformed(
                    "an /EmbeddedFiles name-tree entry is not an indirect reference",
                ));
            };
            if entries.len() >= MAX_ATTACHMENTS {
                return Err(Error::TooMany {
                    what: "an /EmbeddedFiles name tree's entries",
                    limit: MAX_ATTACHMENTS,
                });
            }
            entries.push((caps::text(key)?, id));
        }
    }
    if let Some(kids) = node.get(b"Kids") {
        let kids = match kids {
            Object::Array(items) => items.clone(),
            Object::Reference(id) => match edit.get_object(*id)? {
                Object::Array(items) => items,
                Object::Null => Vec::new(),
                _ => return Err(Error::malformed("/Kids must be an array")),
            },
            Object::Null => Vec::new(),
            _ => return Err(Error::malformed("/Kids must be an array")),
        };
        if kids.len() > MAX_ATTACHMENTS {
            return Err(Error::TooMany {
                what: "an /EmbeddedFiles name tree's children",
                limit: MAX_ATTACHMENTS,
            });
        }
        for kid in kids {
            collect_embedded(edit, &kid, entries, depth + 1, nodes)?;
        }
    }
    Ok(())
}

pub(super) fn new_stream(edit: &mut MutableDocument, data: &[u8]) -> Result<ObjectId> {
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("EmbeddedFile"));
    edit.try_add_object(Object::Stream(Stream::new(dict, data.to_vec())))
}

pub(super) fn write_filespec(
    name: &str,
    stream_id: ObjectId,
    description: Option<&str>,
    relationship: Option<&str>,
) -> Object {
    let mut spec = Dictionary::new();
    spec.insert("Type", Object::name("Filespec"));
    spec.insert("F", pdf_text(name));
    spec.insert("UF", pdf_text(name));
    if let Some(text) = description {
        spec.insert("Desc", pdf_text(text));
    }
    if let Some(relationship) = relationship {
        spec.insert("AFRelationship", Object::name(relationship));
    }
    let mut ef = Dictionary::new();
    ef.insert("F", Object::Reference(stream_id));
    spec.insert("EF", Object::Dictionary(ef));
    Object::Dictionary(spec)
}

pub(super) fn resolve_top(edit: &MutableDocument, value: &Object) -> Result<Object> {
    match value {
        Object::Reference(id) => edit.get_object(*id),
        other => Ok(other.clone()),
    }
}

pub(super) fn af_array(edit: &MutableDocument, dict: &Dictionary) -> Result<Vec<Object>> {
    let items = match dict.get(b"AF") {
        None | Some(Object::Null) => Vec::new(),
        Some(value) => match resolve_top(edit, value)? {
            Object::Array(items) => items,
            Object::Null => Vec::new(),
            _ => return Err(Error::malformed("/AF must be an array")),
        },
    };
    if items.len() > MAX_ATTACHMENTS {
        return Err(Error::TooMany {
            what: "/AF entries",
            limit: MAX_ATTACHMENTS,
        });
    }
    Ok(items)
}

fn filespec_text(edit: &MutableDocument, dict: &Dictionary, key: &[u8]) -> Result<Option<String>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    Ok(match resolve_top(edit, value)? {
        Object::String(string) => Some(caps::text(&string)?),
        Object::Name(name) => Some(caps::bytes(&name)?),
        _ => None,
    })
}

pub(super) fn af_entry_name(edit: &MutableDocument, item: &Object) -> Result<Option<String>> {
    let spec = match resolve_top(edit, item)? {
        Object::Dictionary(spec) => spec,
        Object::Null => return Ok(None),
        _ => {
            return Err(Error::malformed(
                "an /AF entry must be a file specification dictionary",
            ));
        }
    };
    Ok(match filespec_text(edit, &spec, b"UF")? {
        Some(name) => Some(name),
        None => filespec_text(edit, &spec, b"F")?,
    })
}

pub(super) fn write_af(
    edit: &mut MutableDocument,
    id: ObjectId,
    mut dict: Dictionary,
    items: Vec<Object>,
) {
    if items.is_empty() {
        dict.remove(b"AF");
    } else {
        dict.insert("AF", Object::Array(items));
    }
    edit.set_object(id, Object::Dictionary(dict));
}

pub(super) fn remove_page_af(
    edit: &mut MutableDocument,
    page_id: ObjectId,
    name: &str,
    removed_ids: &[ObjectId],
) -> Result<bool> {
    let dict = edit
        .get_object(page_id)?
        .as_dict()
        .cloned()
        .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
    if dict.get(b"AF").is_none() {
        return Ok(false);
    }
    let items = af_array(edit, &dict)?;
    let before = items.len();
    let mut kept = Vec::with_capacity(items.len());
    for item in items {
        let linked = item.as_reference().is_some_and(|id| {
            removed_ids
                .iter()
                .any(|removed| removed.number == id.number)
        });
        if linked || af_entry_name(edit, &item)?.as_deref() == Some(name) {
            continue;
        }
        kept.push(item);
    }
    if kept.len() == before {
        return Ok(false);
    }
    write_af(edit, page_id, dict, kept);
    Ok(true)
}

pub(super) fn attach_entry(
    edit: &mut MutableDocument,
    name: &str,
    data: &[u8],
    description: Option<&str>,
    relationship: Option<&str>,
) -> Result<ObjectId> {
    validate_name(name)?;
    validate_description(description)?;
    validate_relationship(relationship)?;
    let (root_id, mut catalog, mut names) = catalog_state(edit)?;
    let mut entries = embedded_entries(edit, &names)?;
    if entries.len() >= MAX_ATTACHMENTS {
        return Err(Error::TooMany {
            what: "an /EmbeddedFiles name tree's entries",
            limit: MAX_ATTACHMENTS,
        });
    }
    if entries.iter().any(|(existing, _)| existing == name) {
        return Err(Error::malformed(
            "an attachment with that name already exists",
        ));
    }
    let stream_id = new_stream(edit, data)?;
    let spec = write_filespec(name, stream_id, description, relationship);
    let spec_id = edit.try_add_object(spec)?;
    entries.push((String::from(name), spec_id));
    names.insert("EmbeddedFiles", written_tree(&entries));
    write_names(edit, root_id, &mut catalog, &names);
    Ok(spec_id)
}

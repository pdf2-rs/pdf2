//! Count page leaves without materializing the page models.

use alloc::collections::BTreeSet;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};

const MAX_PAGE_TREE_DEPTH: usize = 64;

pub(crate) fn page_count(document: &Document) -> Result<usize> {
    let catalog = document.catalog_dict()?;
    let root = catalog.get(b"Pages").ok_or(Error::Malformed {
        what: "catalog without /Pages",
        offset: None,
    })?;
    let mut visited = BTreeSet::new();
    let mut count = 0_usize;
    walk(document, root, false, 0, &mut visited, &mut count)?;
    Ok(count)
}

fn walk(
    document: &Document,
    node: &Object,
    inherited_media: bool,
    depth: usize,
    visited: &mut BTreeSet<ObjectId>,
    count: &mut usize,
) -> Result<()> {
    if depth > MAX_PAGE_TREE_DEPTH {
        return Err(Error::malformed("page tree is nested too deeply"));
    }
    if *count >= document.page_limit() {
        return Err(Error::TooMany {
            what: "the page tree",
            limit: document.page_limit(),
        });
    }
    let dict = match node {
        Object::Reference(id) => {
            let id = document.canonical_id(*id);
            if !visited.insert(id) {
                return Ok(());
            }
            match document.get_object(id)? {
                Object::Dictionary(dict) => dict,
                _ => return Err(Error::malformed("page tree node is not a dictionary")),
            }
        }
        Object::Dictionary(dict) => dict.clone(),
        _ => {
            return Err(Error::malformed(
                "page tree node is not a dictionary or reference",
            ));
        }
    };
    if let Some(resources) = dict.get(b"Resources") {
        let entries = match resources {
            Object::Dictionary(dict) => Some(dict.entries().len()),
            Object::Reference(id) => match document.get_object(*id)? {
                Object::Dictionary(dict) => Some(dict.entries().len()),
                _ => None,
            },
            _ => None,
        };
        if entries.is_some_and(|len| len > 4096) {
            return Err(Error::TooMany {
                what: "/Resources entries",
                limit: 4096,
            });
        }
    }
    let has_media = inherited_media || dict.contains_key(b"MediaBox");
    if let Some(kids) = dict.get(b"Kids") {
        let owned;
        let items: &[Object] = match kids {
            Object::Array(items) => items.as_slice(),
            Object::Reference(id) => match document.get_object(*id)? {
                Object::Array(items) => {
                    owned = items;
                    owned.as_slice()
                }
                _ => return Err(Error::malformed("/Kids must be an array")),
            },
            _ => return Err(Error::malformed("/Kids must be an array")),
        };
        if items.len() > document.page_limit() {
            return Err(Error::TooMany {
                what: "/Kids entries",
                limit: document.page_limit(),
            });
        }
        for kid in items {
            walk(document, kid, has_media, depth + 1, visited, count)?;
        }
        return Ok(());
    }
    let type_value = match dict.get(b"Type") {
        Some(value) => document.resolve_shallow(Some(value))?,
        None => None,
    };
    let is_page = matches!(
        type_value.as_ref().and_then(Object::as_name),
        Some(name) if name == b"Page"
    ) || dict.contains_key(b"MediaBox")
        || inherited_media;
    if !is_page {
        return Err(Error::malformed(
            "page tree node has neither /Kids nor /Type /Page",
        ));
    }
    *count += 1;
    Ok(())
}

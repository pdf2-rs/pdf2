//! Resolve the first page without materializing the whole page tree.

use alloc::collections::BTreeSet;

use super::{
    MAX_PAGE_TREE_DEPTH, Page, Rect, box_of, clipped_crop_box, normalise_rotate_value,
    page_contents_of, resources_of,
};
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

struct Inherited {
    media_box: Option<Rect>,
    crop_box: Option<Rect>,
    rotate: i64,
    resources: Option<Dictionary>,
}

pub(crate) fn first_page(document: &Document) -> Result<Page> {
    let catalog = document.catalog_dict()?;
    let root = catalog.get(b"Pages").ok_or(Error::Malformed {
        what: "catalog without /Pages",
        offset: None,
    })?;
    let mut visited = BTreeSet::new();
    find(
        document,
        root,
        &Inherited {
            media_box: None,
            crop_box: None,
            rotate: 0,
            resources: None,
        },
        0,
        &mut visited,
    )?
    .ok_or(Error::malformed("page tree has no pages"))
}

fn find(
    document: &Document,
    node: &Object,
    inherited: &Inherited,
    depth: usize,
    visited: &mut BTreeSet<ObjectId>,
) -> Result<Option<Page>> {
    if depth > MAX_PAGE_TREE_DEPTH {
        return Err(Error::malformed("page tree is nested too deeply"));
    }
    let (mut dict, id) = match node {
        Object::Reference(id) => {
            let id = document.canonical_id(*id);
            if !visited.insert(id) {
                return Ok(None);
            }
            match document.get_object(id)? {
                Object::Dictionary(dict) => (dict, Some(id)),
                _ => return Err(Error::malformed("page tree node is not a dictionary")),
            }
        }
        Object::Dictionary(dict) => (dict.clone(), None),
        _ => {
            return Err(Error::malformed(
                "page tree node is not a dictionary or reference",
            ));
        }
    };
    let rotate = match dict.get(b"Rotate") {
        Some(rotate) => match document.resolve_shallow(Some(rotate))? {
            None | Some(Object::Null) => inherited.rotate,
            Some(rotate) => normalise_rotate_value(&rotate)?,
        },
        None => inherited.rotate,
    };
    let resources = match dict.remove(b"Resources") {
        Some(resources) => {
            resources_of(document, resources)?.or_else(|| inherited.resources.clone())
        }
        None => inherited.resources.clone(),
    };
    let inherited = Inherited {
        media_box: box_of(document, &dict, b"MediaBox")?.or(inherited.media_box),
        crop_box: box_of(document, &dict, b"CropBox")?.or(inherited.crop_box),
        rotate,
        resources,
    };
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
        for kid in items {
            if let Some(page) = find(document, kid, &inherited, depth + 1, visited)? {
                return Ok(Some(page));
            }
        }
        return Ok(None);
    }
    let type_value = match dict.get(b"Type") {
        Some(value) => document.resolve_shallow(Some(value))?,
        None => None,
    };
    let is_page = matches!(
        type_value.as_ref().and_then(Object::as_name),
        Some(name) if name == b"Page"
    ) || dict.contains_key(b"MediaBox")
        || inherited.media_box.is_some();
    if !is_page {
        return Err(Error::malformed(
            "page tree node has neither /Kids nor /Type /Page",
        ));
    }
    Ok(Some(Page {
        id,
        media_box: inherited.media_box,
        crop_box: clipped_crop_box(
            inherited.crop_box.or(inherited.media_box),
            inherited.media_box,
        ),
        rotate: inherited.rotate,
        resources: inherited.resources,
        contents: page_contents_of(document, &dict)?,
    }))
}

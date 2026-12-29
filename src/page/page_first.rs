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

/// The id of page 0, resolved with the same validation as [`first_page`] but
/// without cloning the page dictionary or its `/Resources`.
///
/// Returns `Ok(None)` when the first page is direct (it has no object id).
pub(crate) fn first_page_id(document: &Document) -> Result<Option<ObjectId>> {
    let catalog = document.catalog_dict()?;
    let root = catalog.get(b"Pages").ok_or(Error::Malformed {
        what: "catalog without /Pages",
        offset: None,
    })?;
    let mut visited = BTreeSet::new();
    match find_id(document, root, false, 0, &mut visited)? {
        Some(id) => Ok(id),
        None => Err(Error::malformed("page tree has no pages")),
    }
}

/// How a borrowed page-tree node's `/Resources` entry is handled.
enum ResourcesValue {
    /// Absent or explicit null: the inherited resources stay in force.
    Inherit,
    /// A direct dictionary with this many entries.
    Direct(usize),
    /// An indirect dictionary to inspect after the borrow ends.
    Reference(ObjectId),
    /// Any other value: `resources_of` refuses it.
    Other,
}

/// The fields of a page-tree node, copied while its dictionary is borrowed.
struct NodeFields {
    rotate: Option<Object>,
    resources: ResourcesValue,
    media_box: Option<Object>,
    crop_box: Option<Object>,
    contains_media_box: bool,
    kids: Option<Object>,
    type_value: Option<Object>,
    contents: Option<Object>,
}

fn fields_of(dict: &Dictionary) -> NodeFields {
    let resources = match dict.get(b"Resources") {
        None | Some(Object::Null) => ResourcesValue::Inherit,
        Some(Object::Dictionary(resources)) => ResourcesValue::Direct(resources.entries().len()),
        Some(Object::Reference(id)) => ResourcesValue::Reference(*id),
        Some(_) => ResourcesValue::Other,
    };
    NodeFields {
        rotate: dict.get(b"Rotate").cloned(),
        resources,
        media_box: dict.get(b"MediaBox").cloned(),
        crop_box: dict.get(b"CropBox").cloned(),
        contains_media_box: dict.contains_key(b"MediaBox"),
        kids: dict.get(b"Kids").cloned(),
        type_value: dict.get(b"Type").cloned(),
        contents: dict.get(b"Contents").cloned(),
    }
}

fn check_resources(document: &Document, resources: ResourcesValue) -> Result<()> {
    let too_many = || Error::TooMany {
        what: "/Resources entries",
        limit: 4096,
    };
    match resources {
        ResourcesValue::Inherit => Ok(()),
        ResourcesValue::Direct(entries) => {
            if entries > 4096 {
                Err(too_many())
            } else {
                Ok(())
            }
        }
        ResourcesValue::Reference(id) => document.with_object(id, |object| match object {
            Object::Null => Ok(()),
            Object::Dictionary(dict) => {
                if dict.entries().len() > 4096 {
                    Err(too_many())
                } else {
                    Ok(())
                }
            }
            _ => Err(Error::malformed("/Resources must be a dictionary")),
        }),
        ResourcesValue::Other => Err(Error::malformed("/Resources must be a dictionary")),
    }
}

fn check_box(document: &Document, key: &[u8], value: Option<Object>) -> Result<Option<Rect>> {
    let Some(value) = value else {
        return Ok(None);
    };
    let mut wrapper = Dictionary::new();
    wrapper.insert(key.to_vec(), value);
    box_of(document, &wrapper, key)
}

fn find_id(
    document: &Document,
    node: &Object,
    inherited_media_box: bool,
    depth: usize,
    visited: &mut BTreeSet<ObjectId>,
) -> Result<Option<Option<ObjectId>>> {
    if depth > MAX_PAGE_TREE_DEPTH {
        return Err(Error::malformed("page tree is nested too deeply"));
    }
    let (id, fields) = match node {
        Object::Reference(raw_id) => {
            let id = document.canonical_id(*raw_id);
            if !visited.insert(id) {
                return Ok(None);
            }
            let fields = document.with_object(id, |object| match object {
                Object::Dictionary(dict) => Ok(fields_of(dict)),
                _ => Err(Error::malformed("page tree node is not a dictionary")),
            })?;
            (Some(id), fields)
        }
        Object::Dictionary(dict) => (None, fields_of(dict)),
        _ => {
            return Err(Error::malformed(
                "page tree node is not a dictionary or reference",
            ));
        }
    };
    if let Some(rotate) = fields.rotate {
        match document.resolve_shallow(Some(&rotate))? {
            None | Some(Object::Null) => {}
            Some(rotate) => {
                normalise_rotate_value(&rotate)?;
            }
        }
    }
    check_resources(document, fields.resources)?;
    let media_box = check_box(document, b"MediaBox", fields.media_box)?;
    check_box(document, b"CropBox", fields.crop_box)?;
    let inherited_media_box = media_box.is_some() || inherited_media_box;
    if let Some(kids) = fields.kids {
        let owned;
        let items: &[Object] = match &kids {
            Object::Array(items) => items.as_slice(),
            Object::Reference(id) => {
                owned = document.with_object(*id, |object| match object {
                    Object::Array(items) => Ok(items.clone()),
                    _ => Err(Error::malformed("/Kids must be an array")),
                })?;
                owned.as_slice()
            }
            _ => return Err(Error::malformed("/Kids must be an array")),
        };
        for kid in items {
            if let Some(page) = find_id(document, kid, inherited_media_box, depth + 1, visited)? {
                return Ok(Some(page));
            }
        }
        return Ok(None);
    }
    let type_value = match fields.type_value {
        Some(value) => document.resolve_shallow(Some(&value))?,
        None => None,
    };
    let is_page = matches!(
        type_value.as_ref().and_then(Object::as_name),
        Some(name) if name == b"Page"
    ) || fields.contains_media_box
        || inherited_media_box;
    if !is_page {
        return Err(Error::malformed(
            "page tree node has neither /Kids nor /Type /Page",
        ));
    }
    if let Some(contents) = fields.contents {
        let mut wrapper = Dictionary::new();
        wrapper.insert("Contents", contents);
        page_contents_of(document, &wrapper)?;
    }
    Ok(Some(id))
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

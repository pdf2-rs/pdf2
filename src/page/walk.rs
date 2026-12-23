//! Walking the page tree through borrowed page dictionaries.
//!
//! A page-tree node is only read for six keys, but fetching it through
//! `get_object` clones the whole dictionary and every nested value it holds —
//! for a page, that includes the `/Resources` tree, once per page walked. The
//! walk borrows the cached object instead and copies only what the page model
//! keeps; the few fields that may hold indirect references are classified
//! without the object table and resolved once the borrow has ended, so a
//! resolution that parses a new object cannot re-enter the cache borrow.

use super::{
    Inherited, MAX_PAGE_TREE_DEPTH, Page, Rect, box_of, content_refs, normalise_rotate_value,
    resources_of,
};
use crate::document::ObjectSource;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use alloc::collections::BTreeSet;
use alloc::vec;
use alloc::vec::Vec;

/// How a node's `/Rotate` was classified while the dictionary was borrowed.
enum RotateField {
    /// Absent or explicit null: keep the inherited rotation.
    Inherit,
    /// A direct integer multiple of 90, already normalised to 0/90/180/270.
    Value(i64),
    /// An indirect value, resolved after the borrow ends.
    Deferred(Object),
    /// A direct value `normalise_rotate_value` rejects; carries its message.
    Malformed(&'static str),
}

/// How one page box was classified while the dictionary was borrowed.
enum BoxField {
    /// Absent or explicit null.
    Absent,
    /// Four direct numbers.
    Rect(Rect),
    /// An indirect array, or an array holding indirect entries.
    Deferred(Object),
    /// A value `box_of` rejects for its shape or element types.
    Malformed,
}

/// The fields of one page-tree node, read while its dictionary is borrowed.
pub(crate) struct NodeSummary {
    rotate: RotateField,
    resources: Option<Object>,
    media_box: BoxField,
    crop_box: BoxField,
    kids: Option<Object>,
    type_reference: Option<Object>,
    type_is_page: bool,
    has_media_box: bool,
    contents: Option<Object>,
}

/// Summarize a borrowed page-tree node, refusing a non-dictionary.
pub(crate) fn summarize_object(object: &Object) -> Result<NodeSummary> {
    match object {
        Object::Dictionary(dict) => Ok(summarize(dict)),
        _ => Err(Error::Malformed {
            what: "page tree node is not a dictionary",
            offset: None,
        }),
    }
}

/// Summarize an owned page-tree node, moving its fields out instead of
/// cloning them. Used when the object was just parsed and is not cached yet.
pub(crate) fn summarize_owned(mut dict: Dictionary) -> Result<NodeSummary> {
    let rotate_value = dict.remove(b"Rotate");
    let type_value = dict.remove(b"Type");
    let resources = dict.remove(b"Resources");
    let media_value = dict.remove(b"MediaBox");
    let has_media_box = media_value.is_some();
    let crop_value = dict.remove(b"CropBox");
    let kids = dict.remove(b"Kids");
    let contents = dict.remove(b"Contents");
    let rotate = classify_rotate(rotate_value.as_ref());
    let type_is_page = matches!(&type_value, Some(Object::Name(name)) if name == b"Page");
    let type_reference = match type_value {
        Some(value @ Object::Reference(_)) => Some(value),
        _ => None,
    };
    Ok(NodeSummary {
        rotate,
        resources,
        media_box: classify_box_value(media_value),
        crop_box: classify_box_value(crop_value),
        kids,
        type_reference,
        type_is_page,
        has_media_box,
        contents,
    })
}

fn classify_rotate(value: Option<&Object>) -> RotateField {
    match value {
        None | Some(Object::Null) => RotateField::Inherit,
        Some(value @ Object::Reference(_)) => RotateField::Deferred(value.clone()),
        Some(Object::Integer(value)) => {
            if value % 90 != 0 {
                RotateField::Malformed("/Rotate must be a multiple of 90")
            } else {
                RotateField::Value(((value % 360) + 360) % 360)
            }
        }
        Some(_) => RotateField::Malformed("/Rotate must be an integer"),
    }
}

/// Classify a page box without resolving indirect entries.
fn classify_box_value(value: Option<Object>) -> BoxField {
    match value {
        None | Some(Object::Null) => BoxField::Absent,
        Some(Object::Array(items)) => {
            if items.len() != 4 {
                return BoxField::Malformed;
            }
            let mut values = [0.0_f64; 4];
            for (slot, item) in values.iter_mut().zip(&items) {
                match item {
                    Object::Integer(value) => *slot = *value as f64,
                    Object::Real(value) => *slot = *value,
                    _ => {
                        if items
                            .iter()
                            .any(|item| matches!(item, Object::Reference(_)))
                        {
                            return BoxField::Deferred(Object::Array(items));
                        }
                        return BoxField::Malformed;
                    }
                }
            }
            BoxField::Rect(Rect::new(values[0], values[1], values[2], values[3]))
        }
        Some(value @ Object::Reference(_)) => BoxField::Deferred(value),
        Some(_) => BoxField::Malformed,
    }
}

fn summarize(dict: &Dictionary) -> NodeSummary {
    NodeSummary {
        rotate: classify_rotate(dict.get(b"Rotate")),
        resources: dict.get(b"Resources").cloned(),
        media_box: classify_box_value(dict.get(b"MediaBox").cloned()),
        crop_box: classify_box_value(dict.get(b"CropBox").cloned()),
        kids: dict.get(b"Kids").cloned(),
        type_reference: match dict.get(b"Type") {
            Some(value @ Object::Reference(_)) => Some(value.clone()),
            _ => None,
        },
        type_is_page: matches!(dict.get(b"Type"), Some(Object::Name(name)) if name == b"Page"),
        has_media_box: dict.contains_key(b"MediaBox"),
        contents: dict.get(b"Contents").cloned(),
    }
}

fn malformed_box() -> Error {
    Error::Malformed {
        what: "a page box must be an array of four numbers",
        offset: None,
    }
}

fn resolve_box<S: ObjectSource + ?Sized>(
    source: &S,
    key: &[u8],
    field: BoxField,
) -> Result<Option<Rect>> {
    match field {
        BoxField::Absent => Ok(None),
        BoxField::Rect(rect) => Ok(Some(rect)),
        BoxField::Malformed => Err(malformed_box()),
        BoxField::Deferred(value) => {
            // Rare path (an indirect box): reuse the general reader by handing
            // it a one-entry dictionary holding the raw value.
            let mut wrapper = Dictionary::new();
            wrapper.insert(key, value);
            box_of(source, &wrapper, key)
        }
    }
}

fn rotate_of<S: ObjectSource + ?Sized>(
    source: &S,
    field: RotateField,
    inherited: i64,
) -> Result<i64> {
    match field {
        RotateField::Inherit => Ok(inherited),
        RotateField::Value(value) => Ok(value),
        RotateField::Malformed(what) => Err(Error::Malformed { what, offset: None }),
        RotateField::Deferred(value) => match source.resolve(Some(&value))? {
            None | Some(Object::Null) => Ok(inherited),
            Some(value) => normalise_rotate_value(&value),
        },
    }
}

/// The content stream ids of a page, from its raw `/Contents` value.
fn contents_of<S: ObjectSource + ?Sized>(
    source: &S,
    contents: Option<Object>,
) -> Result<Vec<ObjectId>> {
    match contents {
        None | Some(Object::Null) => Ok(Vec::new()),
        Some(Object::Reference(id)) => match source.contents_array(id) {
            Ok(Some(ids)) => Ok(ids),
            _ => Ok(vec![id]),
        },
        Some(Object::Array(items)) => content_refs(&items),
        Some(_) => Err(Error::Malformed {
            what: "/Contents must be a stream reference or an array",
            offset: None,
        }),
    }
}

pub(super) fn collect_pages<S: ObjectSource + ?Sized>(
    source: &S,
    node: &Object,
    inherited: &Inherited,
    depth: usize,
    visited: &mut BTreeSet<ObjectId>,
    pages: &mut Vec<Page>,
) -> Result<()> {
    if depth > MAX_PAGE_TREE_DEPTH {
        return Err(Error::Malformed {
            what: "page tree is nested too deeply",
            offset: None,
        });
    }
    if pages.len() >= source.page_limit() {
        return Err(Error::TooMany {
            what: "the page tree",
            limit: source.page_limit(),
        });
    }
    let (id, summary) = match node {
        Object::Reference(id) => {
            // A node already on the walk path is a cycle. Recovery skips it
            // rather than refusing the whole tree: the pages reachable through
            // the rest of the tree are still readable, which is more than an
            // error would give. The `visited` set is what bounds the walk, so
            // skipping here cannot loop.
            if !visited.insert(*id) {
                return Ok(());
            }
            let summary = source.node_summary(*id)?;
            (Some(*id), summary)
        }
        Object::Dictionary(dict) => (None, summarize(dict)),
        _ => {
            return Err(Error::Malformed {
                what: "page tree node is not a dictionary or reference",
                offset: None,
            });
        }
    };
    let rotate = rotate_of(source, summary.rotate, inherited.rotate)?;
    let resources = match summary.resources {
        Some(resources) => resources_of(source, resources)?.or_else(|| inherited.resources.clone()),
        None => inherited.resources.clone(),
    };
    let media_box = resolve_box(source, b"MediaBox", summary.media_box)?.or(inherited.media_box);
    let crop_box = resolve_box(source, b"CropBox", summary.crop_box)?.or(inherited.crop_box);
    let inherited = Inherited {
        media_box,
        crop_box,
        rotate,
        resources,
    };

    if let Some(kids) = summary.kids {
        // Only the array itself may be indirect: the entries stay
        // references so that each page keeps its object id. A direct array
        // is iterated in place rather than cloned for every tree node.
        match kids {
            Object::Array(items) => {
                for kid in &items {
                    collect_pages(source, kid, &inherited, depth + 1, visited, pages)?;
                }
            }
            Object::Reference(kid) => match source.get_object(kid)? {
                Object::Array(items) => {
                    for kid in &items {
                        collect_pages(source, kid, &inherited, depth + 1, visited, pages)?;
                    }
                }
                _ => {
                    return Err(Error::Malformed {
                        what: "/Kids must be an array",
                        offset: None,
                    });
                }
            },
            _ => {
                return Err(Error::Malformed {
                    what: "/Kids must be an array",
                    offset: None,
                });
            }
        }
        return Ok(());
    }

    let type_is_page = match summary.type_reference {
        Some(reference) => matches!(
            source
                .resolve(Some(&reference))?
                .as_ref()
                .and_then(Object::as_name),
            Some(name) if name == b"Page"
        ),
        None => summary.type_is_page,
    };
    let is_page = type_is_page || summary.has_media_box || inherited.media_box.is_some();
    if !is_page {
        return Err(Error::Malformed {
            what: "page tree node has neither /Kids nor /Type /Page",
            offset: None,
        });
    }
    let contents = contents_of(source, summary.contents)?;
    let crop_box = inherited.crop_box.or(inherited.media_box);
    pages.push(Page {
        id,
        media_box: inherited.media_box,
        crop_box,
        rotate: inherited.rotate,
        resources: inherited.resources,
        contents,
    });
    Ok(())
}

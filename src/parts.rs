//! PDF 2.0 document parts (`/DPartRoot`, §14.12).

use alloc::collections::BTreeSet;
use alloc::vec::Vec;

use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

/// One node of the document part hierarchy (§14.12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentPart {
    /// The node's object id when it is an indirect object.
    pub id: Option<ObjectId>,
    /// The parent part's object id, when the node names one.
    pub parent: Option<ObjectId>,
    /// The `/DParts` child references, in declaration order.
    pub children: Vec<ObjectId>,
}

impl Document {
    /// Read the catalog's `/DPartRoot` hierarchy (§14.12), root first.
    ///
    /// Returns an empty list when the catalog has no `/DPartRoot`; a malformed
    /// root or a tree past the node/depth bound is refused.
    pub fn document_parts(&self) -> Result<Vec<DocumentPart>> {
        let catalog = self.catalog_dict()?;
        document_parts_in_catalog(self, &catalog)
    }
}

fn document_parts_in_catalog<S: ObjectSource>(
    source: &S,
    catalog: &Dictionary,
) -> Result<Vec<DocumentPart>> {
    let Some(root_value) = catalog.get(b"DPartRoot") else {
        return Ok(Vec::new());
    };
    if let Object::Dictionary(root) = root_value
        && root.entries().len() > 4096
    {
        return Err(Error::TooMany {
            what: "/DPartRoot entries",
            limit: 4096,
        });
    }
    let resolved = source.resolve_shallow(Some(root_value))?;
    let Some(Object::Dictionary(root)) = resolved else {
        if matches!(resolved, Some(Object::Null)) {
            return Ok(Vec::new());
        }
        return Err(Error::malformed("/DPartRoot must be a dictionary"));
    };
    if root.entries().len() > 4096 {
        return Err(Error::TooMany {
            what: "/DPartRoot entries",
            limit: 4096,
        });
    }
    let Some(node) = root.get(b"DPartRootNode") else {
        return Err(Error::malformed("/DPartRoot needs /DPartRootNode"));
    };
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    walk_part(source, node, None, 0, &mut seen, &mut out)?;
    Ok(out)
}

fn walk_part<S: ObjectSource>(
    source: &S,
    value: &Object,
    parent: Option<ObjectId>,
    depth: usize,
    seen: &mut BTreeSet<ObjectId>,
    out: &mut Vec<DocumentPart>,
) -> Result<()> {
    if depth > 64 || seen.len() >= 4096 || out.len() >= 4096 {
        return Err(Error::TooMany {
            what: "document parts",
            limit: 4096,
        });
    }
    let id = value.as_reference();
    if let Some(id) = id
        && !seen.insert(id)
    {
        return Ok(());
    }
    let Some(Object::Dictionary(dict)) = source.resolve_shallow(Some(value))? else {
        return Err(Error::malformed("a /DPart must be a dictionary"));
    };
    if dict.entries().len() > 4096 {
        return Err(Error::TooMany {
            what: "/DPart entries",
            limit: 4096,
        });
    }
    let named_parent = dict.get(b"Parent").and_then(Object::as_reference);
    let owned;
    let items: &[Object] = match dict.get(b"DParts") {
        Some(Object::Array(items)) => items.as_slice(),
        Some(Object::Null) => &[],
        Some(Object::Reference(reference)) => {
            owned = match source.get_object(*reference)? {
                Object::Array(items) => items,
                Object::Null => Vec::new(),
                _ => return Err(Error::malformed("/DParts must be an array")),
            };
            owned.as_slice()
        }
        Some(_) => return Err(Error::malformed("/DParts must be an array")),
        None => &[],
    };
    if items.len() > 4096 {
        return Err(Error::TooMany {
            what: "document parts",
            limit: 4096,
        });
    }
    let children: Vec<ObjectId> = items.iter().filter_map(Object::as_reference).collect();
    out.push(DocumentPart {
        id,
        parent: named_parent.or(parent),
        children,
    });
    for item in items {
        walk_part(source, item, id, depth + 1, seen, out)?;
    }
    Ok(())
}

/// The catalog's document parts through an overlay (`/DPartRoot`, §14.12).
pub(crate) fn document_parts_on<S: ObjectSource>(source: &S) -> Result<Vec<DocumentPart>> {
    let root_id = source.root_id()?;
    let catalog = match source.get_object(root_id)? {
        Object::Dictionary(dict) => dict,
        _ => return Err(Error::malformed("catalog /Root is not a dictionary")),
    };
    document_parts_in_catalog(source, &catalog)
}

fn is_typed_part<S: ObjectSource>(source: &S, id: ObjectId) -> Result<bool> {
    let object = source.get_object(id)?;
    let Some(dict) = object.as_dict() else {
        return Ok(false);
    };
    let ty = source.resolve_shallow(dict.get(b"Type"))?;
    Ok(ty.as_ref().and_then(Object::as_name) == Some(b"DPart".as_slice()))
}

/// Refuse a `/GoToDp` part that is not a declared, `/Type /DPart` object.
pub(crate) fn validate_go_to_dp_part<S: ObjectSource>(source: &S, part: ObjectId) -> Result<()> {
    if !is_typed_part(source, part)? {
        return Err(Error::malformed(
            "a /GoToDp action's part is not a /DPart dictionary",
        ));
    }
    let declared = document_parts_on(source)?
        .iter()
        .any(|entry| entry.id == Some(part));
    if !declared {
        return Err(Error::malformed(
            "a /GoToDp action names an undeclared document part",
        ));
    }
    Ok(())
}

/// The declared, typed `/DPart` object ids of a document, for outline authors.
pub(crate) fn declared_go_to_dp_parts<S: ObjectSource>(source: &S) -> Result<Vec<ObjectId>> {
    let mut out = Vec::new();
    for entry in document_parts_on(source)? {
        if let Some(id) = entry.id
            && is_typed_part(source, id)?
        {
            out.push(id);
        }
    }
    Ok(out)
}

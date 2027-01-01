//! Page XObject `/OC` optional-content authoring (§8.11, Table 97).

use alloc::vec::Vec;

use crate::document::ObjectSource;
use crate::document_edit::authoring_text::name_bytes;
use crate::document_edit::page_extgstate_edit::editable_page_resources;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page_inventory::MAX_RESOURCE_ENTRIES;
use crate::page_xobject_oc::{
    MAX_XOBJECT_OC_DEPTH, MAX_XOBJECT_OC_ENTRIES, XObjectOcKind, XObjectOptionalContent,
    classify_dictionary, resolve_chain, take_entry,
};

/// Validate and encode one authored `/OC` value, enforcing the same node and
/// depth bounds as the reader.
fn encode_optional_content<S: ObjectSource + ?Sized>(
    source: &S,
    value: &XObjectOptionalContent,
) -> Result<Object> {
    let mut budget = MAX_XOBJECT_OC_ENTRIES;
    let mut path = Vec::new();
    encode_value(source, value, 1, &mut budget, &mut path)
}

fn encode_value<S: ObjectSource + ?Sized>(
    source: &S,
    value: &XObjectOptionalContent,
    depth: usize,
    budget: &mut usize,
    path: &mut Vec<u32>,
) -> Result<Object> {
    match value {
        XObjectOptionalContent::Array(items) => {
            if depth > MAX_XOBJECT_OC_DEPTH {
                return Err(Error::malformed(
                    "an XObject /OC array is nested too deeply",
                ));
            }
            take_entry(budget)?;
            let mut encoded = Vec::with_capacity(items.len().min(MAX_XOBJECT_OC_ENTRIES));
            for item in items {
                encoded.push(encode_value(source, item, depth + 1, budget, path)?);
            }
            Ok(Object::Array(encoded))
        }
        XObjectOptionalContent::GroupReference(id) => {
            take_entry(budget)?;
            encode_reference(source, *id, XObjectOcKind::Group, path)
        }
        XObjectOptionalContent::MembershipReference(id) => {
            take_entry(budget)?;
            encode_reference(source, *id, XObjectOcKind::Membership, path)
        }
        XObjectOptionalContent::Group(dict) => {
            take_entry(budget)?;
            encode_dictionary(source, dict, XObjectOcKind::Group)
        }
        XObjectOptionalContent::Membership(dict) => {
            take_entry(budget)?;
            encode_dictionary(source, dict, XObjectOcKind::Membership)
        }
    }
}

fn encode_reference<S: ObjectSource + ?Sized>(
    source: &S,
    id: ObjectId,
    expected: XObjectOcKind,
    path: &[u32],
) -> Result<Object> {
    let (resolved, chain) = resolve_chain(source, &Object::Reference(id), path)?;
    let Object::Dictionary(dict) = resolved else {
        return Err(Error::malformed(
            "an XObject /OC reference must resolve to an optional content dictionary",
        ));
    };
    check_kind(source, &dict, expected)?;
    let terminal = chain.last().copied().unwrap_or(id);
    Ok(Object::Reference(terminal))
}

fn encode_dictionary<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
    expected: XObjectOcKind,
) -> Result<Object> {
    check_kind(source, dict, expected)?;
    Ok(Object::Dictionary(dict.clone()))
}

fn check_kind<S: ObjectSource + ?Sized>(
    source: &S,
    dict: &Dictionary,
    expected: XObjectOcKind,
) -> Result<()> {
    if classify_dictionary(source, dict)? != expected {
        return Err(Error::malformed(match expected {
            XObjectOcKind::Group => "an XObject /OC group must be an OCG dictionary",
            XObjectOcKind::Membership => "an XObject /OC membership must be an OCMD dictionary",
        }));
    }
    Ok(())
}

/// The page's effective `/Resources /XObject` map, resolved and bounded.
fn xobject_map(edit: &MutableDocument, resources: &Dictionary) -> Result<Dictionary> {
    let Some(value) = resources.get(b"XObject") else {
        return Ok(Dictionary::new());
    };
    let (resolved, _) = resolve_chain(edit, value, &[])?;
    let map = match resolved {
        Object::Null => return Ok(Dictionary::new()),
        Object::Dictionary(map) => map,
        _ => return Err(Error::malformed("a page /Resources /XObject dictionary")),
    };
    if map.entries().len() > MAX_RESOURCE_ENTRIES {
        return Err(Error::TooMany {
            what: "page /XObject resource entries",
            limit: MAX_RESOURCE_ENTRIES,
        });
    }
    Ok(map)
}

/// Resolve the named XObject resource, requiring an Image or Form XObject.
///
/// Returns the terminal indirect object id (when the entry is indirect) and
/// the resolved object, or `None` when the resource is absent or null.
fn named_xobject(
    edit: &MutableDocument,
    map: &Dictionary,
    key: &[u8],
) -> Result<Option<(Option<ObjectId>, Object)>> {
    let Some(value) = map.get(key) else {
        return Ok(None);
    };
    let (resolved, chain) = resolve_chain(edit, value, &[])?;
    match &resolved {
        Object::Null => return Ok(None),
        Object::Stream(stream) => check_xobject_dict(edit, stream.dict())?,
        Object::Dictionary(dict) => check_xobject_dict(edit, dict)?,
        _ => {
            return Err(Error::malformed(
                "the named /XObject resource is not an Image or Form XObject",
            ));
        }
    }
    Ok(Some((chain.last().copied(), resolved)))
}

fn check_xobject_dict(edit: &MutableDocument, dict: &Dictionary) -> Result<()> {
    if dict.entries().len() > MAX_RESOURCE_ENTRIES {
        return Err(Error::TooMany {
            what: "an XObject dictionary's entries",
            limit: MAX_RESOURCE_ENTRIES,
        });
    }
    let Some(subtype) = dict.get(b"Subtype") else {
        return Err(Error::malformed(
            "the named /XObject resource is not an Image or Form XObject",
        ));
    };
    match resolve_chain(edit, subtype, &[])?.0 {
        Object::Name(name) if name.as_slice() == b"Image" || name.as_slice() == b"Form" => Ok(()),
        _ => Err(Error::malformed(
            "the named /XObject resource is not an Image or Form XObject",
        )),
    }
}

fn has_oc(object: &Object) -> bool {
    match object {
        Object::Stream(stream) => stream.dict().contains_key(b"OC"),
        Object::Dictionary(dict) => dict.contains_key(b"OC"),
        _ => false,
    }
}

fn apply_oc(object: &mut Object, value: Option<&Object>) -> Result<()> {
    let dict = match object {
        Object::Stream(stream) => stream.dict_mut(),
        Object::Dictionary(dict) => dict,
        _ => {
            return Err(Error::malformed(
                "the named /XObject resource is not an Image or Form XObject",
            ));
        }
    };
    match value {
        Some(value) => {
            dict.insert("OC", value.clone());
        }
        None => {
            dict.remove(b"OC");
        }
    }
    if dict.entries().len() > MAX_RESOURCE_ENTRIES {
        return Err(Error::TooMany {
            what: "an XObject dictionary's entries",
            limit: MAX_RESOURCE_ENTRIES,
        });
    }
    Ok(())
}

/// The page dictionary, effective resources and `/XObject` map needed to
/// rewrite a direct resource entry page-locally.
struct PageContext {
    page_id: ObjectId,
    page_dict: Dictionary,
    resources: Dictionary,
    map: Dictionary,
}

/// Write the updated XObject back: indirect targets keep the resource map and
/// page resources unchanged; a direct entry rewrites a page-local copy of the
/// map and resources.
fn write_target(
    edit: &mut MutableDocument,
    target_id: Option<ObjectId>,
    key: &[u8],
    updated: Object,
    mut page: PageContext,
) {
    match target_id {
        Some(id) => edit.set_object(id, updated),
        None => {
            page.map.insert(key.to_vec(), updated);
            page.resources
                .insert("XObject", Object::Dictionary(page.map));
            page.page_dict
                .insert("Resources", Object::Dictionary(page.resources));
            edit.set_object(page.page_id, Object::Dictionary(page.page_dict));
        }
    }
}

impl MutableDocument {
    /// Set or clear the `/OC` optional-content value of the named Image or
    /// Form XObject resource on page `index` (§8.11, Table 97).
    ///
    /// `resource_name` is the page `/Resources /XObject` key and must be
    /// non-empty and at most 4096 bytes. `Some(value)` writes `/OC` as a
    /// reference, direct dictionary or array; `None` removes `/OC`.
    ///
    /// References must resolve through aliases to a dictionary whose `/Type`,
    /// when present, names `/OCG` for
    /// [`XObjectOptionalContent::GroupReference`] or `/OCMD` for
    /// [`XObjectOptionalContent::MembershipReference`]; direct dictionaries
    /// must classify the same way (without `/Type`, a dictionary carrying
    /// `/OCGs` or `/VE` is a membership, otherwise a group). Arrays may nest,
    /// hold references, direct dictionaries and nested arrays, and may not
    /// nest deeper than [`MAX_XOBJECT_OC_DEPTH`] or exceed
    /// [`MAX_XOBJECT_OC_ENTRIES`] nodes. Reference cycles, chains deeper than
    /// 32, a missing target or XObject, and over-cap resource, XObject or `/OC`
    /// dictionaries are refused.
    ///
    /// Every other key of the XObject dictionary, its stream bytes, other
    /// `/XObject` entries and unrelated resources and page entries are
    /// preserved. An indirect XObject is updated in place; a direct entry
    /// rewrites a page-local copy of the `/XObject` map and `/Resources`.
    /// Refusals leave the document unchanged.
    pub fn set_page_xobject_optional_content(
        &mut self,
        index: usize,
        resource_name: &str,
        optional_content: Option<&XObjectOptionalContent>,
    ) -> Result<()> {
        let key = name_bytes(resource_name, "an XObject resource name must not be empty")?;
        self.atomic(|edit| {
            let encoded = optional_content
                .map(|value| encode_optional_content(edit, value))
                .transpose()?;
            let (page_id, page_dict, resources) = editable_page_resources(edit, index)?;
            let map = xobject_map(edit, &resources)?;
            let Some((target_id, mut object)) = named_xobject(edit, &map, &key)? else {
                return Err(Error::malformed(
                    "the page has no XObject resource with that name",
                ));
            };
            apply_oc(&mut object, encoded.as_ref())?;
            write_target(
                edit,
                target_id,
                &key,
                object,
                PageContext {
                    page_id,
                    page_dict,
                    resources,
                    map,
                },
            );
            Ok(())
        })
    }

    /// Clear the `/OC` optional-content value of the named Image or Form
    /// XObject resource on page `index` (§8.11, Table 97).
    ///
    /// The resource name and XObject checks follow
    /// [`set_page_xobject_optional_content`](Self::set_page_xobject_optional_content).
    /// An absent `/XObject` map, resource or `/OC` entry is a no-op; every
    /// other XObject dictionary key, the stream bytes, other `/XObject` entries
    /// and unrelated resources and page entries are preserved. A non-Image,
    /// non-Form XObject and malformed existing resources or maps are refused.
    pub fn clear_page_xobject_optional_content(
        &mut self,
        index: usize,
        resource_name: &str,
    ) -> Result<()> {
        let key = name_bytes(resource_name, "an XObject resource name must not be empty")?;
        self.atomic(|edit| {
            let (page_id, page_dict, resources) = editable_page_resources(edit, index)?;
            let map = xobject_map(edit, &resources)?;
            let Some((target_id, mut object)) = named_xobject(edit, &map, &key)? else {
                return Ok(());
            };
            if !has_oc(&object) {
                return Ok(());
            }
            apply_oc(&mut object, None)?;
            write_target(
                edit,
                target_id,
                &key,
                object,
                PageContext {
                    page_id,
                    page_dict,
                    resources,
                    map,
                },
            );
            Ok(())
        })
    }
}

//! Image XObject `/Intent` rendering intent authoring (§8.9.5 Table 87).

use crate::document_edit::authoring_text::name_bytes;
use crate::document_edit::page_extgstate_edit::editable_page_resources;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};
use crate::page_image_intent::{MAX_IMAGE_XOBJECT_ENTRIES, validate_image_intent};

const MAX_REFERENCE_DEPTH: usize = 32;

/// Follow an indirect reference chain in an edit overlay, refusing cycles and
/// deep chains.
fn resolve_chain(edit: &MutableDocument, value: &Object) -> Result<Option<Object>> {
    let mut current = value.clone();
    let mut seen = 0usize;
    loop {
        match current {
            Object::Reference(id) => {
                if seen >= MAX_REFERENCE_DEPTH {
                    return Err(Error::malformed(
                        "an image /Intent indirect reference chain is too deep",
                    ));
                }
                seen += 1;
                current = edit.get_object(id)?;
            }
            Object::Null => return Ok(None),
            other => return Ok(Some(other)),
        }
    }
}

/// The page's `/Resources /XObject` map, resolved and bounded.
pub(crate) fn image_xobject_map(
    edit: &MutableDocument,
    resources: &Dictionary,
) -> Result<Dictionary> {
    let Some(value) = resources.get(b"XObject") else {
        return Ok(Dictionary::new());
    };
    let map = match resolve_chain(edit, value)? {
        None => return Ok(Dictionary::new()),
        Some(Object::Dictionary(map)) => map,
        Some(_) => return Err(Error::malformed("/Resources /XObject must be a dictionary")),
    };
    if map.entries().len() > MAX_IMAGE_XOBJECT_ENTRIES {
        return Err(Error::TooMany {
            what: "page /XObject resource entries",
            limit: MAX_IMAGE_XOBJECT_ENTRIES,
        });
    }
    Ok(map)
}

/// Resolve the named XObject entry, requiring it to be an image XObject.
///
/// Returns whether the resource entry was an indirect reference and the final
/// resolved object.
pub(crate) fn named_image(
    edit: &MutableDocument,
    map: &Dictionary,
    key: &[u8],
) -> Result<Option<(bool, Object)>> {
    let Some(value) = map.get(key) else {
        return Ok(None);
    };
    let indirect = matches!(value, Object::Reference(_));
    let Some(object) = resolve_chain(edit, value)? else {
        return Ok(None);
    };
    let dict = match &object {
        Object::Stream(stream) => stream.dict(),
        Object::Dictionary(dict) => dict,
        _ => {
            return Err(Error::malformed(
                "the named /XObject resource is not an image XObject",
            ));
        }
    };
    let is_image = match dict.get(b"Subtype") {
        Some(value) => matches!(
            resolve_chain(edit, value)?,
            Some(Object::Name(name)) if name == b"Image"
        ),
        None => false,
    };
    if !is_image {
        return Err(Error::malformed(
            "the named /XObject resource is not an image XObject",
        ));
    }
    Ok(Some((indirect, object)))
}

/// Whether the resolved image object already carries `/Intent`.
fn has_intent(object: &Object) -> bool {
    match object {
        Object::Stream(stream) => stream.dict().contains_key(b"Intent"),
        Object::Dictionary(dict) => dict.contains_key(b"Intent"),
        _ => false,
    }
}

/// Write or remove `/Intent` on the resolved image object, preserving its
/// other dictionary entries and stream data.
fn apply_intent(object: &mut Object, intent: Option<&str>) -> Result<()> {
    let dict = match object {
        Object::Stream(stream) => stream.dict_mut(),
        Object::Dictionary(dict) => dict,
        _ => {
            return Err(Error::malformed(
                "the named /XObject resource is not an image XObject",
            ));
        }
    };
    match intent {
        Some(name) => {
            dict.insert("Intent", Object::name(name));
        }
        None => {
            dict.remove(b"Intent");
        }
    }
    Ok(())
}

/// Replace the page's `/XObject` map with a page-local copy carrying `map`.
pub(crate) fn store_xobjects(
    edit: &mut MutableDocument,
    page_id: crate::object::ObjectId,
    mut page_dict: Dictionary,
    mut resources: Dictionary,
    map: Dictionary,
) {
    resources.insert("XObject", Object::Dictionary(map));
    page_dict.insert("Resources", Object::Dictionary(resources));
    edit.set_object(page_id, Object::Dictionary(page_dict));
}

impl MutableDocument {
    /// Set or remove the `/Intent` rendering intent of the named image XObject
    /// resource on page `index` (§8.9.5 Table 87).
    ///
    /// `resource_name` is the `/Resources /XObject` key and must be non-empty
    /// and at most 4096 bytes. A supplied `intent` must be
    /// `RelativeColorimetric`, `AbsoluteColorimetric`, `Saturation` or
    /// `Perceptual` and is validated before the document changes; `None`
    /// removes `/Intent`. The named resource must resolve to an image XObject
    /// (`/Subtype /Image`). Every other key of the image dictionary, its
    /// stream data, other `/XObject` entries (including non-image XObjects) and
    /// unrelated resources and page entries are preserved. The image object,
    /// `/XObject` map and `/Resources` are written as page-local copies so
    /// pages sharing resources or the image stay unchanged.
    ///
    /// A direct page, an out-of-range index, a missing resource, a non-image
    /// XObject, malformed existing resources or maps, an over-cap `/XObject`
    /// map and an exhausted object space are refused without changing the
    /// document.
    pub fn set_page_image_intent(
        &mut self,
        index: usize,
        resource_name: &str,
        intent: Option<&str>,
    ) -> Result<()> {
        let key = name_bytes(
            resource_name,
            "an image XObject resource name must not be empty",
        )?;
        if let Some(intent) = intent {
            validate_image_intent(intent)?;
        }
        self.atomic(|edit| edit.set_page_image_intent_inner(index, &key, intent))
    }

    fn set_page_image_intent_inner(
        &mut self,
        index: usize,
        key: &[u8],
        intent: Option<&str>,
    ) -> Result<()> {
        let (page_id, page_dict, resources) = editable_page_resources(self, index)?;
        let mut map = image_xobject_map(self, &resources)?;
        let (indirect, mut object) = named_image(self, &map, key)?
            .ok_or_else(|| Error::malformed("no image XObject with that resource name"))?;
        if intent.is_none() && !has_intent(&object) {
            return Ok(());
        }
        apply_intent(&mut object, intent)?;
        let updated = if indirect {
            Object::Reference(self.try_add_object(object)?)
        } else {
            object
        };
        map.insert(key.to_vec(), updated);
        store_xobjects(self, page_id, page_dict, resources, map);
        Ok(())
    }

    /// Remove the `/Intent` rendering intent from the named image XObject
    /// resource on page `index` (§8.9.5 Table 87).
    ///
    /// The name is validated like
    /// [`set_page_image_intent`](Self::set_page_image_intent). Every other key
    /// of the image dictionary, its stream data, other `/XObject` entries and
    /// unrelated resources and page entries are preserved. The image resource
    /// itself is kept even when `/Intent` is its only entry. An absent
    /// `/XObject` map, resource or `/Intent` entry is left untouched; a
    /// non-image XObject and malformed existing resources or maps are refused.
    pub fn clear_page_image_intent(&mut self, index: usize, resource_name: &str) -> Result<()> {
        let key = name_bytes(
            resource_name,
            "an image XObject resource name must not be empty",
        )?;
        self.atomic(|edit| edit.clear_page_image_intent_inner(index, &key))
    }

    fn clear_page_image_intent_inner(&mut self, index: usize, key: &[u8]) -> Result<()> {
        let (page_id, page_dict, resources) = editable_page_resources(self, index)?;
        let mut map = image_xobject_map(self, &resources)?;
        let Some((indirect, mut object)) = named_image(self, &map, key)? else {
            return Ok(());
        };
        if !has_intent(&object) {
            return Ok(());
        }
        apply_intent(&mut object, None)?;
        let updated = if indirect {
            Object::Reference(self.try_add_object(object)?)
        } else {
            object
        };
        map.insert(key.to_vec(), updated);
        store_xobjects(self, page_id, page_dict, resources, map);
        Ok(())
    }
}

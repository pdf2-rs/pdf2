//! Image XObject `/Alternates` alternate image authoring (§8.9.5 Table 89).

use alloc::vec::Vec;

use crate::document_edit::authoring_text::name_bytes;
use crate::document_edit::page_extgstate_edit::editable_page_resources;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page_image_alternates::{
    ImageAlternate, MAX_IMAGE_ALTERNATE_OC_ENTRIES, MAX_IMAGE_ALTERNATES,
};
use crate::page_inventory::MAX_RESOURCE_ENTRIES;

const MAX_REFERENCE_DEPTH: usize = 32;

/// Follow an indirect reference chain in an edit overlay, refusing cycles and
/// deep chains.
fn resolve_chain(edit: &MutableDocument, value: &Object) -> Result<Option<Object>> {
    let mut current = value.clone();
    for _ in 0..MAX_REFERENCE_DEPTH {
        match current {
            Object::Reference(id) => current = edit.get_object(id)?,
            Object::Null => return Ok(None),
            other => return Ok(Some(other)),
        }
    }
    match current {
        Object::Reference(_) => Err(Error::malformed(
            "an image /Alternates indirect reference chain is too deep",
        )),
        Object::Null => Ok(None),
        other => Ok(Some(other)),
    }
}

/// The page's `/Resources /XObject` map, resolved and bounded.
fn image_xobject_map(edit: &MutableDocument, resources: &Dictionary) -> Result<Dictionary> {
    let Some(value) = resources.get(b"XObject") else {
        return Ok(Dictionary::new());
    };
    let map = match resolve_chain(edit, value)? {
        None => return Ok(Dictionary::new()),
        Some(Object::Dictionary(map)) => map,
        Some(_) => return Err(Error::malformed("/Resources /XObject must be a dictionary")),
    };
    if map.entries().len() > MAX_RESOURCE_ENTRIES {
        return Err(Error::TooMany {
            what: "page /XObject resource entries",
            limit: MAX_RESOURCE_ENTRIES,
        });
    }
    Ok(map)
}

/// Resolve the named XObject entry, requiring it to be an image XObject.
///
/// Returns whether the resource entry was an indirect reference and the final
/// resolved object.
fn named_image(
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

/// Whether the resolved image object already carries `/Alternates`.
fn has_alternates(object: &Object) -> bool {
    match object {
        Object::Stream(stream) => stream.dict().contains_key(b"Alternates"),
        Object::Dictionary(dict) => dict.contains_key(b"Alternates"),
        _ => false,
    }
}

/// Write or remove `/Alternates` on the resolved image object, preserving its
/// other dictionary entries and stream data.
fn apply_alternates(object: &mut Object, alternates: Option<Object>) -> Result<()> {
    let dict = match object {
        Object::Stream(stream) => stream.dict_mut(),
        Object::Dictionary(dict) => dict,
        _ => {
            return Err(Error::malformed(
                "the named /XObject resource is not an image XObject",
            ));
        }
    };
    match alternates {
        Some(value) => {
            dict.insert("Alternates", value);
        }
        None => {
            dict.remove(b"Alternates");
        }
    }
    Ok(())
}

/// Validate one alternate's `/Image` reference resolves to an image stream.
fn validate_image_reference(edit: &MutableDocument, id: ObjectId) -> Result<()> {
    let resolved = resolve_chain(edit, &Object::Reference(id))?
        .ok_or_else(|| Error::malformed("an image alternate /Image must be an image stream"))?;
    let Object::Stream(stream) = resolved else {
        return Err(Error::malformed(
            "an image alternate /Image must be an image stream",
        ));
    };
    if let Some(kind) = stream.dict().get(b"Subtype") {
        match resolve_chain(edit, kind)? {
            Some(Object::Name(name)) if name.as_slice() == b"Image" => {}
            _ => {
                return Err(Error::malformed(
                    "an image alternate /Image stream must have /Subtype /Image",
                ));
            }
        }
    }
    Ok(())
}

/// Validate one alternate `/OC` reference resolves to an OCG or OCMD
/// dictionary.
fn validate_oc_reference(edit: &MutableDocument, id: ObjectId) -> Result<()> {
    let resolved = resolve_chain(edit, &Object::Reference(id))?.ok_or_else(|| {
        Error::malformed("an image alternate /OC must reference an OCG or OCMD dictionary")
    })?;
    let Object::Dictionary(dict) = resolved else {
        return Err(Error::malformed(
            "an image alternate /OC must reference an OCG or OCMD dictionary",
        ));
    };
    if let Some(kind) = dict.get(b"Type") {
        match resolve_chain(edit, kind)? {
            Some(Object::Name(name)) if name.as_slice() == b"OCG" || name.as_slice() == b"OCMD" => {
            }
            _ => {
                return Err(Error::malformed(
                    "an image alternate /OC dictionary /Type must be OCG or OCMD",
                ));
            }
        }
    }
    Ok(())
}

/// Validate and build the `/Alternates` array written on an image XObject.
fn build_alternates_array(edit: &MutableDocument, alternates: &[ImageAlternate]) -> Result<Object> {
    if alternates.len() > MAX_IMAGE_ALTERNATES {
        return Err(Error::TooMany {
            what: "image /Alternates entries",
            limit: MAX_IMAGE_ALTERNATES,
        });
    }
    let mut items = Vec::with_capacity(alternates.len());
    for alternate in alternates {
        if alternate.direct {
            return Err(Error::malformed(
                "a direct /Image stream cannot be authored; reference an image XObject",
            ));
        }
        let Some(image) = alternate.image else {
            return Err(Error::malformed(
                "an image alternate must reference an /Image stream",
            ));
        };
        validate_image_reference(edit, image)?;
        if alternate.optional_content.len() > MAX_IMAGE_ALTERNATE_OC_ENTRIES {
            return Err(Error::TooMany {
                what: "an image alternate /OC array",
                limit: MAX_IMAGE_ALTERNATE_OC_ENTRIES,
            });
        }
        for id in &alternate.optional_content {
            validate_oc_reference(edit, *id)?;
        }
        let mut entry = Dictionary::new();
        entry.insert("Image", Object::Reference(image));
        entry.insert(
            "DefaultForPrinting",
            Object::Boolean(alternate.default_for_printing),
        );
        if !alternate.optional_content.is_empty() {
            let oc = alternate
                .optional_content
                .iter()
                .map(|id| Object::Reference(*id))
                .collect::<Vec<_>>();
            entry.insert("OC", Object::Array(oc));
        }
        items.push(Object::Dictionary(entry));
    }
    Ok(Object::Array(items))
}

/// Replace the page's `/XObject` map with a page-local copy carrying `map`.
fn store_xobjects(
    edit: &mut MutableDocument,
    page_id: ObjectId,
    mut page_dict: Dictionary,
    mut resources: Dictionary,
    map: Dictionary,
) {
    resources.insert("XObject", Object::Dictionary(map));
    page_dict.insert("Resources", Object::Dictionary(resources));
    edit.set_object(page_id, Object::Dictionary(page_dict));
}

impl MutableDocument {
    /// Set the `/Alternates` alternate image entries of the named image
    /// XObject resource on page `index` (§8.9.5 Table 89).
    ///
    /// `resource_name` is the `/Resources /XObject` key and must be non-empty
    /// and at most 4096 bytes. The named resource must resolve to an image
    /// XObject (`/Subtype /Image`). Each supplied [`ImageAlternate`] must name
    /// its alternate image as an indirect stream reference (`image` is
    /// `Some(id)`, `direct` is false), and the reference must resolve to an
    /// image stream; its `/OC` ids must resolve to optional content group or
    /// membership dictionaries. At most 4096 alternates and 4096 `/OC`
    /// references per alternate are accepted, and every check runs before the
    /// document changes. An empty slice writes an empty `/Alternates` array;
    /// [`clear_page_image_alternates`](Self::clear_page_image_alternates)
    /// removes the key.
    ///
    /// Every other key of the image dictionary, its stream data, other
    /// `/XObject` entries (including non-image XObjects) and unrelated
    /// resources and page entries are preserved. The image object, `/XObject`
    /// map and `/Resources` are written as page-local copies so pages sharing
    /// resources or the image stay unchanged.
    ///
    /// A direct page, an out-of-range index, a missing resource, a non-image
    /// XObject, malformed existing resources or maps, an over-cap `/XObject`
    /// map, a malformed alternate entry reference and an exhausted object
    /// space are refused without changing the document.
    pub fn set_page_image_alternates(
        &mut self,
        index: usize,
        resource_name: &str,
        alternates: &[ImageAlternate],
    ) -> Result<()> {
        let key = name_bytes(
            resource_name,
            "an image XObject resource name must not be empty",
        )?;
        if alternates.len() > MAX_IMAGE_ALTERNATES {
            return Err(Error::TooMany {
                what: "image /Alternates entries",
                limit: MAX_IMAGE_ALTERNATES,
            });
        }
        self.atomic(|edit| edit.set_page_image_alternates_inner(index, &key, alternates))
    }

    fn set_page_image_alternates_inner(
        &mut self,
        index: usize,
        key: &[u8],
        alternates: &[ImageAlternate],
    ) -> Result<()> {
        let array = build_alternates_array(self, alternates)?;
        let (page_id, page_dict, resources) = editable_page_resources(self, index)?;
        let mut map = image_xobject_map(self, &resources)?;
        let (indirect, mut object) = named_image(self, &map, key)?
            .ok_or_else(|| Error::malformed("no image XObject with that resource name"))?;
        apply_alternates(&mut object, Some(array))?;
        let updated = if indirect {
            Object::Reference(self.try_add_object(object)?)
        } else {
            object
        };
        map.insert(key.to_vec(), updated);
        store_xobjects(self, page_id, page_dict, resources, map);
        Ok(())
    }

    /// Remove the `/Alternates` alternate image entries from the named image
    /// XObject resource on page `index` (§8.9.5 Table 89).
    ///
    /// The name is validated like
    /// [`set_page_image_alternates`](Self::set_page_image_alternates). Every
    /// other key of the image dictionary, its stream data, other `/XObject`
    /// entries and unrelated resources and page entries are preserved. The
    /// image resource itself is kept even when `/Alternates` is its only
    /// entry. An absent `/XObject` map, resource or `/Alternates` entry is
    /// left untouched; a non-image XObject and malformed existing resources or
    /// maps are refused.
    pub fn clear_page_image_alternates(&mut self, index: usize, resource_name: &str) -> Result<()> {
        let key = name_bytes(
            resource_name,
            "an image XObject resource name must not be empty",
        )?;
        self.atomic(|edit| edit.clear_page_image_alternates_inner(index, &key))
    }

    fn clear_page_image_alternates_inner(&mut self, index: usize, key: &[u8]) -> Result<()> {
        let (page_id, page_dict, resources) = editable_page_resources(self, index)?;
        let mut map = image_xobject_map(self, &resources)?;
        let Some((indirect, mut object)) = named_image(self, &map, key)? else {
            return Ok(());
        };
        if !has_alternates(&object) {
            return Ok(());
        }
        apply_alternates(&mut object, None)?;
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

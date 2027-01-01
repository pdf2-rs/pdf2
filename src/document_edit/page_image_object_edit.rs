//! Image XObject dictionary entry authoring (§8.9.5 Table 87).

use alloc::vec::Vec;

use crate::document_edit::authoring_text::name_bytes;
use crate::document_edit::page_extgstate_edit::editable_page_resources;
use crate::document_edit::page_image_intent_edit::{
    image_xobject_map, named_image, store_xobjects,
};
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};
use crate::page_image_object::{ImageObjectEntries, validate_decode_values};

/// Whether a resolved image object already carries one of the authored keys.
fn has_entries(object: &Object) -> bool {
    let dict: &Dictionary = match object {
        Object::Stream(stream) => stream.dict(),
        Object::Dictionary(dict) => dict,
        _ => return false,
    };
    [
        b"Decode".as_slice(),
        b"ImageMask".as_slice(),
        b"Interpolate".as_slice(),
    ]
    .iter()
    .any(|key| dict.contains_key(key))
}

/// Write or remove the authored keys on the resolved image object, preserving
/// its other dictionary entries and stream data.
fn apply_entries(object: &mut Object, entries: &ImageObjectEntries) -> Result<()> {
    let dict = match object {
        Object::Stream(stream) => stream.dict_mut(),
        Object::Dictionary(dict) => dict,
        _ => {
            return Err(Error::malformed(
                "the named /XObject resource is not an image XObject",
            ));
        }
    };
    match &entries.decode {
        Some(values) => {
            let mut items = Vec::with_capacity(values.len());
            for &value in values {
                items.push(Object::Real(value));
            }
            dict.insert("Decode", Object::Array(items));
        }
        None => {
            dict.remove(b"Decode");
        }
    }
    match entries.image_mask {
        Some(flag) => {
            dict.insert("ImageMask", Object::Boolean(flag));
        }
        None => {
            dict.remove(b"ImageMask");
        }
    }
    match entries.interpolate {
        Some(flag) => {
            dict.insert("Interpolate", Object::Boolean(flag));
        }
        None => {
            dict.remove(b"Interpolate");
        }
    }
    Ok(())
}

impl MutableDocument {
    /// Set or remove the `/Decode`, `/ImageMask` and `/Interpolate` entries of
    /// the named image XObject resource on page `index` (§8.9.5 Table 87).
    ///
    /// `resource_name` is the `/Resources /XObject` key and must be non-empty
    /// and at most 4096 bytes. Every supplied [`ImageObjectEntries`] field is
    /// validated before the document changes: `/Decode` must be one minimum
    /// and one maximum finite number per colour component (at most 64
    /// numbers); `None` removes that entry. The named resource must resolve to
    /// an image XObject (`/Subtype /Image`). Every other key of the image
    /// dictionary (including `/Intent`, authored by
    /// [`set_page_image_intent`](Self::set_page_image_intent), and the read-only
    /// `/Mask`, `/SMask` and `/Matte` entries), its stream data, other
    /// `/XObject` entries (including non-image XObjects) and unrelated
    /// resources and page entries are preserved. The image object, `/XObject`
    /// map and `/Resources` are written as page-local copies so pages sharing
    /// resources or the image stay unchanged.
    ///
    /// A direct page, an out-of-range index, a missing resource, a non-image
    /// XObject, malformed existing resources or maps, an over-cap `/XObject`
    /// map and an exhausted object space are refused without changing the
    /// document.
    pub fn set_page_image_object_entries(
        &mut self,
        index: usize,
        resource_name: &str,
        entries: &ImageObjectEntries,
    ) -> Result<()> {
        let key = name_bytes(
            resource_name,
            "an image XObject resource name must not be empty",
        )?;
        if let Some(decode) = &entries.decode {
            validate_decode_values(decode)?;
        }
        self.atomic(|edit| edit.set_page_image_object_entries_inner(index, &key, entries))
    }

    fn set_page_image_object_entries_inner(
        &mut self,
        index: usize,
        key: &[u8],
        entries: &ImageObjectEntries,
    ) -> Result<()> {
        let (page_id, page_dict, resources) = editable_page_resources(self, index)?;
        let mut map = image_xobject_map(self, &resources)?;
        let (indirect, mut object) = named_image(self, &map, key)?
            .ok_or_else(|| Error::malformed("no image XObject with that resource name"))?;
        let removing = entries.decode.is_none()
            && entries.image_mask.is_none()
            && entries.interpolate.is_none();
        if removing && !has_entries(&object) {
            return Ok(());
        }
        apply_entries(&mut object, entries)?;
        let updated = if indirect {
            Object::Reference(self.try_add_object(object)?)
        } else {
            object
        };
        map.insert(key.to_vec(), updated);
        store_xobjects(self, page_id, page_dict, resources, map);
        Ok(())
    }

    /// Remove the `/Decode`, `/ImageMask` and `/Interpolate` entries from the
    /// named image XObject resource on page `index` (§8.9.5 Table 87).
    ///
    /// The name is validated like
    /// [`set_page_image_object_entries`](Self::set_page_image_object_entries).
    /// Every other key of the image dictionary (including `/Intent`), its
    /// stream data, other `/XObject` entries and unrelated resources and page
    /// entries are preserved. The image resource itself is kept even when no
    /// keys remain. An absent `/XObject` map, resource or authored entry is
    /// left untouched; a non-image XObject and malformed existing resources or
    /// maps are refused.
    pub fn clear_page_image_object_entries(
        &mut self,
        index: usize,
        resource_name: &str,
    ) -> Result<()> {
        let key = name_bytes(
            resource_name,
            "an image XObject resource name must not be empty",
        )?;
        self.atomic(|edit| edit.clear_page_image_object_entries_inner(index, &key))
    }

    fn clear_page_image_object_entries_inner(&mut self, index: usize, key: &[u8]) -> Result<()> {
        let (page_id, page_dict, resources) = editable_page_resources(self, index)?;
        let mut map = image_xobject_map(self, &resources)?;
        let Some((indirect, mut object)) = named_image(self, &map, key)? else {
            return Ok(());
        };
        if !has_entries(&object) {
            return Ok(());
        }
        apply_entries(&mut object, &ImageObjectEntries::default())?;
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

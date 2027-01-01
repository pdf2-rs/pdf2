//! Page `/Resources /ColorSpace` resource entry authoring (§8.6.5).

use crate::document_edit::authoring_text::name_bytes;
use crate::document_edit::page_extgstate_edit::editable_page_resources;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};
use crate::page_color_space_resources::{
    PageColorSpaceResource, validate_colour_space_value, validate_colour_space_values,
};
use crate::page_default_colorspaces::{MAX_COLOR_SPACE_ENTRIES, read_colour_space_map};

fn store_colour_space_map(
    edit: &mut MutableDocument,
    page_id: crate::object::ObjectId,
    mut page_dict: Dictionary,
    mut resources: Dictionary,
    map: Dictionary,
) {
    if map.is_empty() {
        resources.remove(b"ColorSpace");
    } else {
        resources.insert("ColorSpace", Object::Dictionary(map));
    }
    page_dict.insert("Resources", Object::Dictionary(resources));
    edit.set_object(page_id, Object::Dictionary(page_dict));
}

impl MutableDocument {
    /// Set one named page `/Resources /ColorSpace` resource entry (§8.6.5).
    ///
    /// `resource.name` becomes the `/ColorSpace` key and must be non-empty
    /// and at most 4096 bytes. `resource.color_space` is written as a direct
    /// copy (the entry's `object_id`, `family` and `details` are ignored) and
    /// is validated before the document changes: it must be a bounded
    /// non-empty colour-space name or a bounded colour-space array whose
    /// family-specific entries, nested references, ICC profile stream,
    /// `/DeviceN` names and `/Attributes` dictionaries are valid. Existing
    /// entries in the map are validated too. An existing entry with the same
    /// name is replaced and every other named `/ColorSpace` resource and
    /// unrelated `/Resources` and page entry is preserved. The `/ColorSpace`
    /// map and `/Resources` are written as page-local copies so pages sharing
    /// indirect resources stay unchanged; a missing `/Resources` or
    /// `/ColorSpace` is created. A direct page, an out-of-range index,
    /// malformed existing resources, maps or values, and an addition to a
    /// `/ColorSpace` map at its 4096-entry cap are refused.
    pub fn set_page_color_space_resource(
        &mut self,
        index: usize,
        resource: &PageColorSpaceResource,
    ) -> Result<()> {
        let key = name_bytes(
            &resource.name,
            "a /ColorSpace resource name must not be empty",
        )?;
        validate_colour_space_value(self, &resource.color_space)?;
        let (page_id, page_dict, resources) = editable_page_resources(self, index)?;
        let mut map = match read_colour_space_map(self, &resources)? {
            Some(map) => map,
            None => Dictionary::new(),
        };
        validate_colour_space_values(self, &map)?;
        match map.get(&key) {
            Some(existing) if existing == &resource.color_space => return Ok(()),
            None if map.entries().len() >= MAX_COLOR_SPACE_ENTRIES => {
                return Err(Error::TooMany {
                    what: "/ColorSpace entries",
                    limit: MAX_COLOR_SPACE_ENTRIES,
                });
            }
            _ => {}
        }
        map.insert(key, resource.color_space.clone());
        store_colour_space_map(self, page_id, page_dict, resources, map);
        Ok(())
    }

    /// Clear one named entry from page `index`'s `/Resources /ColorSpace`
    /// dictionary (§8.6.5).
    ///
    /// `name` is the `/ColorSpace` key and must be non-empty and at most 4096
    /// bytes. Other named `/ColorSpace` resources and unrelated `/Resources`
    /// and page entries are preserved; an emptied `/ColorSpace` dictionary is
    /// removed. The `/Resources` and `/ColorSpace` maps are written as
    /// page-local copies so pages sharing indirect resources stay unchanged.
    /// An absent resource dictionary, map or entry is left untouched; a direct
    /// page, an out-of-range index and malformed existing resources, maps or
    /// values are refused.
    pub fn clear_page_color_space_resource(&mut self, index: usize, name: &str) -> Result<()> {
        let key = name_bytes(name, "a /ColorSpace resource name must not be empty")?;
        let (page_id, page_dict, resources) = editable_page_resources(self, index)?;
        let Some(mut map) = read_colour_space_map(self, &resources)? else {
            return Ok(());
        };
        validate_colour_space_values(self, &map)?;
        if map.remove(&key).is_none() {
            return Ok(());
        }
        store_colour_space_map(self, page_id, page_dict, resources, map);
        Ok(())
    }
}

//! Page `/Resources /ColorSpace` default device colour-space authoring
//! (§8.6.5.6 Table 74).

use crate::document_edit::page_extgstate_edit::editable_page_resources;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};
use crate::page_default_colorspaces::{
    DEFAULT_COLOR_SPACE_KEYS, MAX_COLOR_SPACE_ENTRIES, PageDefaultColorSpaces,
    read_colour_space_map, validate_colour_space_map_values, validate_default_color_space,
};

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
    /// Set page `index`'s `/Resources /ColorSpace` default device colour-space
    /// entries (§8.6.5.6 Table 74).
    ///
    /// Every `Some` [`PageDefaultColorSpaces`] slot writes the matching
    /// `/DefaultGray`, `/DefaultRGB` or `/DefaultCMYK` entry as a direct copy
    /// of its [`color_space`](crate::PageDefaultColorSpaceEntry::color_space)
    /// (the entry's read-only `object_id` is ignored), and every `None` slot
    /// removes that entry. Each supplied colour space must be a non-empty
    /// bounded name or a bounded colour-space array beginning with a family
    /// name and is validated before the document changes. Other named
    /// `/ColorSpace` resources and unrelated `/Resources` and page entries are
    /// preserved. The `/ColorSpace` map and `/Resources` are written as
    /// page-local copies so pages sharing indirect resources stay unchanged; a
    /// missing `/Resources` or `/ColorSpace` is created. A direct page, an
    /// out-of-range index, malformed existing resources, maps or values, and a
    /// `/ColorSpace` map at its 4096-entry cap are refused.
    pub fn set_page_default_color_spaces(
        &mut self,
        index: usize,
        spaces: &PageDefaultColorSpaces,
    ) -> Result<()> {
        let slots = [
            spaces.gray.as_ref(),
            spaces.rgb.as_ref(),
            spaces.cmyk.as_ref(),
        ];
        for slot in slots.iter().flatten() {
            validate_default_color_space(&slot.color_space)?;
        }
        let (page_id, page_dict, resources) = editable_page_resources(self, index)?;
        let mut map = match read_colour_space_map(self, &resources)? {
            Some(map) => map,
            None => Dictionary::new(),
        };
        validate_colour_space_map_values(self, &map)?;
        let mut changed = false;
        for (key, slot) in DEFAULT_COLOR_SPACE_KEYS.iter().zip(slots) {
            match slot {
                Some(entry) => {
                    map.insert(*key, entry.color_space.clone());
                    changed = true;
                }
                None => {
                    if map.remove(key).is_some() {
                        changed = true;
                    }
                }
            }
        }
        if map.entries().len() > MAX_COLOR_SPACE_ENTRIES {
            return Err(Error::TooMany {
                what: "/ColorSpace entries",
                limit: MAX_COLOR_SPACE_ENTRIES,
            });
        }
        if !changed {
            return Ok(());
        }
        store_colour_space_map(self, page_id, page_dict, resources, map);
        Ok(())
    }

    /// Clear the `/DefaultGray`, `/DefaultRGB` and `/DefaultCMYK` entries from
    /// page `index`'s `/Resources /ColorSpace` dictionary (§8.6.5.6 Table 74).
    ///
    /// Other named `/ColorSpace` resources and unrelated `/Resources` and page
    /// entries are preserved; an emptied `/ColorSpace` dictionary is removed.
    /// The `/Resources` and `/ColorSpace` maps are written as page-local copies
    /// so pages sharing indirect resources stay unchanged. An absent resource
    /// dictionary, map or default entry is left untouched; a direct page, an
    /// out-of-range index and malformed existing resources, maps or values are
    /// refused.
    pub fn clear_page_default_color_spaces(&mut self, index: usize) -> Result<()> {
        let (page_id, page_dict, resources) = editable_page_resources(self, index)?;
        let Some(mut map) = read_colour_space_map(self, &resources)? else {
            return Ok(());
        };
        validate_colour_space_map_values(self, &map)?;
        let mut changed = false;
        for key in DEFAULT_COLOR_SPACE_KEYS {
            if map.remove(key).is_some() {
                changed = true;
            }
        }
        if !changed {
            return Ok(());
        }
        store_colour_space_map(self, page_id, page_dict, resources, map);
        Ok(())
    }
}
